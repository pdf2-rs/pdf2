//! `/Matte` un-blending for `/DCTDecode` images (`11.6.5.2`).
//!
//! The generic image path un-blends source components after `/Decode` and
//! before the colour space sees them. The JPEG path decodes straight to RGB
//! or CMYK bytes, so this applies the same inversion per source component
//! before converting. A YCCK image (Adobe APP14 transform 2) is reconstructed
//! to the CMYK samples its `/Matte` array names first, because
//! `jpeg-decoder` hands back the YCbCr-converted planes and an inverted K.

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
            // YCCK (Adobe APP14 transform 2) always reconstructs the CMYK
            // samples by subtracting every byte from 255, exactly as the
            // managed non-`/Matte` path does. Plain CMYK keeps the
            // established Adobe inversion rule: the inversion is undone
            // unless the writer stated it as a /Decode array.
            let invert = !matches!(adobe, None | Some(2)) && !stated_decode;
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::image::ColourSpace;

    #[test]
    fn ycck_matte_unblends_the_reconstructed_cmyk_samples() {
        // jpeg-decoder's YCCK output is [C, M, Y, K]; the /Matte array is in
        // the image's CMYK space, so un-blending runs on those samples.
        let raw = [0_u8, 128, 255, 64];
        // A YCCK writer states the Adobe inversion as /Decode [1 0 ...].
        let decode = [(1.0, 0.0); 4];
        let matte = [0.25, 0.5, 0.0, 0.75];
        let alpha = [128_u8];
        let colours = ColourSpace::Cmyk;
        let out = unmatte(
            &raw,
            jpeg_decoder::PixelFormat::CMYK32,
            Some(2),
            true,
            &decode,
            &matte,
            &alpha,
            &colours,
        )
        .expect("YCCK matte");
        // a = 128/255 and c = (c' - m(1-a))/a, clamped:
        //   C: (0 - 0.25(1-a))/a -> 0; M: (128/255 - 0.5(1-a))/a -> 0.50390625
        //   Y: (1 - 0)/a -> 1; K: (64/255 - 0.75(1-a))/a -> 0
        // Color::from_cmyk(0, 0.50390625, 1, 0) = (1, 0.49609375, 0).
        assert_eq!(out, vec![[255, 127, 0]]);
    }
}
