//! Streaming decode and box-filter downscale of large 8-bit images.

use super::{ColourSpace, Image, colour_at, decode_ranges_with_default};
use crate::decode_util::{check_allocation, limit_error};
use crate::{Error, Result};
use pdf2::{Document, Object, Stream};

impl Image {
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
    pub(super) fn from_stream_downscaled(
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
        let what = "the streaming accumulators of an image";
        let cells = (tw as usize)
            .checked_mul(th as usize)
            .ok_or_else(|| limit_error(document, what))?;
        let columns = (tw as usize).checked_mul(12).and_then(|bytes| {
            (th as usize)
                .checked_mul(4)
                .and_then(|rows| bytes.checked_add(rows))
        });
        let allocation = per_pixel
            .checked_mul(4)
            .and_then(|cell| cell.checked_add(3))
            .and_then(|cell| cells.checked_mul(cell))
            .and_then(|grid| columns.and_then(|columns| grid.checked_add(columns)));
        check_allocation(document, allocation, what)?;
        // The map from a source column to a target column depends only on the
        // column and is monotone, so it is one contiguous source run per target
        // column (and one count per target row) instead of a float calculation
        // and a gather into a cell per source sample. Byte offsets are
        // precomputed so the per-row loop does no multiplication or index
        // conversion.
        let x_scale = f64::from(tw) / f64::from(width);
        let y_scale = f64::from(th) / f64::from(height);
        let row_bytes = (width as usize) * stride;
        let mut col_start = vec![usize::MAX; tw as usize];
        let mut col_end = vec![0_usize; tw as usize];
        for sx in 0..width {
            let tx = (((f64::from(sx) + 0.5) * x_scale).floor() as u32).min(tw - 1);
            let tx = tx as usize;
            if col_start[tx] == usize::MAX {
                col_start[tx] = sx as usize * stride;
            }
            col_end[tx] = (sx as usize + 1) * stride;
        }
        // The target is clamped to the source width, so a monotone mapping with
        // step ≤ 1 covers every column; keep a `start == end` run for an empty
        // one anyway so the row loops need no per-cell sentinel check.
        let mut runs = col_start;
        for (start, end) in runs.iter_mut().zip(&col_end) {
            if *start == usize::MAX {
                *start = *end;
            }
        }
        let col_count: Vec<u32> = runs
            .iter()
            .zip(&col_end)
            .map(|(&start, &end)| u32::try_from((end - start) / stride).unwrap_or(u32::MAX))
            .collect();
        // An exact integer downscale (the common case: 2x2, 3x3, 4x4 scans)
        // maps every source row to equal contiguous runs, so the row loop can
        // walk fixed-size chunks without indexing the run table or matching on
        // each run's length.
        let first_run = col_end[0].saturating_sub(runs[0]);
        let uniform_run = (first_run > 0
            && runs[0] == 0
            && col_end.last().copied() == Some(row_bytes)
            && runs
                .iter()
                .zip(&col_end)
                .all(|(&start, &end)| end.saturating_sub(start) == first_run))
        .then_some(first_run);
        // Distinct column counts are one or two for a downscale (the column
        // mapping splits width into floor/ceil width/tw runs), so their
        // reciprocals are computed once per target row instead of once per
        // cell — the per-cell divisions the old loop paid on every change of
        // column width.
        let mut unique_columns: Vec<u32> = Vec::new();
        let mut col_group: Vec<usize> = Vec::with_capacity(tw as usize);
        for &columns in &col_count {
            let group = match unique_columns.iter().position(|&value| value == columns) {
                Some(index) => index,
                None => {
                    unique_columns.push(columns);
                    unique_columns.len() - 1
                }
            };
            col_group.push(group);
        }
        let mut invs = vec![0.0_f64; unique_columns.len()];
        let mut row_count = vec![0_u32; th as usize];
        for sy in 0..height {
            let ty = (((f64::from(sy) + 0.5) * y_scale).floor() as u32).min(th - 1);
            row_count[ty as usize] += 1;
        }
        // One target row's accumulator is reused for every source row that maps
        // to it, and finalised as soon as the source moves to the next target
        // row. A row of accumulators is cache-sized (tw × components words)
        // instead of a cells-sized buffer, so the decoded image never builds a
        // multi-megabyte accumulator grid and the finalise pass reads hot data.
        let mut row_sums = vec![0_u32; tw as usize * per_pixel];
        let fast_rgb = !indexed && per_pixel == 3 && matches!(colours, ColourSpace::Rgb);
        // For an RGB downscale every target cell finalises the same way for a
        // given row count and column group, and its sum is an integer in
        // 0..=rows*columns*255. Precompute the exact mapped byte per component
        // and sum once per distinct (row count, column group) where the table
        // stays small, replacing three f64 conversions with three lookups.
        let mut fast_rgb_luts: Vec<[Vec<u8>; 3]> = Vec::new();
        let mut unique_rows: Vec<u32> = Vec::new();
        if fast_rgb {
            for &rows in &row_count {
                if !unique_rows.contains(&rows) {
                    unique_rows.push(rows);
                }
            }
            let mut fits = unique_rows.len() <= 4
                && unique_rows.len().saturating_mul(unique_columns.len()) <= 8;
            if fits {
                let [(from0, to0), (from1, to1), (from2, to2)] = [decode[0], decode[1], decode[2]];
                let channels = [
                    (from0, to0 - from0),
                    (from1, to1 - from1),
                    (from2, to2 - from2),
                ];
                let mut total = 0_usize;
                for &rows in &unique_rows {
                    for &columns in &unique_columns {
                        let Some(max_sum) = rows
                            .checked_mul(columns)
                            .and_then(|samples| samples.checked_mul(255))
                        else {
                            fits = false;
                            break;
                        };
                        if max_sum > 16_384 || total + (max_sum as usize + 1) * 3 > 512 * 1024 {
                            fits = false;
                            break;
                        }
                        total += (max_sum as usize + 1) * 3;
                        let count = rows * columns;
                        let inv = if count == 0 {
                            0.0
                        } else {
                            1.0 / f64::from(count)
                        };
                        let mut luts: [Vec<u8>; 3] = [Vec::new(), Vec::new(), Vec::new()];
                        for (table, &(from, span)) in luts.iter_mut().zip(&channels) {
                            table.reserve(max_sum as usize + 1);
                            for sum in 0..=max_sum {
                                let mapped = from + f64::from(sum) * inv / 255.0 * span;
                                table.push(crate::canvas::component_to_byte(mapped));
                            }
                        }
                        fast_rgb_luts.push(luts);
                    }
                    if !fits {
                        break;
                    }
                }
                if !fits {
                    fast_rgb_luts.clear();
                }
            }
        }
        let cols = tw as usize;
        let mut pixels: Vec<[u8; 3]> = vec![[0; 3]; cells];
        let mut tint_scratch = crate::shading::ColorScratch::default();
        let mut emit_row = |ty: usize, sums_row: &[u32], out: &mut [[u8; 3]]| {
            let rows = row_count[ty];
            if fast_rgb
                && fast_rgb_luts.len() == 1
                && unique_columns.len() == 1
                && unique_rows.first() == Some(&rows)
            {
                let [table0, table1, table2] = &fast_rgb_luts[0];
                for (cell, destination) in sums_row.as_chunks::<3>().0.iter().zip(out.iter_mut()) {
                    *destination = [
                        table0[cell[0] as usize],
                        table1[cell[1] as usize],
                        table2[cell[2] as usize],
                    ];
                }
                return;
            }
            for (inv, &columns) in invs.iter_mut().zip(&unique_columns) {
                let count = rows * columns;
                *inv = if count == 0 {
                    0.0
                } else {
                    1.0 / f64::from(count)
                };
            }
            if fast_rgb {
                let row_lut = if fast_rgb_luts.is_empty() {
                    None
                } else {
                    unique_rows
                        .iter()
                        .position(|&value| value == rows)
                        .map(|index| index * unique_columns.len())
                };
                if let Some(base) = row_lut {
                    for (tx, (destination, &group)) in out.iter_mut().zip(&col_group).enumerate() {
                        let cell = tx * 3;
                        let [table0, table1, table2] = &fast_rgb_luts[base + group];
                        *destination = [
                            table0[sums_row[cell] as usize],
                            table1[sums_row[cell + 1] as usize],
                            table2[sums_row[cell + 2] as usize],
                        ];
                    }
                } else {
                    let [(from0, to0), (from1, to1), (from2, to2)] =
                        [decode[0], decode[1], decode[2]];
                    let (span0, span1, span2) = (to0 - from0, to1 - from1, to2 - from2);
                    for (tx, (destination, &group)) in out.iter_mut().zip(&col_group).enumerate() {
                        let inv = invs[group];
                        let cell = tx * 3;
                        let mapped = [
                            from0 + f64::from(sums_row[cell]) * inv / 255.0 * span0,
                            from1 + f64::from(sums_row[cell + 1]) * inv / 255.0 * span1,
                            from2 + f64::from(sums_row[cell + 2]) * inv / 255.0 * span2,
                        ];
                        *destination = mapped.map(crate::canvas::component_to_byte);
                    }
                }
            } else {
                for (tx, (destination, &group)) in out.iter_mut().zip(&col_group).enumerate() {
                    let inv = invs[group];
                    let mut components = [0.0_f64; 4];
                    for slot in 0..per_pixel {
                        let (from, to) = decode[slot];
                        let averaged = f64::from(sums_row[tx * per_pixel + slot]) * inv;
                        let mapped = from + averaged / 255.0 * (to - from);
                        components[slot] = if indexed {
                            (mapped / 255.0).clamp(0.0, 1.0)
                        } else {
                            mapped.clamp(0.0, 1.0)
                        };
                    }
                    *destination = colour_at(colours, &components, &mut tint_scratch).to_bytes();
                }
            }
        };
        let mut current_ty: Option<usize> = None;
        let mut source_row = 0_u32;
        document.decode_stream_rows(stream, row_bytes, |row| -> Result<()> {
            if row.len() < row_bytes {
                return Err(Error::malformed(
                    "image data is shorter than width × height × components",
                ));
            }
            let ty =
                (((f64::from(source_row) + 0.5) * y_scale).floor() as u32).min(th - 1) as usize;
            source_row += 1;
            let previous = current_ty;
            if previous != Some(ty) {
                if let Some(prev) = previous {
                    emit_row(prev, &row_sums, &mut pixels[prev * cols..(prev + 1) * cols]);
                    row_sums.fill(0);
                }
                let from = previous.map_or(0, |prev| prev + 1);
                for skipped in from..ty {
                    emit_row(
                        skipped,
                        &row_sums,
                        &mut pixels[skipped * cols..(skipped + 1) * cols],
                    );
                }
                current_ty = Some(ty);
            }
            let target = &mut row_sums[..tw as usize * per_pixel];
            match per_pixel {
                1 => {
                    for ((&start, &end), cell) in runs.iter().zip(&col_end).zip(target.iter_mut()) {
                        let mut sum = 0_u32;
                        for byte in &row[start..end] {
                            sum += u32::from(*byte);
                        }
                        *cell += sum;
                    }
                }
                3 if uniform_run == Some(12) => {
                    for (run, cell) in row
                        .as_chunks::<12>()
                        .0
                        .iter()
                        .zip(target.as_chunks_mut::<3>().0)
                    {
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
                }
                3 => {
                    for ((&start, &end), cell) in
                        runs.iter().zip(&col_end).zip(target.as_chunks_mut::<3>().0)
                    {
                        {
                            let run = &row[start..end];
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
                                    s0 = u32::from(run[0])
                                        + u32::from(run[3])
                                        + u32::from(run[6])
                                        + u32::from(run[9]);
                                    s1 = u32::from(run[1])
                                        + u32::from(run[4])
                                        + u32::from(run[7])
                                        + u32::from(run[10]);
                                    s2 = u32::from(run[2])
                                        + u32::from(run[5])
                                        + u32::from(run[8])
                                        + u32::from(run[11]);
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
                    }
                }
                4 => {
                    for ((&start, &end), cell) in
                        runs.iter().zip(&col_end).zip(target.as_chunks_mut::<4>().0)
                    {
                        let run = &row[start..end];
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
                _ => {
                    for ((&start, &end), cell) in runs
                        .iter()
                        .zip(&col_end)
                        .zip(target.chunks_exact_mut(per_pixel))
                    {
                        for pixel in row[start..end].chunks_exact(stride) {
                            for slot in 0..per_pixel {
                                cell[slot] += u32::from(pixel[slot]);
                            }
                        }
                    }
                }
            }
            Ok(())
        })?;
        if let Some(prev) = current_ty {
            emit_row(prev, &row_sums, &mut pixels[prev * cols..(prev + 1) * cols]);
            row_sums.fill(0);
            for trailing in (prev + 1)..th as usize {
                emit_row(
                    trailing,
                    &row_sums,
                    &mut pixels[trailing * cols..(trailing + 1) * cols],
                );
            }
        } else {
            for trailing in 0..th as usize {
                emit_row(
                    trailing,
                    &row_sums,
                    &mut pixels[trailing * cols..(trailing + 1) * cols],
                );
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
}
