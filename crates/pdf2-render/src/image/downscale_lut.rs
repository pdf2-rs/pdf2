//! Byte lookup tables for the 8-bit RGB whole-image downscale finalise.
//!
//! Each target cell maps the average of its raw samples through `/Decode` and
//! `component_to_byte` once per component. For a given cell sample count the
//! output depends only on the integer sum of the samples, so the conversion is
//! tabulated per distinct count and the cell loop becomes three byte loads.
//! The table computes the exact expressions in the same order as the generic
//! finalise, so the resulting bytes are identical.

use crate::canvas::component_to_byte;

/// One distinct cell sample count and its three per-channel byte tables.
pub(super) struct RgbLut {
    count: u32,
    channels: [Vec<u8>; 3],
}

/// Each source column's target cell, computed once for every row.
pub(super) fn column_cells(width: u32, tw: u32, x_scale: f64) -> Vec<usize> {
    (0..width)
        .map(|sx| {
            let tx = ((f64::from(sx) + 0.5) * x_scale).floor() as u32;
            tx.min(tw - 1) as usize
        })
        .collect()
}

/// Most entries one table may hold, and the total bytes for all tables. Beyond
/// this the caller keeps the per-cell arithmetic so a pathological downscale
/// cannot allocate a huge table.
const MAX_TABLE_SUM: usize = 16_384;
const MAX_TABLE_BYTES: usize = 512 * 1024;

/// Build tables for every distinct sample count in `counts`, or `None` when
/// the tables would exceed the bounded memory.
pub(super) fn build(decode: &[(f64, f64)], counts: &[u32]) -> Option<Vec<RgbLut>> {
    let mut unique: Vec<u32> = Vec::new();
    for &count in counts {
        if !unique.contains(&count) {
            unique.push(count);
        }
    }
    let mut total = 0_usize;
    let mut luts = Vec::with_capacity(unique.len());
    for count in unique {
        let max_sum = usize::try_from(count).ok()?.checked_mul(255)?;
        if max_sum > MAX_TABLE_SUM {
            return None;
        }
        let bytes = (max_sum + 1).checked_mul(3)?;
        if total.checked_add(bytes)? > MAX_TABLE_BYTES {
            return None;
        }
        total += bytes;
        let inv = if count == 0 {
            0.0
        } else {
            1.0 / f64::from(count)
        };
        let mut channels = [Vec::new(), Vec::new(), Vec::new()];
        for (slot, channel) in channels.iter_mut().enumerate() {
            let (from, to) = decode[slot];
            channel.reserve(max_sum + 1);
            for sum in 0..=max_sum {
                #[allow(clippy::cast_precision_loss)]
                let averaged = sum as f64 * inv;
                let mapped = from + averaged / 255.0 * (to - from);
                channel.push(component_to_byte(mapped));
            }
        }
        luts.push(RgbLut { count, channels });
    }
    Some(luts)
}

/// Append one RGB pixel per cell using the tables for the cell's sample count.
pub(super) fn apply(luts: &[RgbLut], counts: &[u32], sums: &[u64], pixels: &mut Vec<[u8; 3]>) {
    if luts.len() == 1 {
        let lut = &luts[0];
        for cell in 0..counts.len() {
            let base = cell * 3;
            pixels.push([
                lut.channels[0][sums[base] as usize],
                lut.channels[1][sums[base + 1] as usize],
                lut.channels[2][sums[base + 2] as usize],
            ]);
        }
        return;
    }
    for (cell, &count) in counts.iter().enumerate() {
        let Some(lut) = luts.iter().find(|lut| lut.count == count) else {
            continue;
        };
        let base = cell * 3;
        pixels.push([
            lut.channels[0][sums[base] as usize],
            lut.channels[1][sums[base + 1] as usize],
            lut.channels[2][sums[base + 2] as usize],
        ]);
    }
}
