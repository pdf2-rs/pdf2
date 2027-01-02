//! Row accumulation for the streaming image downscale.
//!
//! One decoded source row is summed into the target row's per-cell RGB
//! accumulators. Uniform integer downscales walk fixed-size chunks and
//! contiguous non-uniform runs advance one cursor, avoiding the two run-table
//! loads and per-cell slice bounds checks of the general loop; every path adds
//! the same integer sums to the same cells. The sums are `u64` because a large
//! 8-bit image drawn tiny accumulates past `u32::MAX` (the whole-image path
//! sums in `u64` too); the LUT fast path is only built when they cannot.

/// Sum a uniform-run row four target cells at a time.
///
/// Four neighbouring cells and their fixed-size runs are loaded together, so
/// the compiler can unroll the small inner block and keep the source and
/// accumulator loads in registers; the leftover cells and runs take the same
/// per-cell path. Every cell's integer sum is identical to the scalar `+=`
/// form (`$bytes` source bytes = `$pixels` RGB pixels per cell).
macro_rules! uniform_sums {
    ($cells:expr, $row:expr, $bytes:literal, $pixels:literal) => {{
        let count = $cells.len().min($row.len() / $bytes);
        let grouped = count / 4 * 4;
        let (cells_grouped, cells_tail) = $cells[..count].split_at_mut(grouped);
        let (row_grouped, row_tail) = $row[..count * $bytes].split_at(grouped * $bytes);
        for (group, run) in cells_grouped
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .zip(row_grouped.as_chunks::<{ $bytes * 4 }>().0)
        {
            for (slot, cell) in group.iter_mut().enumerate() {
                let base = slot * $bytes;
                let mut sums = [0_u64; 3];
                for pixel in 0..$pixels {
                    let at = base + pixel * 3;
                    sums[0] += u64::from(run[at]);
                    sums[1] += u64::from(run[at + 1]);
                    sums[2] += u64::from(run[at + 2]);
                }
                cell[0] += sums[0];
                cell[1] += sums[1];
                cell[2] += sums[2];
            }
        }
        for (cell, run) in cells_tail.iter_mut().zip(row_tail.as_chunks::<$bytes>().0) {
            let mut sums = [0_u64; 3];
            for pixel in 0..$pixels {
                let at = pixel * 3;
                sums[0] += u64::from(run[at]);
                sums[1] += u64::from(run[at + 1]);
                sums[2] += u64::from(run[at + 2]);
            }
            cell[0] += sums[0];
            cell[1] += sums[1];
            cell[2] += sums[2];
        }
    }};
}

pub(super) fn accumulate_rgb(
    row: &[u8],
    target: &mut [u64],
    runs: &[usize],
    col_end: &[usize],
    uniform_run: Option<usize>,
    period_121: bool,
) {
    let cells = target.as_chunks_mut::<3>().0;
    if let Some(bytes) = uniform_run {
        match bytes {
            3 => {
                uniform_sums!(cells, row, 3, 1);
                return;
            }
            6 => {
                uniform_sums!(cells, row, 6, 2);
                return;
            }
            9 => {
                uniform_sums!(cells, row, 9, 3);
                return;
            }
            12 => {
                uniform_sums!(cells, row, 12, 4);
                return;
            }
            _ => {}
        }
    }
    if period_121 {
        for (group, run) in cells
            .as_chunks_mut::<3>()
            .0
            .iter_mut()
            .zip(row.as_chunks::<12>().0.iter())
        {
            group[0][0] += u64::from(run[0]);
            group[0][1] += u64::from(run[1]);
            group[0][2] += u64::from(run[2]);
            group[1][0] += u64::from(run[3]) + u64::from(run[6]);
            group[1][1] += u64::from(run[4]) + u64::from(run[7]);
            group[1][2] += u64::from(run[5]) + u64::from(run[8]);
            group[2][0] += u64::from(run[9]);
            group[2][1] += u64::from(run[10]);
            group[2][2] += u64::from(run[11]);
        }
        return;
    }
    for ((&start, &end), cell) in runs.iter().zip(col_end).zip(cells) {
        sum_cell(cell, &row[start..end]);
    }
}

/// Add one target cell's source pixels to its three component sums.
#[inline]
fn sum_cell(cell: &mut [u64; 3], run: &[u8]) {
    let (mut s0, mut s1, mut s2) = (0_u64, 0_u64, 0_u64);
    match run.len() {
        3 => {
            s0 = u64::from(run[0]);
            s1 = u64::from(run[1]);
            s2 = u64::from(run[2]);
        }
        6 => {
            s0 = u64::from(run[0]) + u64::from(run[3]);
            s1 = u64::from(run[1]) + u64::from(run[4]);
            s2 = u64::from(run[2]) + u64::from(run[5]);
        }
        9 => {
            s0 = u64::from(run[0]) + u64::from(run[3]) + u64::from(run[6]);
            s1 = u64::from(run[1]) + u64::from(run[4]) + u64::from(run[7]);
            s2 = u64::from(run[2]) + u64::from(run[5]) + u64::from(run[8]);
        }
        12 => {
            s0 = u64::from(run[0]) + u64::from(run[3]) + u64::from(run[6]) + u64::from(run[9]);
            s1 = u64::from(run[1]) + u64::from(run[4]) + u64::from(run[7]) + u64::from(run[10]);
            s2 = u64::from(run[2]) + u64::from(run[5]) + u64::from(run[8]) + u64::from(run[11]);
        }
        _ => {
            for pixel in run.as_chunks::<3>().0 {
                s0 += u64::from(pixel[0]);
                s1 += u64::from(pixel[1]);
                s2 += u64::from(pixel[2]);
            }
        }
    }
    cell[0] += s0;
    cell[1] += s1;
    cell[2] += s2;
}
