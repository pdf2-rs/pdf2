//! Image `/SMask` decoding and resampling (`8.9.5.3`, `11.6.5.2`).

use super::{Image, MAX_MASK_DEPTH, integer};
use crate::{Error, Result};
use pdf2::{Document, Stream};

impl Image {
    /// Decode an `/SMask` image into one luminosity (0–1) per sample of the
    /// image it masks. The mask is a grayscale image sampled at the colour
    /// image's resolution; its own dimensions are independent unless `/Matte`
    /// is present (Table 143), and a transparency group (`/G`) is not honoured
    /// by this rasteriser.
    pub(super) fn soft_mask_alpha(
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
        // Read the source dimensions before the decode: the comparison is about
        // the source, not the box either image is filtered into.
        let mask_width = integer(document, mask.dict(), b"Width")?;
        let mask_height = integer(document, mask.dict(), b"Height")?;
        if mask.dict().get(b"Matte").is_some() && (mask_width != width || mask_height != height) {
            return Err(Error::malformed(
                "an /SMask with /Matte whose dimensions differ from the image it masks",
            ));
        }
        // The grid the colour image decodes to: the capped target when smaller
        // than the image, otherwise its native resolution.
        let (out_width, out_height) = match target {
            Some((tw, th)) if tw < width || th < height => (tw.max(1), th.max(1)),
            _ => (width, height),
        };
        // Decode the mask at that same grid when it is at least as large; a
        // smaller mask is decoded natively and sampled across the unit square.
        let mask_image = Self::from_stream_with_target(
            document,
            mask,
            None,
            Some((out_width, out_height)),
            depth,
            None,
            None,
        )?;
        let alpha = if mask_image.width == out_width && mask_image.height == out_height {
            mask_image.pixels.iter().map(|[r, _, _]| *r).collect()
        } else {
            let mut out = Vec::with_capacity((out_width as usize) * (out_height as usize));
            for y in 0..out_height {
                let my = (((f64::from(y) + 0.5) * f64::from(mask_image.height)
                    / f64::from(out_height)) as u32)
                    .min(mask_image.height.saturating_sub(1));
                for x in 0..out_width {
                    let mx = (((f64::from(x) + 0.5) * f64::from(mask_image.width)
                        / f64::from(out_width)) as u32)
                        .min(mask_image.width.saturating_sub(1));
                    out.push(
                        mask_image.pixels
                            [(my as usize) * (mask_image.width as usize) + mx as usize][0],
                    );
                }
            }
            out
        };
        Ok(Some(alpha))
    }
}
