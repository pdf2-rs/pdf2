//! CMYK colour conversion shared by the DCT and DCT `/Matte` paths.

use super::{ColourSpace, colour_at};
use crate::canvas::Color;
use crate::shading::ColorScratch;

/// Whether this DCT image selected a four-component managed colour space.
/// Without `icc-default-cmyk`, the established naive conversion is retained.
pub(super) fn managed_cmyk(colours: &ColourSpace) -> bool {
    #[cfg(feature = "icc-default-cmyk")]
    {
        matches!(colours, ColourSpace::Icc { profile } if profile.components() == 4)
    }
    #[cfg(not(feature = "icc-default-cmyk"))]
    {
        let _ = colours;
        false
    }
}

/// Convert post-`/Decode`, post-`/Matte` CMYK components through the selected
/// space. The naive expression is unchanged when no managed space is selected.
pub(super) fn cmyk_color(
    colours: &ColourSpace,
    ink: &[f64; 4],
    scratch: &mut ColorScratch,
) -> Color {
    if managed_cmyk(colours) {
        return colour_at(colours, ink, scratch);
    }
    #[cfg(not(feature = "icc-default-cmyk"))]
    let _ = (colours, scratch);
    Color::from_cmyk(ink[0], ink[1], ink[2], ink[3])
}

/// Reconstruct pre-`/Decode` CMYK samples from `jpeg-decoder`'s YCCK output.
/// Its first three bytes are YCbCr-converted RGB and its fourth is inverted K;
/// subtracting every byte from 255 recovers the samples the PDF ranges act on.
pub(super) fn ycck_lut(decode: &[(f64, f64)]) -> [[f64; 256]; 4] {
    let mut lut = [[0.0_f64; 256]; 4];
    for (slot, table) in lut.iter_mut().enumerate() {
        let (from, to) = decode[slot.min(decode.len() - 1)];
        let span = to - from;
        for (byte, cell) in table.iter_mut().enumerate() {
            #[allow(clippy::cast_possible_truncation)]
            let sample = byte as u8;
            let post = 255 - sample;
            let value = f64::from(post) / 255.0;
            *cell = (from + value * span).clamp(0.0, 1.0);
        }
    }
    lut
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ycck_reconstruction_preserves_naive_decode_inversion() {
        let values = [0_u8, 1, 127, 128, 254, 255];
        for decode in [[(0.0, 1.0); 4], [(1.0, 0.0); 4]] {
            let lut = ycck_lut(&decode);
            let inverted = decode[0].0 > decode[0].1;
            for c in values {
                for m in values {
                    for y in values {
                        for k in values {
                            let pixel = [c, m, y, k];
                            let ink = [
                                lut[0][usize::from(c)],
                                lut[1][usize::from(m)],
                                lut[2][usize::from(y)],
                                lut[3][usize::from(k)],
                            ];
                            let reconstructed =
                                Color::from_cmyk(ink[0], ink[1], ink[2], ink[3]).to_bytes();
                            let k_sample = 255 - k;
                            let factor = if inverted {
                                f64::from(k_sample) / 255.0
                            } else {
                                f64::from(k) / 255.0
                            };
                            let mut red = f64::from(c) / 255.0;
                            let mut green = f64::from(m) / 255.0;
                            let mut blue = f64::from(y) / 255.0;
                            if inverted {
                                red = 1.0 - red;
                                green = 1.0 - green;
                                blue = 1.0 - blue;
                            }
                            let original =
                                Color::rgb(red * factor, green * factor, blue * factor).to_bytes();
                            assert_eq!(
                                reconstructed, original,
                                "pixel {pixel:?}, decode {decode:?}"
                            );
                        }
                    }
                }
            }
        }
    }
}
