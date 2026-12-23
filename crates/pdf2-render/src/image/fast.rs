//! Byte-table conversion for the full-image 8-bit decode path.
//!
//! Every 8-bit sample maps through `/Decode` to the same colour component
//! whatever pixel it sits in, so the mapping and clamp are tabulated once per
//! component. Device Gray, RGB, CMYK and simple Indexed spaces then finish with
//! a byte or f64 table lookup per pixel instead of repeating the decode
//! arithmetic and `Color::to_bytes` conversion for every sample. The table
//! computes the exact same expressions in the same order as the generic loop.

use super::{ColourSpace, colour_at};
use crate::canvas::{Color, component_to_byte};

/// Convert `data` (one 8-bit sample per component, `per_pixel` components per
/// pixel) into RGB pixels for `colours`, appending to `pixels`.
#[allow(clippy::too_many_arguments)]
pub(super) fn full_image_pixels(
    colours: &ColourSpace,
    data: &[u8],
    per_pixel: usize,
    decode: &[(f64, f64)],
    indexed: bool,
    pixels: &mut Vec<[u8; 3]>,
    scratch: &mut crate::shading::ColorScratch,
) {
    let mut stack_mapped = [[0.0_f64; 256]; 4];
    let mut heap_mapped = Vec::new();
    if per_pixel > 4 {
        heap_mapped.resize(per_pixel, [0.0_f64; 256]);
    }
    let mapped: &mut [[f64; 256]] = if per_pixel <= 4 {
        &mut stack_mapped[..per_pixel]
    } else {
        &mut heap_mapped
    };
    for (slot, table) in mapped.iter_mut().enumerate() {
        let (from, to) = decode[slot];
        for (word, cell) in table.iter_mut().enumerate() {
            #[allow(clippy::cast_precision_loss)]
            let value = word as f64;
            let mapped_sample = from + value / 255.0 * (to - from);
            *cell = if indexed {
                (mapped_sample / 255.0).clamp(0.0, 1.0)
            } else {
                colours.clamp_component(slot, mapped_sample)
            };
        }
    }
    match colours {
        ColourSpace::Gray if per_pixel == 1 => {
            let mut table = [[0_u8; 3]; 256];
            for (word, cell) in table.iter_mut().enumerate() {
                *cell = [component_to_byte(mapped[0][word]); 3];
            }
            pixels.extend(
                data.as_chunks::<1>()
                    .0
                    .iter()
                    .map(|sample| table[usize::from(sample[0])]),
            );
        }
        ColourSpace::Rgb if per_pixel == 3 => {
            let mut tables = [[0_u8; 256]; 3];
            for (slot, table) in tables.iter_mut().enumerate() {
                for (word, cell) in table.iter_mut().enumerate() {
                    *cell = component_to_byte(mapped[slot][word]);
                }
            }
            pixels.extend(data.as_chunks::<3>().0.iter().map(|sample| {
                [
                    tables[0][usize::from(sample[0])],
                    tables[1][usize::from(sample[1])],
                    tables[2][usize::from(sample[2])],
                ]
            }));
        }
        ColourSpace::Cmyk if per_pixel == 4 => {
            pixels.extend(data.as_chunks::<4>().0.iter().map(|sample| {
                Color::from_cmyk(
                    mapped[0][usize::from(sample[0])],
                    mapped[1][usize::from(sample[1])],
                    mapped[2][usize::from(sample[2])],
                    mapped[3][usize::from(sample[3])],
                )
                .to_bytes()
            }));
        }
        ColourSpace::Indexed { base, .. }
            if matches!(
                **base,
                ColourSpace::Gray | ColourSpace::Rgb | ColourSpace::Cmyk
            ) =>
        {
            let mut table = [[0_u8; 3]; 256];
            for (word, cell) in table.iter_mut().enumerate() {
                let mut components = [0.0_f64; 4];
                components[0] = mapped[0][word];
                *cell = colour_at(colours, &components, scratch).to_bytes();
            }
            pixels.extend(
                data.as_chunks::<1>()
                    .0
                    .iter()
                    .map(|sample| table[usize::from(sample[0])]),
            );
        }
        _ => {
            let mut stack_components = [0.0_f64; 4];
            let mut heap_components = Vec::new();
            if per_pixel > 4 {
                heap_components.resize(per_pixel, 0.0);
            }
            let components: &mut [f64] = if per_pixel <= 4 {
                &mut stack_components[..per_pixel]
            } else {
                &mut heap_components
            };
            for sample in data.chunks_exact(per_pixel) {
                for slot in 0..per_pixel {
                    components[slot] = mapped[slot][usize::from(sample[slot])];
                }
                pixels.push(colour_at(colours, components, scratch).to_bytes());
            }
        }
    }
}
