//! Image XObjects: decode an 8-bit image, then sample it into the canvas.
use crate::canvas::{BlendMode, Canvas, ClipMask, Color};
use crate::decode_util::resolved_decode;
use crate::geom::{Matrix, Point};
use crate::{Error, Result};
use pdf2::{Dictionary, Document, Object, Stream};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;
const MAX_MASK_DEPTH: usize = 8;
/// A decoded image: width, height and one colour per pixel, top row first.
#[derive(Debug, Clone)]
pub struct Image {
    width: u32,
    height: u32,
    /// One RGB byte triple per pixel. The samples are 8-bit once decoded and `/Decode` has been applied, so storing them as bytes — not the f64
    /// `Color` the sampler hands out — is a quarter of the memory and a quarter
    /// of the memcpy, which is what a wasm raster is bound by. [`Image::pixel`]
    /// converts back to a `Color` at the one boundary the sampler reads.
    pixels: Vec<[u8; 3]>,
    interpolate: bool,
    /// Per source pixel: masked by a colour key (`8.9.6.4`), and so not painted.
    masked: Option<Vec<bool>>,
    /// Per source pixel: the `/SMask` luminosity (8.9.5.3) as a byte, 0 hiding
    /// the sample entirely and 255 showing it. `None` when the image carries no
    /// soft mask. A byte, not an f64: the luminosity is 8-bit and the paint loop
    /// scales it by 1/255 at use.
    alpha: Option<Vec<u8>>,
}
impl Image {
    /// Decode an `/Image` XObject.
    ///
    /// Supports 8 bits per component, `DeviceGray`/`DeviceRGB`/`DeviceCMYK`,
    /// `Indexed` images with those bases, and `ICCBased` streams by component
    /// count. Anything else is reported rather than guessed.
    pub fn from_stream(
        document: &Document,
        stream: &Stream,
        id: Option<pdf2::ObjectId>,
    ) -> Result<Self> {
        Self::from_stream_with_target(document, stream, id, None, 0)
    }
    /// Decode an `/ImageMask` stencil (`8.9.6.1`): a 1-bit image with no colour
    /// space, painted in the current fill colour where its decoded sample maps
    /// to 0 (`/Decode [0 1]` default, `[1 0]` inverted). Coverage is box-filtered
    /// to `target` so a scanned form's text mask does not alias.
    pub(crate) fn from_image_mask(
        document: &Document,
        stream: &Stream,
        target: Option<(u32, u32)>,
        colour: Color,
    ) -> Result<Self> {
        let dict = stream.dict();
        let width = integer(dict, b"Width")?;
        let height = integer(dict, b"Height")?;
        if width == 0 || height == 0 {
            return Err(Error::malformed("image mask with zero width or height"));
        }
        let bits = dict
            .get(b"BitsPerComponent")
            .and_then(Object::as_integer)
            .unwrap_or(1);
        if bits != 1 {
            return Err(Error::malformed(
                "an /ImageMask must have one bit per component",
            ));
        }
        let decoded = document.decode_stream(stream)?;
        let samples = widen_packed(&decoded, width, height, 1, 1)?;
        let (from, to) = decode_ranges(Some(&resolved_decode(document, dict)?), 1)[0];
        let painted: Vec<bool> = samples
            .iter()
            .map(|sample| {
                let value = f64::from(*sample) / 255.0;
                let mapped = (from + value * (to - from)).clamp(0.0, 1.0);
                mapped < 0.5
            })
            .collect();
        let (tw, th) = match target {
            Some((tw, th)) if tw < width || th < height => {
                (tw.clamp(1, width), th.clamp(1, height))
            }
            _ => (width, height),
        };
        let cells = (tw as usize) * (th as usize);
        let (pixels, alpha) = if tw == width && th == height {
            let alpha = painted
                .iter()
                .map(|paint| if *paint { 255 } else { 0 })
                .collect();
            (vec![colour.to_bytes(); cells], alpha)
        } else {
            let mut sums = vec![0_u32; cells];
            let mut counts = vec![0_u32; cells];
            let x_scale = f64::from(tw) / f64::from(width);
            let y_scale = f64::from(th) / f64::from(height);
            for sy in 0..height {
                let ty = (((f64::from(sy) + 0.5) * y_scale).floor() as u32).min(th - 1);
                let row = sy as usize * width as usize;
                for sx in 0..width {
                    let tx = (((f64::from(sx) + 0.5) * x_scale).floor() as u32).min(tw - 1);
                    let cell = ty as usize * tw as usize + tx as usize;
                    if painted[row + sx as usize] {
                        sums[cell] += 1;
                    }
                    counts[cell] += 1;
                }
            }
            let alpha = sums
                .iter()
                .zip(&counts)
                .map(|(&sum, &count)| {
                    if count == 0 {
                        0
                    } else {
                        ((u64::from(sum) * 255 + u64::from(count) / 2) / u64::from(count)) as u8
                    }
                })
                .collect();
            (vec![colour.to_bytes(); cells], alpha)
        };
        Ok(Self {
            width: tw,
            height: th,
            pixels,
            interpolate: false,
            masked: None,
            alpha: Some(alpha),
        })
    }
    /// [`Image::from_stream`], capping the decode to `target` device pixels.
    ///
    /// An image drawn far smaller than its native resolution — a 5360-pixel scan
    /// placed at 750 device pixels — would otherwise be decoded and colour
    /// converted at full size only to have [`Image::paint`] sample a small part
    /// of it. When `target` names a smaller box, the decoded samples are box
    /// filtered down to it (the colour image, its `/SMask` luminosity and its
    /// colour-key mask together), which is the resolution a viewer shows and the
    /// reason a page full of such images is not decoded tens of times over.
    /// `None`, or a target at least as large as the image, decodes in full.
    pub(crate) fn from_stream_with_target(
        document: &Document,
        stream: &Stream,
        id: Option<pdf2::ObjectId>,
        target: Option<(u32, u32)>,
        depth: usize,
    ) -> Result<Self> {
        if depth > MAX_MASK_DEPTH {
            return Err(Error::malformed("image mask nesting"));
        }
        let dict = stream.dict();
        // `/JPXDecode` and `/JBIG2Decode` carry their own colour space and bit
        // depth: `/ColorSpace` may be absent from a JPX image and its
        // `/BitsPerComponent` is ignored (7.4.9), so the dispatch has to happen
        // before either is read. A codec that is not compiled in is reported by
        // name there, because the alternative is a page that silently loses its
        // image.
        if is_jpx(dict) {
            return Self::from_jpx(document, stream, id);
        }
        if is_jbig2(dict) {
            return Self::from_jbig2(document, stream, id);
        }
        let mut width = integer(dict, b"Width")?;
        let mut height = integer(dict, b"Height")?;
        if width == 0 || height == 0 {
            return Err(Error::malformed("image with zero width or height"));
        }
        // A caller's device box is a resolution hint: never inflate past the
        // source raster. Rotation used to hand a portrait target to a landscape
        // image, and the box filter mapped the missing rows to black.
        let target = target.map(|(tw, th)| (tw.clamp(1, width), th.clamp(1, height)));
        let bits = dict
            .get(b"BitsPerComponent")
            .and_then(Object::as_integer)
            .unwrap_or(8);
        // One bit per component is how every fax image arrives; the packed rows
        // are widened to bytes here so the sampler below has one path. Sixteen
        // bits per component is a 16-bit sample read as two bytes, big-endian
        // (8.9.5.2, table 105); the sample loop below normalises it by 65535.
        if !matches!(bits, 1 | 2 | 4 | 8 | 16) {
            return Err(Error::malformed(
                "only 1, 2, 4, 8 and 16 bits per component images are rendered",
            ));
        }
        let interpolate = matches!(dict.get(b"Interpolate"), Some(Object::Boolean(true)));
        let space = resolve(document, dict.get(b"ColorSpace"))?;
        // The colour space is dictionary metadata, so the size the image claims
        // is known before its stream is touched — and that is the order that
        // keeps a lying /Width from being paid for. Every component is one byte
        // here (8 bits per component is the only depth drawn), so the decoded
        // size is width × height × components.
        let colours = ColourSpace::from_object(document, space, intent_of(dict))?;
        let indexed = matches!(&colours, ColourSpace::Indexed { .. });
        // An `/ICCBased` image whose `/Alternates` would matter — a component
        // count the profile cannot name — is refused by name rather than
        // approximated: the writer is saying the profile may not be honoured,
        // and a managed reader choosing between the two would be guessing.
        #[cfg(feature = "icc")]
        if matches!(&colours, ColourSpace::Icc { profile, .. } if profile.components() != 3)
            && dict.get(b"Alternates").is_some()
        {
            return Err(Error::Unsupported {
                what: "an /ICCBased image with an /Alternates",
            });
        }
        let per_pixel = colours.components();
        // A 16-bit sample is two bytes, so the decoded stream holds twice the
        // bytes a sample per component would; the limit is on bytes either way.
        let bytes_per_component = if bits == 16 { 2 } else { 1 };
        let count = (width as usize)
            .checked_mul(height as usize)
            .and_then(|pixels| pixels.checked_mul(per_pixel))
            .and_then(|samples| samples.checked_mul(bytes_per_component))
            .ok_or_else(|| Error::malformed("image dimensions overflow"))?;
        let limit = document.decoded_limit();
        // A `/DCTDecode` image is measured by the decoder's own scaled grid in
        // `from_dct`: a 143-megapixel scan drawn in a 613-pixel box is decoded at
        // 1/8 scale and never materialises the full raster, while its declared
        // dictionary size would refuse it under the same budget.
        if count > limit && !is_dct(dict) {
            return Err(Error::Limit {
                what: "an image of the /Width and /Height it declares",
                limit,
            });
        }
        // A colour key is tested on the samples *before* `/Decode` (8.9.6.4); a
        // `/Mask` that is a stream is a stencil image (8.9.6.3), a different
        // mechanism decoded below. A colour key compares whole samples, which
        // the key below holds as one byte each; a 16-bit image's samples are two
        // bytes, so a key on one is refused rather than compared against the
        // wrong half of a sample.
        let key = match dict.get(b"Mask") {
            None => None,
            Some(Object::Array(items)) if bits == 16 => {
                return Err(Error::malformed(
                    "a colour /Mask on a 16-bits-per-component image",
                ));
            }
            Some(Object::Array(items)) => Some(ColourKey::parse(items, per_pixel, bits)?),
            Some(Object::Reference(_)) | Some(Object::Stream(_)) => None,
            Some(_) => {
                return Err(Error::malformed(
                    "a /Mask that is neither an array nor a stream",
                ));
            }
        };
        // A stream `/Mask` is a stencil image (8.9.6.3): a 1-bit image whose
        // samples decide where the colour image paints. Resolved and decoded
        // here, before the colour stream, so a stencil and a colour key combine.
        let stencil = match dict.get(b"Mask") {
            Some(Object::Reference(id)) => Some(Self::from_stream_with_target(
                document,
                &document.stream(*id)?,
                Some(*id),
                target,
                depth + 1,
            )?),
            Some(Object::Stream(mask)) => Some(Self::from_stream_with_target(
                document,
                mask,
                id,
                target,
                depth + 1,
            )?),
            _ => None,
        };
        if is_dct(dict) {
            return Self::from_dct(document, stream, id, interpolate, target, key);
        }
        // A far-larger 8-bit image with no colour key and no stencil is the case
        // a scan of a high-DPI page placed small is: decode it row by row and
        // average straight into the target grid, so the full raster — which for
        // such an image is hundreds of megabytes — is never built. Under wasm
        // that buffer is the cost, not the arithmetic: every byte of it is a
        // `memory.copy`/`memory.fill` host call. Any other shape (a key, a
        // stencil, 1/16-bit samples, no downscale) keeps the whole-image path
        // below, which is correct for them and streams nothing.
        let streaming_target = match target {
            Some((tw, th))
                if (tw < width || th < height)
                    && bits == 8
                    && key.is_none()
                    && stencil.is_none() =>
            {
                Some((tw.max(1), th.max(1)))
            }
            _ => None,
        };
        if let Some((tw, th)) = streaming_target {
            return Self::from_stream_downscaled(
                document,
                stream,
                width,
                height,
                tw,
                th,
                per_pixel,
                bytes_per_component,
                &colours,
                Some(&resolved_decode(document, dict)?),
                interpolate,
                depth,
            );
        }
        let decoded = document.decode_stream(stream)?;
        let data = if matches!(bits, 1 | 2 | 4) {
            widen_packed(&decoded, width, height, per_pixel, bits as u32)?
        } else {
            decoded
        };
        if data.len() < count {
            return Err(Error::Malformed {
                what: "image data is shorter than width × height × components",
                offset: None,
            });
        }
        // `/Decode` remaps every sample before the colour space sees it; the
        // default is the identity, and `[1 0]` per component is an inversion
        // (8.9.5.2).
        let mut masked = key.map(|key| {
            data.chunks_exact(per_pixel)
                .map(|sample| key.masks(sample))
                .collect::<Vec<bool>>()
        });
        // A stencil paints where its sample is 1 and hides where it is 0
        // (8.9.6.3); combined with a colour key, a pixel is hidden if either
        // hides it. The stencil is sampled at the colour image's resolution.
        if let Some(stencil) = &stencil {
            if stencil.width() != width || stencil.height() != height {
                return Err(Error::malformed(
                    "a /Mask stencil whose dimensions differ from the image it masks",
                ));
            }
            let stencil_masked: Vec<bool> = stencil.pixels.iter().map(pixel_is_black).collect();
            masked = Some(match masked {
                Some(mut key_masked) => {
                    for (slot, hidden) in key_masked.iter_mut().zip(&stencil_masked) {
                        *slot |= *hidden;
                    }
                    key_masked
                }
                None => stencil_masked,
            });
        }
        // An `/SMask` on the image itself (8.9.5.3) is a soft mask: a grayscale
        // luminosity per sample that scales how much of the image paints. It is
        // either a transparency group (`/G`) or, as here, a plain image whose
        // luminosity is the mask. The group form needs a canvas to render into,
        // which this rasteriser does not have for a mask, so only the image form
        // is honoured; anything else leaves the image unmasked rather than wrong.
        let alpha = match dict.get(b"SMask") {
            Some(Object::Reference(id)) => Self::soft_mask_alpha(
                document,
                &document.stream(*id)?,
                width,
                height,
                target,
                depth + 1,
            )?,
            Some(Object::Stream(mask)) => {
                Self::soft_mask_alpha(document, mask, width, height, target, depth + 1)?
            }
            _ => None,
        };
        // For an Indexed space the default /Decode maps sample values to
        // palette indices 0..2^bits-1, not to 0..1: a writer often states
        // `/Decode [0 255]`, and the old clamp to 1 sent every index above 0
        // to the same (often black) palette entry.
        let maxval = if bits == 16 {
            65535.0
        } else {
            f64::from((1_u32 << (bits as u32)) - 1)
        };
        let decode = decode_ranges_with_default(
            Some(&resolved_decode(document, dict)?),
            per_pixel,
            if indexed { maxval } else { 1.0 },
        );
        // A sample is one byte at 8 bits and two bytes, big-endian, at 16 (8.9.5.2,
        // table 105); the normaliser is 255 or 65535 to match.
        let normalise = if bits == 16 { 65535.0 } else { 255.0 };
        let stride = per_pixel * bytes_per_component;
        // Cap the decode to the device box the image is drawn in. A far-larger
        // source is averaged straight into the target grid as its samples are
        // read, so neither the full-size colour buffer nor a second filtering
        // pass is built; `/Decode` is linear, so averaging the raw samples and
        // remapping once per target cell is the same as remapping each sample
        // and averaging. The colour-key mask is reduced alongside, and the soft
        // mask was decoded at the target already.
        let native_width = width;
        let native_height = height;
        let (tw, th, downscale) = match target {
            Some((tw, th)) if tw < width || th < height => (tw.max(1), th.max(1), true),
            _ => (width, height, false),
        };
        let mut pixels: Vec<[u8; 3]> = if downscale {
            Vec::with_capacity((tw as usize) * (th as usize))
        } else {
            Vec::with_capacity((width as usize) * (height as usize))
        };
        if downscale {
            // Each target cell sums the raw components of the source samples its
            // box covers, then remaps and converts once.
            let mut sums = vec![[0.0_f64; 4]; (tw as usize) * (th as usize)];
            let mut counts = vec![0_u32; (tw as usize) * (th as usize)];
            // Map each source sample to the target cell its centre falls in.
            let x_scale = f64::from(tw) / f64::from(width);
            let y_scale = f64::from(th) / f64::from(height);
            for sy in 0..height {
                let ty = ((f64::from(sy) + 0.5) * y_scale).floor() as u32;
                let ty = ty.min(th - 1);
                let row_base = sy as usize * width as usize;
                for sx in 0..width {
                    let tx = ((f64::from(sx) + 0.5) * x_scale).floor() as u32;
                    let tx = tx.min(tw - 1);
                    let cell = ty as usize * tw as usize + tx as usize;
                    let index = row_base + sx as usize;
                    let pixel_index = index * stride;
                    let count_cell = &mut counts[cell];
                    for (slot, sum) in sums[cell].iter_mut().enumerate().take(per_pixel) {
                        let offset = pixel_index + slot * bytes_per_component;
                        let value = if bits == 16 {
                            let high = f64::from(data[offset]);
                            let low = f64::from(data[offset + 1]);
                            high * 256.0 + low
                        } else {
                            f64::from(data[offset])
                        };
                        *sum += value;
                    }
                    *count_cell += 1;
                }
            }
            for cell in 0..(tw as usize * th as usize) {
                let inv = if counts[cell] == 0 {
                    0.0
                } else {
                    1.0 / f64::from(counts[cell])
                };
                let mut components = [0.0_f64; 4];
                for slot in 0..per_pixel {
                    let (from, to) = decode[slot];
                    let averaged = sums[cell][slot] * inv;
                    let mapped = from + averaged / normalise * (to - from);
                    components[slot] = if indexed {
                        (mapped / 255.0).clamp(0.0, 1.0)
                    } else {
                        mapped.clamp(0.0, 1.0)
                    };
                }
                pixels.push(colour_at(&colours, &components).to_bytes());
            }
            width = tw;
            height = th;
            masked = masked.map(|mask| box_filter_bool(&mask, native_width, native_height, tw, th));
        } else {
            for index in (0..count).step_by(stride) {
                let mut components = [0.0_f64; 4];
                for slot in 0..per_pixel {
                    let offset = index + slot * bytes_per_component;
                    let value = if bits == 16 {
                        let high = f64::from(data[offset]);
                        let low = f64::from(data[offset + 1]);
                        high * 256.0 + low
                    } else {
                        f64::from(data[offset])
                    };
                    let (from, to) = decode[slot];
                    let mapped = from + value / normalise * (to - from);
                    components[slot] = if indexed {
                        (mapped / 255.0).clamp(0.0, 1.0)
                    } else {
                        mapped.clamp(0.0, 1.0)
                    };
                }
                pixels.push(colour_at(&colours, &components).to_bytes());
            }
        }
        Ok(Self {
            width,
            height,
            pixels,
            interpolate,
            masked,
            alpha,
        })
    }
    /// Decode a far-larger 8-bit image straight into its `tw × th` target grid,
    /// one reconstructed row at a time, so the full raster is never built.
    ///
    /// This is the downscale case of [`Image::from_stream_with_target`] for the
    /// shape a high-DPI scan placed small has: single `/FlateDecode`, 8 bits per
    /// component, no colour key, no stencil. Each source row is mapped to the
    /// target row its centre falls in and its samples averaged into the target
    /// cell, then `/Decode` is applied and the colour converted once per cell —
    /// the same result the whole-image path's box filter produces, because
    /// `/Decode` is linear and averaging the raw samples before remapping is the
    /// same as remapping each and averaging. The `/SMask` is decoded at the same
    /// target through [`Image::soft_mask_alpha`], which streams in turn.
    #[allow(clippy::too_many_arguments)]
    fn from_stream_downscaled(
        document: &Document,
        stream: &Stream,
        width: u32,
        height: u32,
        tw: u32,
        th: u32,
        per_pixel: usize,
        bytes_per_component: usize,
        colours: &ColourSpace,
        decode_obj: Option<&Object>,
        interpolate: bool,
        depth: usize,
    ) -> Result<Self> {
        let indexed = matches!(colours, ColourSpace::Indexed { .. });
        let decode =
            decode_ranges_with_default(decode_obj, per_pixel, if indexed { 255.0 } else { 1.0 });
        let stride = per_pixel * bytes_per_component;
        let cells = (tw as usize) * (th as usize);
        // One accumulator per target cell component holds the sum of the raw
        // samples its box covers, flat in target-row order. The streaming branch
        // is 8-bit only, so a sample is a byte and the sum of the bytes a cell
        // covers fits a `u32` — half the memory of the f64 the whole-image path
        // uses, which matters because this accumulator is the largest single
        // allocation a scanned page makes. It is `cells × per_pixel` words and
        // not `cells × 4`, so a soft mask's accumulator is a quarter of the size
        // a fixed four-channel cell would be.
        //
        // The map from a source column to a target column depends only on the
        // column and is monotone, so it is one contiguous source run per target
        // column (and one count per target row) instead of a float calculation
        // and a gather into a cell per source sample. Each run is then summed
        // straight into the target row — one sequential pass over a cache-sized
        // slice — rather than into a random-ish multi-megabyte accumulator once
        // per sample.
        let x_scale = f64::from(tw) / f64::from(width);
        let y_scale = f64::from(th) / f64::from(height);
        let row_bytes = (width as usize) * stride;
        let mut col_start = vec![u32::MAX; tw as usize];
        let mut col_end = vec![0_u32; tw as usize];
        for sx in 0..width {
            let tx = (((f64::from(sx) + 0.5) * x_scale).floor() as u32).min(tw - 1);
            let tx = tx as usize;
            if col_start[tx] == u32::MAX {
                col_start[tx] = sx;
            }
            col_end[tx] = sx + 1;
        }
        let col_count: Vec<u32> = col_start
            .iter()
            .zip(&col_end)
            .map(|(&start, &end)| if start == u32::MAX { 0 } else { end - start })
            .collect();
        let mut row_count = vec![0_u32; th as usize];
        for sy in 0..height {
            let ty = (((f64::from(sy) + 0.5) * y_scale).floor() as u32).min(th - 1);
            row_count[ty as usize] += 1;
        }
        let mut sums = vec![0_u32; cells * per_pixel];
        let mut source_row = 0_u32;
        document.decode_stream_rows(stream, row_bytes, |row| -> Result<()> {
            if row.len() < row_bytes {
                return Err(Error::malformed(
                    "image data is shorter than width × height × components",
                ));
            }
            let ty = (((f64::from(source_row) + 0.5) * y_scale).floor() as u32).min(th - 1);
            source_row += 1;
            let row_value = ty as usize * tw as usize * per_pixel;
            let target = &mut sums[row_value..row_value + tw as usize * per_pixel];
            match per_pixel {
                1 => {
                    for ((&start, &end), cell) in
                        col_start.iter().zip(&col_end).zip(target.iter_mut())
                    {
                        if start != u32::MAX {
                            let run = &row[start as usize * stride..end as usize * stride];
                            let mut sum = 0_u32;
                            for byte in run {
                                sum += u32::from(*byte);
                            }
                            *cell += sum;
                        }
                    }
                }
                3 => {
                    for ((&start, &end), cell) in col_start
                        .iter()
                        .zip(&col_end)
                        .zip(target.as_chunks_mut::<3>().0)
                    {
                        if start != u32::MAX {
                            let run = &row[start as usize * stride..end as usize * stride];
                            let (mut s0, mut s1, mut s2) = (0_u32, 0_u32, 0_u32);
                            for pixel in run.as_chunks::<3>().0 {
                                s0 += u32::from(pixel[0]);
                                s1 += u32::from(pixel[1]);
                                s2 += u32::from(pixel[2]);
                            }
                            cell[0] += s0;
                            cell[1] += s1;
                            cell[2] += s2;
                        }
                    }
                }
                4 => {
                    for ((&start, &end), cell) in col_start
                        .iter()
                        .zip(&col_end)
                        .zip(target.as_chunks_mut::<4>().0)
                    {
                        if start != u32::MAX {
                            let run = &row[start as usize * stride..end as usize * stride];
                            let (mut s0, mut s1, mut s2, mut s3) = (0_u32, 0_u32, 0_u32, 0_u32);
                            for pixel in run.as_chunks::<4>().0 {
                                s0 += u32::from(pixel[0]);
                                s1 += u32::from(pixel[1]);
                                s2 += u32::from(pixel[2]);
                                s3 += u32::from(pixel[3]);
                            }
                            cell[0] += s0;
                            cell[1] += s1;
                            cell[2] += s2;
                            cell[3] += s3;
                        }
                    }
                }
                _ => {
                    for ((&start, &end), cell) in col_start
                        .iter()
                        .zip(&col_end)
                        .zip(target.chunks_exact_mut(per_pixel))
                    {
                        if start != u32::MAX {
                            let run = &row[start as usize * stride..end as usize * stride];
                            for pixel in run.chunks_exact(stride) {
                                for slot in 0..per_pixel {
                                    cell[slot] += u32::from(pixel[slot]);
                                }
                            }
                        }
                    }
                }
            }
            Ok(())
        })?;
        // Remap and convert once per target cell. A cell's sample count is the
        // product of its column's and its row's source counts — the mapping is
        // separable — so no per-sample counting array is needed.
        let mut pixels: Vec<[u8; 3]> = Vec::with_capacity(cells);
        for (ty, &rows) in row_count.iter().enumerate() {
            for (tx, &columns) in col_count.iter().enumerate() {
                let cell = ty * tw as usize + tx;
                let count = rows * columns;
                let inv = if count == 0 {
                    0.0
                } else {
                    1.0 / f64::from(count)
                };
                let mut components = [0.0_f64; 4];
                for slot in 0..per_pixel {
                    let (from, to) = decode[slot];
                    let averaged = f64::from(sums[cell * per_pixel + slot]) * inv;
                    let mapped = from + averaged / 255.0 * (to - from);
                    components[slot] = if indexed {
                        (mapped / 255.0).clamp(0.0, 1.0)
                    } else {
                        mapped.clamp(0.0, 1.0)
                    };
                }
                pixels.push(colour_at(colours, &components).to_bytes());
            }
        }
        // The soft mask is decoded at the same target; it streams in turn.
        let alpha = match stream.dict().get(b"SMask") {
            Some(Object::Reference(id)) => Self::soft_mask_alpha(
                document,
                &document.stream(*id)?,
                width,
                height,
                Some((tw, th)),
                depth + 1,
            )?,
            Some(Object::Stream(mask)) => {
                Self::soft_mask_alpha(document, mask, width, height, Some((tw, th)), depth + 1)?
            }
            _ => None,
        };
        Ok(Self {
            width: tw,
            height: th,
            pixels,
            interpolate,
            masked: None,
            alpha,
        })
    }
    /// Decode an `/SMask` image into one luminosity (0–1) per sample of the
    /// image it masks. The mask is a grayscale image sampled at the colour
    /// image's resolution; a mask whose dimensions differ is rejected, and a
    /// transparency group (`/G`) is not honoured by this rasteriser.
    fn soft_mask_alpha(
        document: &Document,
        mask: &Stream,
        width: u32,
        height: u32,
        target: Option<(u32, u32)>,
        depth: usize,
    ) -> Result<Option<Vec<u8>>> {
        if depth > MAX_MASK_DEPTH {
            return Err(Error::malformed("image mask nesting"));
        }
        // A transparency group carries its mask under `/G`; the group itself is
        // content, not a luminosity image, and is not decoded here.
        if mask.dict().get(b"G").is_some() {
            return Ok(None);
        }
        // The mask must have the colour image's native dimensions; that is read
        // from its dictionary before the decode, because the decode itself may
        // cap the resolution and the comparison is about the source, not the
        // box it is filtered into.
        let mask_width = integer(mask.dict(), b"Width")?;
        let mask_height = integer(mask.dict(), b"Height")?;
        if mask_width != width || mask_height != height {
            return Err(Error::malformed(
                "an /SMask whose dimensions differ from the image it masks",
            ));
        }
        // The mask is decoded at the same capped resolution as the colour image,
        // so a mask far larger than the page is not inflated sample by sample
        // only to be box filtered down afterwards.
        let mask_image = Self::from_stream_with_target(document, mask, None, target, depth)?;
        // A grayscale mask stores its luminosity in every component; take the
        // red channel, which is the gray value for a `/DeviceGray` mask. It is
        // already a byte, so the luminosity is kept as one.
        let alpha = mask_image.pixels.iter().map(|[r, _, _]| *r).collect();
        Ok(Some(alpha))
    }
    /// Decode a `/DCTDecode` image through `jpeg-decoder`, at the requested
    /// device grid when the image is drawn smaller than its native resolution.
    ///
    /// Any non-image filters before the JPEG stage are unwound first, so
    /// `/Filter [ /FlateDecode /DCTDecode ]` reaches the decoder as the JPEG it
    /// wraps. The size is checked against the budget twice: once from the
    /// dictionary, and once from the JPEG's own header, because the header is
    /// the authority on what the decoder produces.
    #[cfg(feature = "dct")]
    fn from_dct(
        document: &Document,
        stream: &Stream,
        id: Option<pdf2::ObjectId>,
        interpolate: bool,
        target: Option<(u32, u32)>,
        key: Option<ColourKey>,
    ) -> Result<Self> {
        let Some(id) = id else {
            return Err(Error::malformed(
                "a /DCTDecode image without an object number",
            ));
        };
        let data = document.image_stream_data(id)?;
        let mut decoder = jpeg_decoder::Decoder::new(&data[..]);
        let (out_width, out_height) = match target {
            Some((width, height)) if width > 0 && height > 0 => {
                let requested_width = u16::try_from(width).unwrap_or(u16::MAX);
                let requested_height = u16::try_from(height).unwrap_or(u16::MAX);
                decoder
                    .scale(requested_width, requested_height)
                    .map_err(|_| Error::malformed("/DCTDecode payload"))?
            }
            _ => {
                decoder
                    .read_info()
                    .map_err(|_| Error::malformed("/DCTDecode payload"))?;
                let info = decoder
                    .info()
                    .ok_or_else(|| Error::malformed("/DCTDecode payload without a frame header"))?;
                (info.width, info.height)
            }
        };
        let Some(info) = decoder.info() else {
            return Err(Error::malformed(
                "/DCTDecode payload without a frame header",
            ));
        };
        let format = info.pixel_format;
        if matches!(format, jpeg_decoder::PixelFormat::L16) {
            return Err(Error::Unsupported {
                what: "a 16-bit /DCTDecode image",
            });
        }
        let components = format.pixel_bytes();
        let count = usize::from(out_width)
            .checked_mul(usize::from(out_height))
            .and_then(|pixels| pixels.checked_mul(components))
            .ok_or_else(|| Error::malformed("image dimensions overflow"))?;
        let limit = document.decoded_limit();
        if count > limit {
            return Err(Error::Limit {
                what: "a /DCTDecode image of the size its header declares",
                limit,
            });
        }
        let pixels = decoder
            .decode()
            .map_err(|_| Error::malformed("/DCTDecode payload"))?;
        if pixels.len() < count {
            return Err(Error::malformed(
                "/DCTDecode payload is shorter than its header",
            ));
        }
        if let Some(key) = &key
            && key.components != components
        {
            return Err(Error::malformed(
                "a colour /Mask whose component count differs from the /DCTDecode image",
            ));
        }
        let masked = key.map(|key| {
            pixels[..count]
                .chunks_exact(components)
                .map(|sample| key.masks(sample))
                .collect::<Vec<bool>>()
        });
        let adobe = adobe_transform(&data);
        let decode = decode_ranges(Some(&resolved_decode(document, stream.dict())?), components);
        let scale = |index: usize, byte: u8| -> f64 {
            let value = f64::from(byte) / 255.0;
            let (from, to) = decode[index.min(decode.len() - 1)];
            (from + value * (to - from)).clamp(0.0, 1.0)
        };
        let pixels: Vec<[u8; 3]> = if format == jpeg_decoder::PixelFormat::CMYK32 {
            let stated_decode = stream.dict().get(b"Decode").is_some();
            if adobe == Some(2) {
                // YCCK (Adobe APP14 transform 2): jpeg-decoder hands back the
                // converted RGB planes and the inverted K sample; the PDF
                // /Decode inversion is expressed by the caller's ranges.
                let inverted = decode[0].0 > decode[0].1;
                pixels[..count]
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .map(|pixel| {
                        let k_sample = 255 - pixel[3];
                        let factor = if inverted {
                            f64::from(k_sample) / 255.0
                        } else {
                            f64::from(pixel[3]) / 255.0
                        };
                        let mut red = f64::from(pixel[0]) / 255.0;
                        let mut green = f64::from(pixel[1]) / 255.0;
                        let mut blue = f64::from(pixel[2]) / 255.0;
                        if inverted {
                            red = 1.0 - red;
                            green = 1.0 - green;
                            blue = 1.0 - blue;
                        }
                        Color::rgb(red * factor, green * factor, blue * factor).to_bytes()
                    })
                    .collect()
            } else {
                // jpeg-decoder un-inverts four-component CMYK data; PDF 7.4.8
                // applies the Adobe inversion only when the writer did not state
                // it as a /Decode array, so reconstruct the sample the PDF
                // /Decode ranges act on.
                let invert = adobe.is_some() && !stated_decode;
                let post = |byte: u8| if invert { byte } else { 255 - byte };
                pixels[..count]
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .map(|pixel| {
                        Color::from_cmyk(
                            scale(0, post(pixel[0])),
                            scale(1, post(pixel[1])),
                            scale(2, post(pixel[2])),
                            scale(3, post(pixel[3])),
                        )
                        .to_bytes()
                    })
                    .collect()
            }
        } else if components == 1 {
            pixels[..count]
                .iter()
                .map(|pixel| {
                    let grey = scale(0, *pixel);
                    Color::rgb(grey, grey, grey).to_bytes()
                })
                .collect()
        } else {
            pixels[..count]
                .chunks_exact(components)
                .map(|pixel| {
                    Color::rgb(scale(0, pixel[0]), scale(1, pixel[1]), scale(2, pixel[2]))
                        .to_bytes()
                })
                .collect()
        };
        Ok(Self {
            width: u32::from(out_width),
            height: u32::from(out_height),
            pixels,
            interpolate,
            masked,
            alpha: None,
        })
    }
    /// Without the feature a JPEG is reported, not guessed at.
    #[cfg(not(feature = "dct"))]
    fn from_dct(
        _document: &Document,
        _stream: &Stream,
        _id: Option<pdf2::ObjectId>,
        _interpolate: bool,
        _target: Option<(u32, u32)>,
        _key: Option<ColourKey>,
    ) -> Result<Self> {
        Err(Error::Unsupported {
            what: "/DCTDecode images (build with the `dct` feature)",
        })
    }
    /// A `/JPXDecode` image without the feature is reported by name.
    #[cfg(not(feature = "jpx"))]
    fn from_jpx(
        _document: &Document,
        _stream: &Stream,
        _id: Option<pdf2::ObjectId>,
    ) -> Result<Self> {
        Err(Error::Unsupported {
            what: "/JPXDecode images (build with the `jpx` feature)",
        })
    }
    /// A `/JPXDecode` image with the feature: the codestream decides the size,
    /// the colour space and the depth (7.4.9), so all three come from its header
    /// and the budget is checked before a pixel is decoded.
    #[cfg(feature = "jpx")]
    fn from_jpx(document: &Document, stream: &Stream, id: Option<pdf2::ObjectId>) -> Result<Self> {
        let Some(id) = id else {
            return Err(Error::malformed(
                "a /JPXDecode image without an object number",
            ));
        };
        let interpolate = matches!(
            stream.dict().get(b"Interpolate"),
            Some(Object::Boolean(true))
        );
        let data = document.image_stream_data(id)?;
        let image = hayro_jpeg2000::Image::new(&data, &hayro_jpeg2000::DecodeSettings::default())
            .map_err(|_| Error::malformed("/JPXDecode codestream"))?;
        // An alpha channel and an ICC or unknown colour space are refused by
        // name rather than guessed at: the first needs a soft mask this renderer
        // does not carry, and the other two need colour management it does not do.
        if image.has_alpha() {
            return Err(Error::Unsupported {
                what: "a /JPXDecode image with an alpha channel",
            });
        }
        let components = jpx_components(image.color_space())?;
        let width = image.width();
        let height = image.height();
        let count = (width as usize)
            .checked_mul(height as usize)
            .and_then(|pixels| pixels.checked_mul(components))
            .ok_or_else(|| Error::malformed("/JPXDecode image dimensions overflow"))?;
        let limit = document.decoded_limit();
        if count > limit {
            return Err(Error::Limit {
                what: "a /JPXDecode image of the size its codestream declares",
                limit,
            });
        }
        // `/Decode` is not part of the JPX model — the codestream carries its own
        // sample range — so the samples are used as they come.
        let mut context = hayro_jpeg2000::DecoderContext::default();
        let decoded = image
            .decode(&mut context)
            .map_err(|_| Error::malformed("/JPXDecode payload"))?;
        let samples = decoded.data_u8();
        if samples.len() < count {
            return Err(Error::malformed(
                "/JPXDecode payload is shorter than its header",
            ));
        }
        let sample = |byte: u8| f64::from(byte) / 255.0;
        let pixels = samples[..count]
            .chunks_exact(components)
            .map(|bytes| {
                let colour = match components {
                    1 => {
                        let grey = sample(bytes[0]);
                        Color::rgb(grey, grey, grey)
                    }
                    4 => Color::from_cmyk(
                        sample(bytes[0]),
                        sample(bytes[1]),
                        sample(bytes[2]),
                        sample(bytes[3]),
                    ),
                    _ => Color::rgb(sample(bytes[0]), sample(bytes[1]), sample(bytes[2])),
                };
                colour.to_bytes()
            })
            .collect();
        Ok(Self {
            width,
            height,
            pixels,
            interpolate,
            masked: None,
            alpha: None,
        })
    }
    /// A `/JBIG2Decode` image without the feature is reported by name.
    #[cfg(not(feature = "jbig2"))]
    fn from_jbig2(
        _document: &Document,
        _stream: &Stream,
        _id: Option<pdf2::ObjectId>,
    ) -> Result<Self> {
        Err(Error::Unsupported {
            what: "/JBIG2Decode images (build with the `jbig2` feature)",
        })
    }
    /// A `/JBIG2Decode` image with the feature: the page information decides the
    /// size, and `/DecodeParms /JBIG2Globals` may carry shared segments that must
    /// be decoded before the page's own (7.4.7).
    #[cfg(feature = "jbig2")]
    fn from_jbig2(
        document: &Document,
        stream: &Stream,
        id: Option<pdf2::ObjectId>,
    ) -> Result<Self> {
        let Some(id) = id else {
            return Err(Error::malformed(
                "a /JBIG2Decode image without an object number",
            ));
        };
        let interpolate = matches!(
            stream.dict().get(b"Interpolate"),
            Some(Object::Boolean(true))
        );
        let settings = hayro_jbig2::DecodeSettings::default();
        // The globals are a *separate* stream: `/DecodeParms /JBIG2Globals` names
        // it, and its segments have to be decoded before the image's own. A page
        // wired only to `new_embedded(data, None, …)` fails on exactly these files.
        let globals = match globals_bytes(document, stream.dict())? {
            Some(bytes) => Some(
                hayro_jbig2::Globals::new(&bytes, &settings)
                    .map_err(|_| Error::malformed("/JBIG2Decode globals stream"))?,
            ),
            None => None,
        };
        let data = document.image_stream_data(id)?;
        let page = hayro_jbig2::Page::new_embedded(&data, globals.as_ref(), &settings)
            .map_err(|_| Error::malformed("/JBIG2Decode page"))?;
        let width = page.width();
        let height = page.height();
        let count = (width as usize)
            .checked_mul(height as usize)
            .ok_or_else(|| Error::malformed("/JBIG2Decode image dimensions overflow"))?;
        let limit = document.decoded_limit();
        if count > limit {
            return Err(Error::Limit {
                what: "a /JBIG2Decode image of the size its page information declares",
                limit,
            });
        }
        let mut rows = Rows::new(width as usize, height as usize);
        page.decode(&mut rows)
            .map_err(|_| Error::malformed("/JBIG2Decode payload"))?;
        let widened = widen_packed(&rows.finish(), width, height, 1, 1)?;
        // `/Decode` remaps the samples before the colour space sees them (8.9.5.2),
        // and a 1-bit scan is exactly where a writer states `[1 0]` — the CCITT and
        // DCT paths applied it from the start, this one did not, so such an image
        // drew as its negative: white text on a black page.
        let decode = decode_ranges(Some(&resolved_decode(document, stream.dict())?), 1);
        let (from, to) = decode[0];
        let pixels = widened
            .into_iter()
            .map(|sample| {
                let value = f64::from(sample) / 255.0;
                let grey = (from + value * (to - from)).clamp(0.0, 1.0);
                Color::rgb(grey, grey, grey).to_bytes()
            })
            .collect();
        Ok(Self {
            width,
            height,
            pixels,
            interpolate,
            masked: None,
            alpha: None,
        })
    }
    /// Whether the source sample nearest to `(u, v)` is hidden by the colour key.
    fn is_masked(&self, u: f64, v: f64) -> bool {
        let Some(masked) = &self.masked else {
            return false;
        };
        if self.width == 0 || self.height == 0 {
            return false;
        }
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let x = (u.clamp(0.0, 1.0) * f64::from(self.width)) as u32;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let y = (v.clamp(0.0, 1.0) * f64::from(self.height)) as u32;
        let x = x.min(self.width - 1);
        let y = y.min(self.height - 1);
        masked
            .get((y * self.width + x) as usize)
            .copied()
            .unwrap_or(false)
    }
    /// Width in samples.
    pub fn width(&self) -> u32 {
        self.width
    }
    /// Height in samples.
    pub fn height(&self) -> u32 {
        self.height
    }
    /// The native size a `/Image` stream declares, without decoding it.
    ///
    /// The cache decides from this whether an image is worth keeping, so the
    /// check has to be cheaper than the decode it avoids. `/Width` and `/Height`
    /// are required entries (8.9.5, table 89); one that is missing or not an
    /// integer is left to [`Image::from_stream`] to report.
    pub(crate) fn native_size(stream: &Stream) -> Option<(u32, u32)> {
        let dict = stream.dict();
        let width = integer(dict, b"Width").ok()?;
        let height = integer(dict, b"Height").ok()?;
        (width > 0 && height > 0).then_some((width, height))
    }
    /// The grid to decode a cached image to for a `need`-pixel box: the box the
    /// render reads, [`CACHE_TIER_AHEAD`] further on, clamped to the native
    /// resolution and to [`IMAGE_CACHE_MAX_DIM`].
    ///
    /// Every decode looks ahead, the first paint included, because a tier is
    /// only useful if the next render can be a hit: a 5 360-pixel scan drawn at
    /// 600 pixels is decoded 900 wide, so the ladder's next rung is a
    /// magnification rather than a decode. The cost is on the first paint, and
    /// it is the downsample only: the stream inflates to the same samples
    /// whatever the target is, and the cap bounds what a zoom can ask for. A
    /// scan drawn at 3 000 pixels decodes to the cap instead of 4 500.
    pub(crate) fn cache_tier(native: (u32, u32), need: (u32, u32)) -> (u32, u32) {
        let (width, height) = (native.0.max(1), native.1.max(1));
        let long = f64::from(width.max(height));
        // Never past the native resolution, never past the cap.
        let ceiling = f64::from(IMAGE_CACHE_MAX_DIM).min(long) / long;
        let cover = (f64::from(need.0.max(1)) / f64::from(width))
            .max(f64::from(need.1.max(1)) / f64::from(height))
            * CACHE_TIER_AHEAD;
        let factor = cover.min(ceiling);
        let scale = |edge: u32| {
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let scaled = (f64::from(edge) * factor).round() as u32;
            scaled.max(1)
        };
        (scale(width), scale(height))
    }
    /// The bytes the decoded samples hold, which is what a cache accounts.
    pub(crate) fn bytes(&self) -> usize {
        // One `[u8; 3]` per sample, then one byte per sample for the soft mask
        // and the colour key when the image has them.
        self.pixels.len() * core::mem::size_of::<[u8; 3]>()
            + self.alpha.as_ref().map_or(0, Vec::len)
            + self.masked.as_ref().map_or(0, Vec::len)
    }
    /// The colour at a sample position, nearest or bilinear.
    pub fn sample(&self, u: f64, v: f64) -> Color {
        self.sample_with(u, v, self.interpolate)
    }
    /// [`Image::sample`], with `/Interpolate` overridden.
    fn sample_with(&self, u: f64, v: f64, interpolate: bool) -> Color {
        if self.width == 0 || self.height == 0 {
            return Color::WHITE;
        }
        let x = (u.clamp(0.0, 1.0) * f64::from(self.width) - 0.5).max(0.0);
        let y = (v.clamp(0.0, 1.0) * f64::from(self.height) - 0.5).max(0.0);
        if !interpolate {
            return self.pixel(x.round() as u32, y.round() as u32);
        }
        let x0 = x.floor() as u32;
        let y0 = y.floor() as u32;
        let x1 = (x0 + 1).min(self.width - 1);
        let y1 = (y0 + 1).min(self.height - 1);
        let fx = x - f64::from(x0);
        let fy = y - f64::from(y0);
        let top = mix(self.pixel(x0, y0), self.pixel(x1, y0), fx);
        let bottom = mix(self.pixel(x0, y1), self.pixel(x1, y1), fx);
        mix(top, bottom, fy)
    }
    fn pixel(&self, x: u32, y: u32) -> Color {
        let x = x.min(self.width - 1);
        let y = y.min(self.height - 1);
        let [r, g, b] = self.pixels[(y as usize) * (self.width as usize) + (x as usize)];
        Color::from_bytes(r, g, b)
    }
    /// Paint into the canvas through `ctm`, restricted to `mask`.
    pub fn paint(
        &self,
        canvas: &mut Canvas,
        mask: &ClipMask,
        ctm: Matrix,
        alpha: f64,
        mode: BlendMode,
    ) {
        self.paint_with(canvas, mask, ctm, alpha, mode, None);
    }
    /// [`Image::paint`], with the sampling rule overridden: `Some(true)` blends
    /// however `/Interpolate` reads, `None` keeps what the stream said.
    ///
    /// The cache uses this because its grid is capped rather than matched to the
    /// device box: painting a 2 048-pixel grid into 700 pixels by nearest sample
    /// throws away every other pixel of a scan and aliases it, where blending
    /// the neighbourhood is what the box-filtered decode used to do.
    pub(crate) fn paint_with(
        &self,
        canvas: &mut Canvas,
        mask: &ClipMask,
        ctm: Matrix,
        alpha: f64,
        mode: BlendMode,
        interpolate: Option<bool>,
    ) {
        let interpolate = interpolate.unwrap_or(self.interpolate);
        let Some(inverse) = ctm.invert() else {
            return;
        };
        let corners = [
            ctm.apply(Point::new(0.0, 0.0)),
            ctm.apply(Point::new(1.0, 0.0)),
            ctm.apply(Point::new(0.0, 1.0)),
            ctm.apply(Point::new(1.0, 1.0)),
        ];
        let min_x = corners
            .iter()
            .fold(f64::INFINITY, |min, point| min.min(point.x))
            .floor()
            .max(0.0);
        let max_x = corners
            .iter()
            .fold(f64::NEG_INFINITY, |max, point| max.max(point.x))
            .ceil()
            .min(f64::from(canvas.width()));
        let min_y = corners
            .iter()
            .fold(f64::INFINITY, |min, point| min.min(point.y))
            .floor()
            .max(0.0);
        let max_y = corners
            .iter()
            .fold(f64::NEG_INFINITY, |max, point| max.max(point.y))
            .ceil()
            .min(f64::from(canvas.height()));
        for y in min_y as u32..max_y as u32 {
            for x in min_x as u32..max_x as u32 {
                let coverage = mask.alpha(x, y);
                if coverage <= 0.0 {
                    continue;
                }
                let device = Point::new(f64::from(x) + 0.5, f64::from(y) + 0.5);
                let user = inverse.apply(device);
                if !(0.0..=1.0).contains(&user.x) || !(0.0..=1.0).contains(&user.y) {
                    continue;
                }
                // Image space has its origin at the bottom-left, but the first
                // sample row is the top one.
                let v = 1.0 - user.y;
                if self.is_masked(user.x, v) {
                    // "Samples in the image that fall within this range shall not
                    // be painted, allowing the existing background to show
                    // through" (8.9.6.4): skipped, not blended.
                    continue;
                }
                // An `/SMask` scales how much of the sample paints (8.9.5.3):
                // its luminosity is the sample's alpha, so a fully transparent
                // mask sample leaves the backdrop untouched.
                let mask_alpha = match &self.alpha {
                    Some(alpha) => {
                        let u = user.x.clamp(0.0, 1.0);
                        let vv = v.clamp(0.0, 1.0);
                        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                        let sx = (u * f64::from(self.width)) as u32;
                        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                        let sy = (vv * f64::from(self.height)) as u32;
                        let sx = sx.min(self.width - 1);
                        let sy = sy.min(self.height - 1);
                        f64::from(alpha[(sy * self.width + sx) as usize]) / 255.0
                    }
                    None => 1.0,
                };
                let coverage = coverage * mask_alpha;
                if coverage <= 0.0 {
                    continue;
                }
                let colour = self.sample_with(user.x, v, interpolate);
                canvas.blend_with(x, y, colour, alpha * coverage, mode);
            }
        }
    }
}
/// The long edge, in pixels, below which a decoded image is not cached.
///
/// A page-sized scan decodes to tens of megabytes and is re-inflated on every
/// zoom, which is what makes an image-heavy page feel slow; a 200-pixel
/// decoration decodes in microseconds, so holding it would spend memory for
/// nothing and would make the cache change the output of small fixtures.
pub const IMAGE_CACHE_MIN_DIM: u32 = 1024;
/// The long edge the cache decodes an image to at most, aspect preserved.
///
/// The cache holds the grid a viewer samples, not the file's native resolution:
/// a 5 360-pixel scan placed at 3000 device pixels would otherwise hold ~30 MB
/// per page for detail the raster never shows.
pub const IMAGE_CACHE_MAX_DIM: u32 = 2048;
/// How far a held grid may be magnified before it is decoded again.
///
/// A zoom asks for a finer grid than the one held; re-decoding at every crossing
/// would pay a decode per pixel of zoom, so the held grid is reused until the
/// new box is this much finer, and bilinear sampling covers the difference in
/// the meantime. It is the viewer's own zoom step: the demo's ladder is 1.25,
/// 1.333 and 1.5 between neighbours, so no step crosses it. Together with
/// [`CACHE_TIER_AHEAD`] it is what makes a zoom stall-free: every decode lands a
/// look-ahead past the box, and a ladder step fits inside that.
/// [`IMAGE_CACHE_MAX_DIM`] is the ceiling: a grid at the cap or at the image's
/// own resolution is never replaced.
pub const CACHE_TIER_HYSTERESIS: f64 = 1.5;
/// How far past the box every decode goes, so the next zoom step is a hit.
///
/// Decoding [`CACHE_TIER_AHEAD`] past the box costs `CACHE_TIER_AHEAD²` the
/// pixels of downsample once, instead of a decode on the next step — which for a
/// scanned page is the whole cost. The first paint pays it too, because that is
/// the tier the first zoom reads: with [`CACHE_TIER_HYSTERESIS`] the ladder of a
/// viewer (a 1.25 to 1.5 ratio per step) walks up to 2.25 × of the box a decode
/// was made for without another decode, and a crossing pays for itself.
pub const CACHE_TIER_AHEAD: f64 = 1.5;
/// The memory one [`ImageCache`] may hold, in bytes.
pub const IMAGE_CACHE_BUDGET_BYTES: usize = 48 << 20;
/// Decoded images kept across renders, keyed by XObject object number.
///
/// Rendering is otherwise stateless — each page is decoded and thrown away —
/// which is right for a batch renderer and wrong for a viewer: the same scanned
/// page is re-rendered on every zoom and scroll. A caller that renders
/// repeatedly hands one cache to each render (see
/// [`render_page_number_cached`](crate::render_page_number_cached)), and images
/// above [`IMAGE_CACHE_MIN_DIM`] on their long edge keep the grid they were
/// decoded to.
///
/// The grid is the *device box* of the render that decoded it with
/// [`CACHE_TIER_AHEAD`] on top, so a miss costs what an uncached render costs
/// plus the downsample the look-ahead adds, rather than decoding a large scan
/// at the cap; a later render magnifying it past [`CACHE_TIER_HYSTERESIS`]
/// decodes again at its own box and replaces the entry, and a render inside the
/// hysteresis samples the held grid. Zooming out therefore never decodes.
pub struct ImageCache {
    entries: BTreeMap<pdf2::ObjectId, CachedImage>,
    /// The bytes the entries hold, so `insert` can evict back inside `budget`.
    bytes: usize,
    /// `new(0)` disables the cache: every lookup misses and nothing is stored.
    budget: usize,
    /// A monotonic counter, not a clock: the least recently used entry is the
    /// one with the smallest tick.
    tick: u64,
    hits: u64,
    misses: u64,
}
struct CachedImage {
    image: Rc<Image>,
    bytes: usize,
    last_used: u64,
}
/// Whether a held grid is fine enough to paint a `need`-pixel box from.
fn fine_enough(image: &Image, need: (u32, u32), native: (u32, u32)) -> bool {
    let held = f64::from(image.width().max(image.height()));
    // The finest grid this image can be decoded to, and so the end of the ladder.
    if held >= f64::from(native.0.max(native.1).min(IMAGE_CACHE_MAX_DIM)) {
        return true;
    }
    let factor = (f64::from(need.0.max(1)) / f64::from(image.width().max(1)))
        .max(f64::from(need.1.max(1)) / f64::from(image.height().max(1)));
    factor <= CACHE_TIER_HYSTERESIS
}

/// An [`ImageCache`] shared by every render of one document.
pub type SharedImageCache = Rc<RefCell<ImageCache>>;

impl ImageCache {
    /// A cache that may hold `byte_budget` bytes of decoded samples.
    ///
    /// `0` disables it: an image is then decoded and thrown away exactly as a
    /// caller with no cache at all is used to.
    pub fn new(byte_budget: usize) -> Self {
        Self {
            entries: BTreeMap::new(),
            bytes: 0,
            budget: byte_budget,
            tick: 0,
            hits: 0,
            misses: 0,
        }
    }

    /// The cached image for `id` if its grid is fine enough for a `need`-pixel
    /// box, marking it as the most recently used.
    ///
    /// `native` is the stream's own size, so an image small enough to be held at
    /// its native resolution is never decoded again however far it is magnified.
    pub(crate) fn get(
        &mut self,
        id: pdf2::ObjectId,
        need: (u32, u32),
        native: (u32, u32),
    ) -> Option<Rc<Image>> {
        self.tick += 1;
        let tick = self.tick;
        let Some(entry) = self.entries.get_mut(&id) else {
            self.misses += 1;
            return None;
        };
        entry.last_used = tick;
        if !fine_enough(&entry.image, need, native) {
            // A zoom crossed the hysteresis: the caller decodes a finer grid and
            // replaces this one, which is a decode and so a miss.
            self.misses += 1;
            return None;
        }
        self.hits += 1;
        Some(Rc::clone(&entry.image))
    }

    /// Keep `image` for `id`, evicting the least recently used entries to stay
    /// inside the budget.
    pub(crate) fn insert(&mut self, id: pdf2::ObjectId, image: Rc<Image>) {
        if self.budget == 0 {
            return;
        }
        let bytes = image.bytes();
        // An image larger than the whole budget is not worth evicting every
        // other entry for: it would be the only thing held, and the next
        // insert would evict it anyway.
        if bytes > self.budget {
            return;
        }
        self.tick += 1;
        if let Some(previous) = self.entries.insert(
            id,
            CachedImage {
                image,
                bytes,
                last_used: self.tick,
            },
        ) {
            self.bytes -= previous.bytes;
        }
        self.bytes += bytes;
        while self.bytes > self.budget {
            let Some(oldest) = self
                .entries
                .iter()
                .min_by_key(|(_, entry)| entry.last_used)
                .map(|(id, _)| *id)
            else {
                break;
            };
            if let Some(removed) = self.entries.remove(&oldest) {
                self.bytes -= removed.bytes;
            }
        }
    }

    /// How many lookups found their image: the evidence that a re-render
    /// reused a decoded image instead of inflating it again.
    pub fn hits(&self) -> u64 {
        self.hits
    }

    /// How many lookups had to decode an image.
    pub fn misses(&self) -> u64 {
        self.misses
    }

    /// The bytes the held images occupy.
    pub fn bytes(&self) -> usize {
        self.bytes
    }
}

/// A colour key (`8.9.6.4`): samples whose every component falls in its range,
/// **before** `/Decode`, are not painted.
///
/// The clause's ranges are inclusive: `colorkeymask.pdf` writes `min == max` for
/// the red it wants hidden, which an exclusive reading would never mask.
#[derive(Debug, Clone, PartialEq, Eq)]
struct ColourKey {
    min: [u8; 4],
    max: [u8; 4],
    components: usize,
}

impl ColourKey {
    /// Read a `/Mask` array: `2 × n` integers in `0 … 2^bits − 1`, mapped onto the
    /// byte values the samples are widened to (1-bit samples become 0/255).
    fn parse(items: &[Object], components: usize, bits: i64) -> Result<Self> {
        if items.len() != components * 2 {
            return Err(Error::malformed(
                "a /Mask whose length is not twice the image's component count",
            ));
        }
        let scale = if bits == 1 { 255.0 } else { 1.0 };
        let limit = if bits == 1 { 1.0 } else { 255.0 };
        let mut min = [0_u8; 4];
        let mut max = [0_u8; 4];
        for slot in 0..components {
            let low = items[slot * 2].as_real().unwrap_or(-1.0);
            let high = items[slot * 2 + 1].as_real().unwrap_or(-1.0);
            if !(0.0..=limit).contains(&low) || !(0.0..=limit).contains(&high) {
                return Err(Error::malformed("a /Mask value outside the sample range"));
            }
            min[slot] = (low * scale).round() as u8;
            max[slot] = (high * scale).round() as u8;
        }
        Ok(Self {
            min,
            max,
            components,
        })
    }

    /// Whether a sample falls inside the key on every component.
    fn masks(&self, sample: &[u8]) -> bool {
        sample
            .iter()
            .take(self.components)
            .enumerate()
            .all(|(slot, byte)| (self.min[slot]..=self.max[slot]).contains(byte))
    }
}

/// The `/Decode` range for each component, defaulting to the identity.
fn decode_ranges(decode: Option<&Object>, components: usize) -> Vec<(f64, f64)> {
    decode_ranges_with_default(decode, components, 1.0)
}

fn decode_ranges_with_default(
    decode: Option<&Object>,
    components: usize,
    default_max: f64,
) -> Vec<(f64, f64)> {
    let mut ranges = vec![(0.0, default_max); components];
    let Some(Object::Array(items)) = decode else {
        return ranges;
    };
    if items.len() < components * 2 {
        return ranges;
    }
    for (slot, pair) in items.as_chunks::<2>().0.iter().enumerate().take(components) {
        let (Some(from), Some(to)) = (pair[0].as_real(), pair[1].as_real()) else {
            continue;
        };
        ranges[slot] = (from, to);
    }
    ranges
}

/// Whether a stencil sample hides the pixel it sits over (8.9.6.3): a stencil
/// paints where its sample is white and hides where it is black, so a pixel is
/// masked when every channel is zero. A one-bit mask widens to 0 or 255, so the
/// test is exact rather than a tolerance.
fn pixel_is_black(pixel: &[u8; 3]) -> bool {
    pixel[0] == 0 && pixel[1] == 0 && pixel[2] == 0
}

/// Turn decoded components (0–1 each) into a colour through `colours`.
fn colour_at(colours: &ColourSpace, components: &[f64; 4]) -> Color {
    match colours {
        ColourSpace::Gray => Color::rgb(components[0], components[0], components[0]),
        ColourSpace::Rgb => Color::rgb(components[0], components[1], components[2]),
        ColourSpace::Cmyk => {
            Color::from_cmyk(components[0], components[1], components[2], components[3])
        }
        #[cfg(feature = "icc")]
        ColourSpace::Icc { profile, .. } => profile.color(components),
        ColourSpace::Indexed { base, lookup } => {
            // For an indexed image the decoded value is the index, not a colour
            // component, so it is scaled back into the table's range.
            let index = (components[0] * 255.0).round().max(0.0) as usize;
            let count = base.components();
            let entry = index * count;
            let slice = lookup.get(entry..entry + count).unwrap_or(&[]);
            if slice.len() < count {
                return Color::BLACK;
            }
            let mut table = [0.0_f64; 4];
            for (slot, byte) in slice.iter().enumerate().take(4) {
                table[slot] = f64::from(*byte) / 255.0;
            }
            colour_at(base, &table)
        }
    }
}

fn mix(left: Color, right: Color, t: f64) -> Color {
    let t = t.clamp(0.0, 1.0);
    Color::rgb(
        left.r * (1.0 - t) + right.r * t,
        left.g * (1.0 - t) + right.g * t,
        left.b * (1.0 - t) + right.b * t,
    )
}

/// Box filter a colour-key mask down to `tw × th`, hiding a destination sample
/// when any source sample it covers is hidden — the conservative reading, since
/// a hidden source pixel must not bleed into a visible destination one.
fn box_filter_bool(mask: &[bool], sw: u32, sh: u32, tw: u32, th: u32) -> Vec<bool> {
    let mut out = vec![false; (tw as usize) * (th as usize)];
    let x_ratio = f64::from(sw) / f64::from(tw);
    let y_ratio = f64::from(sh) / f64::from(th);
    for ty in 0..th {
        let y0 = (f64::from(ty) * y_ratio).floor() as u32;
        let y1 = ((f64::from(ty + 1) * y_ratio).ceil() as u32).clamp(y0 + 1, sh);
        for tx in 0..tw {
            let x0 = (f64::from(tx) * x_ratio).floor() as u32;
            let x1 = ((f64::from(tx + 1) * x_ratio).ceil() as u32).clamp(x0 + 1, sw);
            let mut hidden = false;
            for sy in y0..y1 {
                let row = sy as usize * sw as usize;
                for sx in x0..x1 {
                    if mask[row + sx as usize] {
                        hidden = true;
                    }
                }
            }
            out[ty as usize * tw as usize + tx as usize] = hidden;
        }
    }
    out
}

/// The colour space of an image, resolved to what the sampler needs.
#[derive(Debug, Clone, PartialEq)]
enum ColourSpace {
    Gray,
    Rgb,
    Cmyk,
    /// `/ICCBased` with a parsed profile (`8.6.5.5`): the samples are managed
    /// through `moxcms`, and `intent` is the `/Intent` `8.6.5.8` names.
    #[cfg(feature = "icc")]
    Icc {
        profile: crate::icc::Icc,
        intent: i64,
    },
    Indexed {
        base: Box<ColourSpace>,
        lookup: Vec<u8>,
    },
}

impl ColourSpace {
    /// `intent` is the `/Intent` an `/ICCBased` space renders through
    /// (`8.6.5.8`). It is threaded into the recursion so an `/Indexed` base
    /// that is itself `/ICCBased` keeps the caller's intent, and consumed only
    /// by the `icc` feature's arm — so with that feature off it is used in the
    /// recursion alone, which is what this allow names.
    #[allow(clippy::only_used_in_recursion)]
    fn from_object(document: &Document, object: Object, intent: i64) -> Result<Self> {
        match object {
            Object::Name(name) => match name.as_slice() {
                b"DeviceGray" | b"G" | b"CalGray" => Ok(Self::Gray),
                b"DeviceRGB" | b"RGB" | b"CalRGB" => Ok(Self::Rgb),
                b"DeviceCMYK" | b"CMYK" => Ok(Self::Cmyk),
                _ => Err(Error::malformed("unsupported image /ColorSpace")),
            },
            Object::Array(items) => {
                let family = match items.first() {
                    Some(Object::Name(name)) => name.clone(),
                    _ => return Err(Error::malformed("image /ColorSpace array family")),
                };
                match family.as_slice() {
                    b"Indexed" | b"I" => {
                        let base = match items.get(1) {
                            Some(base) => {
                                Self::from_object(document, resolve(document, Some(base))?, intent)?
                            }
                            None => return Err(Error::malformed("Indexed image without a base")),
                        };
                        let lookup = match items.get(3) {
                            Some(Object::String(string)) => string.as_bytes().to_vec(),
                            Some(Object::Reference(id)) => document.stream_data(*id)?,
                            _ => {
                                return Err(Error::malformed(
                                    "Indexed image without a lookup table",
                                ));
                            }
                        };
                        Ok(Self::Indexed {
                            base: Box::new(base),
                            lookup,
                        })
                    }
                    b"ICCBased" => {
                        // One resolver for paints and images: `/N` decides the
                        // sample count, and `/Alternate` is the writer's fallback
                        // when it is a count this renderer cannot name.
                        #[cfg(feature = "icc")]
                        if let Some(profile) = crate::icc::parse(document, &items, intent)? {
                            return Ok(Self::Icc { profile, intent });
                        }
                        match crate::shading::icc_components(document, &items)? {
                            crate::shading::Space::Gray => Ok(Self::Gray),
                            crate::shading::Space::Rgb => Ok(Self::Rgb),
                            crate::shading::Space::Cmyk => Ok(Self::Cmyk),
                            crate::shading::Space::Lab { .. } => Err(Error::Unsupported {
                                what: "an /ICCBased image whose alternate is Lab",
                            }),
                            _ => Err(Error::Unsupported {
                                what: "an /ICCBased image in a tint space",
                            }),
                        }
                    }
                    // A `/CalRGB`, `/CalGray`, `/DeviceRGB`, `/DeviceGray` or
                    // `/DeviceCMYK` space may arrive as an array `[ /CalRGB <<…>> ]`
                    // whose second element carries the white point, gamma and
                    // matrix (8.6.5.5). The samples are still one component per
                    // channel, so the space is the device space of that family;
                    // the parameters refine the colour, which the faithful
                    // transform needs the colour-management path, and reading the
                    // channel count from the family is what keeps the image
                    // drawable rather than reported.
                    b"CalRGB" | b"DeviceRGB" | b"RGB" => Ok(Self::Rgb),
                    b"CalGray" | b"DeviceGray" | b"G" => Ok(Self::Gray),
                    b"DeviceCMYK" | b"CMYK" => Ok(Self::Cmyk),
                    _ => Err(Error::malformed("unsupported image /ColorSpace array")),
                }
            }
            _ => Err(Error::malformed("unsupported image /ColorSpace value")),
        }
    }

    fn components(&self) -> usize {
        match self {
            Self::Gray => 1,
            Self::Rgb => 3,
            Self::Cmyk => 4,
            #[cfg(feature = "icc")]
            Self::Icc { profile, .. } => profile.components(),
            Self::Indexed { .. } => 1,
        }
    }
}

/// The `/Intent` a dictionary states (`8.6.5.8`): 0 Perceptual, 1 Saturation,
/// 2 RelativeColorimetric, 3 AbsoluteColorimetric. Absent or invalid defaults
/// to Perceptual. Only the `icc` feature reads it; without the feature the
/// value is inert.
fn intent_of(dict: &Dictionary) -> i64 {
    dict.get(b"Intent")
        .and_then(Object::as_integer)
        .filter(|value| (0..=3).contains(value))
        .unwrap_or(0)
}

fn integer(dict: &Dictionary, key: &[u8]) -> Result<u32> {
    dict.get(key)
        .and_then(Object::as_integer)
        .and_then(|value| u32::try_from(value).ok())
        .ok_or_else(|| Error::malformed("image without integer /Width and /Height"))
}

/// How many components the stream's `/ColorSpace` declares, when it is a name or
/// Widen packed 1-, 2- or 4-bit samples to one scaled byte each.
///
/// PDF pads each row to a byte boundary, so a 1728-pixel fax line occupies 216
/// bytes; a row shorter than its padding is malformed rather than merely short.
/// Scaling to 0..=255 keeps the rest of the sampler's byte-size assumptions
/// (including `/Decode` and `/SMask`) while preserving the exact sample value
/// (`3 * 85 = 255` for 2-bit, `15 * 17 = 255` for 4-bit).
fn widen_packed(
    data: &[u8],
    width: u32,
    height: u32,
    components: usize,
    bits: u32,
) -> Result<Vec<u8>> {
    let bits_per_row = usize::try_from(width)
        .ok()
        .and_then(|width| width.checked_mul(components))
        .and_then(|samples| samples.checked_mul(bits as usize))
        .ok_or_else(|| Error::malformed("image row width overflow"))?;
    let stride = bits_per_row.div_ceil(8);
    let rows = usize::try_from(height).unwrap_or(0);
    if data.len() < stride.saturating_mul(rows) {
        return Err(Error::malformed(
            "packed image data is shorter than its rows",
        ));
    }
    let samples = usize::try_from(width)
        .ok()
        .and_then(|width| {
            width
                .checked_mul(components)
                .and_then(|n| n.checked_mul(rows))
        })
        .ok_or_else(|| Error::malformed("image dimensions overflow"))?;
    let mask = (1_u8 << bits) - 1;
    let scale = 255 / u16::from(mask);
    let mut out = Vec::with_capacity(samples);
    for row in 0..rows {
        let base = row * stride;
        for sample in 0..usize::try_from(width).unwrap_or(0) * components {
            let bit = sample * bits as usize;
            let byte = data[base + bit / 8];
            let shift = 8 - bits as usize - (bit % 8);
            let value = (byte >> shift) & mask;
            out.push((u16::from(value) * scale) as u8);
        }
    }
    Ok(out)
}

/// The Adobe APP14 transform byte when the JPEG carries such a marker.
///
/// The marker is `FFEE` then a two-byte length and the identifier `Adobe`; the
/// transform byte says whether four-component samples are plain CMYK (0) or
/// YCCK (2), and Adobe's four-component samples are stored inverted (PDF 7.4.8).
fn adobe_transform(data: &[u8]) -> Option<u8> {
    let mut index = 2; // past the `FF D8` start-of-image marker
    while index + 4 <= data.len() {
        if data[index] != 0xFF {
            return None;
        }
        let marker = data[index + 1];
        // Segments with no payload.
        if matches!(marker, 0xD8 | 0x01 | 0xD0..=0xD7) {
            index += 2;
            continue;
        }
        let length = usize::from(u16::from_be_bytes([data[index + 2], data[index + 3]]));
        if length < 2 {
            return None;
        }
        if marker == 0xEE {
            let payload = &data[index + 4..(index + 2 + length).min(data.len())];
            return payload
                .starts_with(b"Adobe")
                .then(|| payload.get(11).copied())
                .flatten();
        }
        // Start of scan: no more header segments follow.
        if marker == 0xDA {
            return None;
        }
        index += 2 + length;
    }
    None
}

/// Whether the stream's filter chain ends in `name`.
fn ends_in(dict: &Dictionary, name: &[u8]) -> bool {
    match dict.get(b"Filter") {
        Some(Object::Name(filter)) => filter == name,
        Some(Object::Array(items)) => items
            .iter()
            .rev()
            .find_map(Object::as_name)
            .is_some_and(|filter| filter == name),
        _ => false,
    }
}

/// Whether the stream's filter chain ends in `/DCTDecode`.
fn is_dct(dict: &Dictionary) -> bool {
    ends_in(dict, b"DCTDecode")
}

/// Whether the stream's filter chain ends in `/JPXDecode` (7.4.9).
fn is_jpx(dict: &Dictionary) -> bool {
    ends_in(dict, b"JPXDecode")
}

/// Whether the stream's filter chain ends in `/JBIG2Decode` (7.4.7).
fn is_jbig2(dict: &Dictionary) -> bool {
    ends_in(dict, b"JBIG2Decode")
}

/// Follow one indirect reference; deeper chains are not needed for images.
pub(crate) fn resolve(document: &Document, object: Option<&Object>) -> Result<Object> {
    match object {
        Some(Object::Reference(id)) => document.get_object(*id),
        Some(other) => Ok(other.clone()),
        None => Ok(Object::Null),
    }
}

/// How many components a JPX colour space needs, or why it is refused.
///
/// `/JPXDecode` takes its colour space from the codestream (7.4.9), and this
/// renderer can paint grey, RGB and CMYK. An ICC or unnamed space would need
/// colour management, so it is reported by name instead of mapped by component
/// count — the failure mode that guesses is the one that draws a wrong colour
/// with full confidence.
#[cfg(feature = "jpx")]
fn jpx_components(space: &hayro_jpeg2000::ColorSpace) -> Result<usize> {
    match space {
        hayro_jpeg2000::ColorSpace::Gray => Ok(1),
        hayro_jpeg2000::ColorSpace::RGB => Ok(3),
        hayro_jpeg2000::ColorSpace::CMYK => Ok(4),
        hayro_jpeg2000::ColorSpace::Icc { .. } => Err(Error::Unsupported {
            what: "a /JPXDecode image in an ICC colour space",
        }),
        hayro_jpeg2000::ColorSpace::Unknown { .. } => Err(Error::Unsupported {
            what: "a /JPXDecode image in a colour space it cannot name",
        }),
    }
}

/// Resolves the `/JBIG2Globals` stream of a `/JBIG2Decode` image, if it names one.
#[cfg(feature = "jbig2")]
fn globals_bytes(document: &Document, dict: &Dictionary) -> Result<Option<Vec<u8>>> {
    let Some(parms) = dict.get(b"DecodeParms") else {
        return Ok(None);
    };
    let parms = resolve(document, Some(parms))?;
    let Some(parms) = parms.as_dict() else {
        return Ok(None);
    };
    let Some(globals) = parms.get(b"JBIG2Globals") else {
        return Ok(None);
    };
    let globals = resolve(document, Some(globals))?;
    let Some(stream) = globals.as_stream() else {
        return Err(Error::malformed("/JBIG2Globals is not a stream"));
    };
    document.decode_stream(stream).map(Some)
}

/// A JBIG2 sink that writes packed 1-bit rows the way a PDF image expects them.
///
/// `hayro-jbig2` reports `black`, and a 1-bit `/DeviceGray` sample is 1 for
/// **white** unless `/Decode` inverts it (`src/fax.rs:37` and the CCITT writer
/// beside it). Writing `black` straight through draws the page as its negative,
/// which is why the tests assert ink on white instead of trusting the sense.
#[cfg(feature = "jbig2")]
struct Rows {
    packed: Vec<u8>,
    /// Bytes per row: a 1-bit PDF image is **row-aligned to a byte**, so a row of
    /// 399 pixels occupies 50 bytes and leaves one bit of padding.
    stride: usize,
    row: usize,
    column: usize,
}

#[cfg(feature = "jbig2")]
impl Rows {
    fn new(width: usize, height: usize) -> Self {
        Self {
            packed: vec![0; width.div_ceil(8) * height],
            stride: width.div_ceil(8),
            row: 0,
            column: 0,
        }
    }

    /// Write `count` samples of one value, MSB first, in the current row.
    ///
    /// The row offset is what makes this a PDF image rather than a bit stream: with
    /// a width that is not a multiple of eight, packing the pixels contiguously
    /// shifts every row by one bit, which is a defect this sink had — it cost
    /// 19 553 differing pixels against pdfium's reference raster (12.25 %, mean
    /// |Δ| 31.24) while the decoder's own output was byte-exact.
    fn run(&mut self, white: bool, count: usize) {
        for _ in 0..count {
            if white {
                let byte = self.row * self.stride + self.column / 8;
                let shift = 7 - self.column % 8;
                if let Some(slot) = self.packed.get_mut(byte) {
                    *slot |= 1 << shift;
                }
            }
            self.column += 1;
        }
    }

    fn finish(self) -> Vec<u8> {
        self.packed
    }
}

#[cfg(feature = "jbig2")]
impl hayro_jbig2::Decoder for Rows {
    fn push_pixel(&mut self, black: bool) {
        self.run(!black, 1);
    }

    fn push_pixel_chunk(&mut self, black: bool, chunk_count: u32) {
        self.run(!black, 8 * chunk_count as usize);
    }

    fn next_line(&mut self) {
        self.row += 1;
        self.column = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::{CACHE_TIER_AHEAD, IMAGE_CACHE_MAX_DIM, Image};
    use crate::canvas::{BlendMode, Canvas, ClipMask, Color};
    use crate::geom::Matrix;

    /// A tier looks a step past the box, and never past the cap or the image.
    #[test]
    fn a_tier_is_the_box_clamped_to_the_cap() {
        let scan = (5360, 4020);
        // At fit: the look-ahead grid, which is what the first zoom reads.
        assert_eq!(Image::cache_tier(scan, (800, 600)), (1_200, 900));
        // Drawn larger than the cap: the cap, aspect preserved.
        assert_eq!(
            Image::cache_tier(scan, (4000, 3000)),
            (IMAGE_CACHE_MAX_DIM, 1_536)
        );
        // Never past the image's own resolution, however far it is magnified.
        assert_eq!(Image::cache_tier((800, 600), (4000, 3000)), (800, 600));
        assert_eq!(CACHE_TIER_AHEAD, 1.5);
    }

    /// A JPX colour space this renderer cannot honour is refused by name, not
    /// mapped by component count: the guess is what draws a confident wrong
    /// colour.
    #[cfg(feature = "jpx")]
    #[test]
    fn jpx_refuses_the_colour_spaces_it_cannot_paint() {
        use hayro_jpeg2000::ColorSpace;

        assert_eq!(super::jpx_components(&ColorSpace::Gray).unwrap(), 1);
        assert_eq!(super::jpx_components(&ColorSpace::RGB).unwrap(), 3);
        assert_eq!(super::jpx_components(&ColorSpace::CMYK).unwrap(), 4);
        let icc = super::jpx_components(&ColorSpace::Icc {
            profile: Vec::new(),
            num_channels: 3,
        })
        .expect_err("an ICC space needs colour management");
        assert!(icc.to_string().contains("ICC"), "{icc}");
        let unknown = super::jpx_components(&ColorSpace::Unknown { num_channels: 2 })
            .expect_err("an unnamed space is refused");
        assert!(unknown.to_string().contains("cannot name"), "{unknown}");
    }

    fn image(width: u32, height: u32, interpolate: bool) -> Image {
        let mut pixels = Vec::new();
        for y in 0..height {
            for x in 0..width {
                pixels.push(if (x + y) % 2 == 0 {
                    Color::BLACK.to_bytes()
                } else {
                    Color::WHITE.to_bytes()
                });
            }
        }
        Image {
            width,
            height,
            pixels,
            interpolate,
            masked: None,
            alpha: None,
        }
    }

    #[test]
    fn nearest_sampling_returns_whole_pixels() {
        let image = image(2, 2, false);
        assert_eq!(image.sample(0.25, 0.25), Color::BLACK);
        assert_eq!(image.sample(0.75, 0.25), Color::WHITE);
        assert_eq!(image.sample(0.25, 0.75), Color::WHITE);
    }

    #[test]
    fn bilinear_sampling_blends_neighbours() {
        let image = image(2, 2, true);
        let middle = image.sample(0.5, 0.5);
        assert!((middle.r - 0.5).abs() < 1e-9, "{middle:?}");
    }

    #[test]
    fn painting_covers_the_unit_square_transform() {
        let image = image(2, 2, false);
        let mut canvas = Canvas::new(4, 4, Color::WHITE);
        let mask = ClipMask::all(4, 4);
        // Unit square scaled to 4×4 with y flipped like the page transform.
        let ctm = Matrix::new(4.0, 0.0, 0.0, -4.0, 0.0, 4.0);
        image.paint(&mut canvas, &mask, ctm, 1.0, BlendMode::Normal);
        assert_eq!(canvas.pixel(0, 0), Some([0, 0, 0, 255]));
        assert_eq!(canvas.pixel(3, 0), Some([255, 255, 255, 255]));
        assert_eq!(canvas.pixel(0, 3), Some([255, 255, 255, 255]));
        assert_eq!(canvas.pixel(3, 3), Some([0, 0, 0, 255]));
    }

    /// A far-larger image drawn small is decoded at the device box it is drawn
    /// in, not at its native resolution: the 8×8 source is capped to the 2×2 the
    /// page shows it at, so the samples a viewer reads are the ones decoded.
    #[test]
    fn a_large_image_is_decoded_at_the_box_it_is_drawn_in() {
        // An 8×8 /DeviceGray image, every sample white, in a one-page document.
        let mut out = b"%PDF-2.0\n".to_vec();
        let mut offsets = Vec::new();
        let mut object = |number: usize, body: &[u8], out: &mut Vec<u8>| {
            offsets.push(out.len());
            out.extend_from_slice(format!("{number} 0 obj\n").as_bytes());
            out.extend_from_slice(body);
            out.extend_from_slice(b"\nendobj\n");
        };
        object(1, b"<< /Type /Catalog /Pages 2 0 R >>", &mut out);
        object(2, b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>", &mut out);
        object(
            3,
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 20 20] /Contents 4 0 R \
              /Resources << /XObject << /Im1 5 0 R >> >> >>",
            &mut out,
        );
        // The image is placed at 2×2 device points on a 20×20 page.
        object(
            4,
            b"<< /Length 24 >>\nstream\nq 2 0 0 2 0 0 cm /Im1 Do Q\nendstream",
            &mut out,
        );
        // 64 white samples, one per pixel of the 8×8 source.
        offsets.push(out.len());
        out.extend_from_slice(
            b"5 0 obj\n<< /Type /XObject /Subtype /Image /Width 8 /Height 8 \
          /ColorSpace /DeviceGray /BitsPerComponent 8 /Length 64 >>\nstream\n",
        );
        out.extend_from_slice(&[255_u8; 64]);
        out.extend_from_slice(b"\nendstream\nendobj\n");
        let xref = out.len();
        out.extend_from_slice(format!("xref\n0 {}\n", offsets.len() + 1).as_bytes());
        out.extend_from_slice(b"0000000000 65535 f \n");
        for offset in &offsets {
            out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
        }
        out.extend_from_slice(
            format!(
                "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
                offsets.len() + 1
            )
            .as_bytes(),
        );

        let document = pdf2::Document::open(out).expect("open");
        let object = document.get_object_by_number(5).expect("object 5");
        let stream = object.as_stream().expect("a stream");
        // No target: the full 8×8 decodes.
        let full =
            Image::from_stream(&document, stream, Some(pdf2::ObjectId::new(5, 0))).expect("decode");
        assert_eq!((full.width(), full.height()), (8, 8));
        // A 2×2 target caps the decode to the box the image is drawn in.
        let capped = Image::from_stream_with_target(
            &document,
            stream,
            Some(pdf2::ObjectId::new(5, 0)),
            Some((2, 2)),
            0,
        )
        .expect("decode capped");
        assert_eq!((capped.width(), capped.height()), (2, 2));
        // A target at least as large as the source decodes in full.
        let unchanged = Image::from_stream_with_target(
            &document,
            stream,
            Some(pdf2::ObjectId::new(5, 0)),
            Some((16, 16)),
            0,
        )
        .expect("decode unchanged");
        assert_eq!((unchanged.width(), unchanged.height()), (8, 8));
    }
}
