//! `/Matte` un-blending for `/DCTDecode` images (`11.6.5.2`).
//!
//! The generic image path un-blends source components after `/Decode` and
//! before the colour space sees them. The JPEG path decodes straight to RGB
//! or CMYK bytes, so this applies the same inversion per source component
//! before converting.

use super::matte::unmatte as unmatte_component;
use crate::{Error, Result};
use pdf2::{Document, Stream};

/// Decode a DCT image's `/SMask` at the grid the JPEG decode produced.
pub(super) fn smask_alpha(
    document: &Document,
    mask: &Stream,
    native: (u16, u16),
    out: (u16, u16),
    depth: usize,
) -> Result<Option<Vec<u8>>> {
    super::Image::soft_mask_alpha(
        document,
        mask,
        u32::from(native.0),
        u32::from(native.1),
        Some((u32::from(out.0), u32::from(out.1))),
        depth + 1,
    )
}

#[allow(clippy::too_many_arguments)]
pub(super) fn unmatte(
    raw: &[u8],
    format: jpeg_decoder::PixelFormat,
    adobe: Option<u8>,
    stated_decode: bool,
    decode: &[(f64, f64)],
    matte: &[f64],
    alpha: &[u8],
    colours: &super::ColourSpace,
) -> Result<Vec<[u8; 3]>> {
    let components = format.pixel_bytes();
    if matte.len() != components {
        return Err(Error::malformed(
            "a /Matte whose length differs from the image's components",
        ));
    }
    let cells = alpha.len();
    if raw.len() < cells * components {
        return Err(Error::malformed(
            "/DCTDecode payload is shorter than its header",
        ));
    }
    let mut out = Vec::with_capacity(cells);
    let range = |slot: usize| decode[slot.min(decode.len() - 1)];
    match format {
        jpeg_decoder::PixelFormat::L8 | jpeg_decoder::PixelFormat::L16 => {
            let (from, to) = range(0);
            for (pixel, a) in raw[..cells].iter().zip(alpha) {
                let value = (from + f64::from(*pixel) / 255.0 * (to - from)).clamp(0.0, 1.0);
                let sample = crate::canvas::component_to_byte(unmatte_component(
                    value,
                    matte[0],
                    f64::from(*a) / 255.0,
                ));
                out.push([sample, sample, sample]);
            }
        }
        jpeg_decoder::PixelFormat::RGB24 => {
            let (pixels, _) = raw[..cells * 3].as_chunks::<3>();
            for (pixel, a) in pixels.iter().zip(alpha) {
                let alpha = f64::from(*a) / 255.0;
                let mut rgb = [0_u8; 3];
                for (slot, value) in rgb.iter_mut().enumerate() {
                    let (from, to) = range(slot);
                    let base =
                        (from + f64::from(pixel[slot]) / 255.0 * (to - from)).clamp(0.0, 1.0);
                    *value = crate::canvas::component_to_byte(unmatte_component(
                        base,
                        matte[slot],
                        alpha,
                    ));
                }
                out.push(rgb);
            }
        }
        jpeg_decoder::PixelFormat::CMYK32 => {
            if adobe == Some(2) {
                return Err(Error::Unsupported {
                    what: "a /Matte on a YCCK /DCTDecode image",
                });
            }
            let invert = adobe.is_some() && !stated_decode;
            let mut lut = [[0.0_f64; 256]; 4];
            for (slot, table) in lut.iter_mut().enumerate() {
                let (from, to) = range(slot);
                let span = to - from;
                for (byte, cell) in table.iter_mut().enumerate() {
                    #[allow(clippy::cast_possible_truncation)]
                    let sample = byte as u8;
                    let post = if invert { sample } else { 255 - sample };
                    let value = f64::from(post) / 255.0;
                    *cell = (from + value * span).clamp(0.0, 1.0);
                }
            }
            let (pixels, _) = raw[..cells * 4].as_chunks::<4>();
            let mut scratch = crate::shading::ColorScratch::default();
            for (pixel, a) in pixels.iter().zip(alpha) {
                let alpha = f64::from(*a) / 255.0;
                let mut ink = [0.0_f64; 4];
                for (slot, value) in ink.iter_mut().enumerate() {
                    let base = lut[slot][usize::from(pixel[slot])];
                    *value = unmatte_component(base, matte[slot], alpha);
                }
                out.push(super::dct_convert::cmyk_color(colours, &ink, &mut scratch).to_bytes());
            }
        }
    }
    Ok(out)
}
