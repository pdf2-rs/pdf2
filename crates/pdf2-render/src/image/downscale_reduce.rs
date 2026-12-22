//! Row accumulation for the streaming image downscale.
//!
//! One decoded source row is summed into the target row's per-cell RGB
//! accumulators. Uniform integer downscales walk fixed-size chunks and
//! contiguous non-uniform runs advance one cursor, avoiding the two run-table
//! loads and per-cell slice bounds checks of the general loop; every path adds
//! the same integer sums to the same cells.

pub(super) fn accumulate_rgb(
    row: &[u8],
    target: &mut [u32],
    runs: &[usize],
    col_end: &[usize],
    uniform_run: Option<usize>,
    period_121: bool,
) {
    let cells = target.as_chunks_mut::<3>().0;
    if let Some(bytes) = uniform_run {
        match bytes {
            3 => {
                for (cell, pixel) in cells.iter_mut().zip(row.as_chunks::<3>().0) {
                    cell[0] += u32::from(pixel[0]);
                    cell[1] += u32::from(pixel[1]);
                    cell[2] += u32::from(pixel[2]);
                }
                return;
            }
            6 => {
                for (cell, run) in cells.iter_mut().zip(row.as_chunks::<6>().0) {
                    cell[0] += u32::from(run[0]) + u32::from(run[3]);
                    cell[1] += u32::from(run[1]) + u32::from(run[4]);
                    cell[2] += u32::from(run[2]) + u32::from(run[5]);
                }
                return;
            }
            9 => {
                for (cell, run) in cells.iter_mut().zip(row.as_chunks::<9>().0) {
                    cell[0] += u32::from(run[0]) + u32::from(run[3]) + u32::from(run[6]);
                    cell[1] += u32::from(run[1]) + u32::from(run[4]) + u32::from(run[7]);
                    cell[2] += u32::from(run[2]) + u32::from(run[5]) + u32::from(run[8]);
                }
                return;
            }
            12 => {
                for (cell, run) in cells.iter_mut().zip(row.as_chunks::<12>().0) {
                    cell[0] += u32::from(run[0])
                        + u32::from(run[3])
                        + u32::from(run[6])
                        + u32::from(run[9]);
                    cell[1] += u32::from(run[1])
                        + u32::from(run[4])
                        + u32::from(run[7])
                        + u32::from(run[10]);
                    cell[2] += u32::from(run[2])
                        + u32::from(run[5])
                        + u32::from(run[8])
                        + u32::from(run[11]);
                }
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
            group[0][0] += u32::from(run[0]);
            group[0][1] += u32::from(run[1]);
            group[0][2] += u32::from(run[2]);
            group[1][0] += u32::from(run[3]) + u32::from(run[6]);
            group[1][1] += u32::from(run[4]) + u32::from(run[7]);
            group[1][2] += u32::from(run[5]) + u32::from(run[8]);
            group[2][0] += u32::from(run[9]);
            group[2][1] += u32::from(run[10]);
            group[2][2] += u32::from(run[11]);
        }
        return;
    }
    for ((&start, &end), cell) in runs.iter().zip(col_end).zip(cells) {
        sum_cell(cell, &row[start..end]);
    }
}

/// Add one target cell's source pixels to its three component sums.
#[inline]
fn sum_cell(cell: &mut [u32; 3], run: &[u8]) {
    let (mut s0, mut s1, mut s2) = (0_u32, 0_u32, 0_u32);
    match run.len() {
        3 => {
            s0 = u32::from(run[0]);
            s1 = u32::from(run[1]);
            s2 = u32::from(run[2]);
        }
        6 => {
            s0 = u32::from(run[0]) + u32::from(run[3]);
            s1 = u32::from(run[1]) + u32::from(run[4]);
            s2 = u32::from(run[2]) + u32::from(run[5]);
        }
        9 => {
            s0 = u32::from(run[0]) + u32::from(run[3]) + u32::from(run[6]);
            s1 = u32::from(run[1]) + u32::from(run[4]) + u32::from(run[7]);
            s2 = u32::from(run[2]) + u32::from(run[5]) + u32::from(run[8]);
        }
        12 => {
            s0 = u32::from(run[0]) + u32::from(run[3]) + u32::from(run[6]) + u32::from(run[9]);
            s1 = u32::from(run[1]) + u32::from(run[4]) + u32::from(run[7]) + u32::from(run[10]);
            s2 = u32::from(run[2]) + u32::from(run[5]) + u32::from(run[8]) + u32::from(run[11]);
        }
        _ => {
            for pixel in run.as_chunks::<3>().0 {
                s0 += u32::from(pixel[0]);
                s1 += u32::from(pixel[1]);
                s2 += u32::from(pixel[2]);
            }
        }
    }
    cell[0] += s0;
    cell[1] += s1;
    cell[2] += s2;
}
