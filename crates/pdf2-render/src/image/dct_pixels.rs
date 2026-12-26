//! DCT sample conversion after colour-key masking and optional `/Matte` handling.

use super::{ColourSpace, dct_convert};
use crate::canvas::Color;

/// Convert decoder samples to RGB through the image's selected colour space.
#[allow(clippy::too_many_arguments)]
pub(super) fn pixels(
    raw: &[u8],
    count: usize,
    components: usize,
    format: jpeg_decoder::PixelFormat,
    adobe: Option<u8>,
    stated_decode: bool,
    decode: &[(f64, f64)],
    colours: &ColourSpace,
) -> Vec<[u8; 3]> {
    if format == jpeg_decoder::PixelFormat::CMYK32 {
        if adobe == Some(2) {
            // YCCK (Adobe APP14 transform 2): jpeg-decoder hands back the
            // converted RGB planes and the inverted K sample. A managed space
            // needs the four CMYK samples, so reconstruct them before applying
            // every channel's /Decode range. The naive branch remains unchanged
            // for DeviceCMYK and explicit naive defaults.
            if dct_convert::managed_cmyk(colours) {
                let lut = dct_convert::ycck_lut(decode);
                let mut scratch = crate::shading::ColorScratch::default();
                raw[..count]
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .map(|pixel| {
                        let ink = [
                            lut[0][usize::from(pixel[0])],
                            lut[1][usize::from(pixel[1])],
                            lut[2][usize::from(pixel[2])],
                            lut[3][usize::from(pixel[3])],
                        ];
                        dct_convert::cmyk_color(colours, &ink, &mut scratch).to_bytes()
                    })
                    .collect()
            } else {
                let inverted = decode[0].0 > decode[0].1;
                raw[..count]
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
            }
        } else {
            // jpeg-decoder un-inverts four-component CMYK data; PDF 7.4.8
            // applies the Adobe inversion only when the writer did not state
            // it as a /Decode array, so reconstruct the sample the PDF /Decode
            // ranges act on.
            let invert = adobe.is_some() && !stated_decode;
            // The /Decode mapping of a sample byte depends only on the byte
            // and the channel, so tabulate it once per image instead of
            // dividing, multiplying and clamping four components per pixel.
            let mut lut = [[0.0_f64; 256]; 4];
            for (slot, table) in lut.iter_mut().enumerate() {
                let (from, to) = decode[slot.min(decode.len() - 1)];
                let span = to - from;
                for (byte, cell) in table.iter_mut().enumerate() {
                    #[allow(clippy::cast_possible_truncation)]
                    let sample = byte as u8;
                    let post = if invert { sample } else { 255 - sample };
                    let value = f64::from(post) / 255.0;
                    *cell = (from + value * span).clamp(0.0, 1.0);
                }
            }
            let mut scratch = crate::shading::ColorScratch::default();
            raw[..count]
                .as_chunks::<4>()
                .0
                .iter()
                .map(|pixel| {
                    let ink = [
                        lut[0][usize::from(pixel[0])],
                        lut[1][usize::from(pixel[1])],
                        lut[2][usize::from(pixel[2])],
                        lut[3][usize::from(pixel[3])],
                    ];
                    dct_convert::cmyk_color(colours, &ink, &mut scratch).to_bytes()
                })
                .collect()
        }
    } else if components == 1 {
        let (from, to) = decode[0];
        let span = to - from;
        let mut table = [0_u8; 256];
        for (word, cell) in table.iter_mut().enumerate() {
            #[allow(clippy::cast_possible_truncation)]
            let byte = word as u8;
            let value = f64::from(byte) / 255.0;
            *cell = crate::canvas::component_to_byte((from + value * span).clamp(0.0, 1.0));
        }
        raw[..count]
            .iter()
            .map(|pixel| {
                let grey = table[usize::from(*pixel)];
                [grey, grey, grey]
            })
            .collect()
    } else {
        // A sample's /Decode byte mapping depends only on the byte and
        // channel, so tabulate it once per image instead of dividing,
        // multiplying and clamping three components per pixel.
        let mut tables = [[0_u8; 256]; 3];
        for (slot, table) in tables.iter_mut().enumerate() {
            let (from, to) = decode[slot.min(decode.len() - 1)];
            let span = to - from;
            for (word, cell) in table.iter_mut().enumerate() {
                #[allow(clippy::cast_possible_truncation)]
                let byte = word as u8;
                let value = f64::from(byte) / 255.0;
                *cell = crate::canvas::component_to_byte((from + value * span).clamp(0.0, 1.0));
            }
        }
        raw[..count]
            .chunks_exact(components)
            .map(|pixel| {
                [
                    tables[0][usize::from(pixel[0])],
                    tables[1][usize::from(pixel[1])],
                    tables[2][usize::from(pixel[2])],
                ]
            })
            .collect()
    }
}
