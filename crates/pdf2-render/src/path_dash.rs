//! Splitting a flattened polyline into the "on" runs of a dash pattern.
//!
//! A long segment crossed by a tiny dash pattern emits one run per dash piece;
//! the caller's shared budget bounds that amplification across a whole stroke.

use crate::geom::Point;
use crate::path::Dash;
use crate::{Error, Result};

/// Most dash pieces one stroked fill may emit across all its polylines.
pub(crate) const MAX_DASH_SEGMENTS: usize = 65_536;

/// Split a device-space polyline into the "on" runs of a dash pattern.
/// Lengths scale by the square root of the CTM determinant.
pub(crate) fn dash_polyline(
    polyline: &[Point],
    dash: &Dash,
    ctm_scale: f64,
    budget: &mut usize,
) -> Result<Vec<Vec<Point>>> {
    if dash.is_solid() || polyline.len() < 2 {
        return Ok(vec![polyline.to_vec()]);
    }
    // 8.4.3.6: an odd array is extended by repeating the array a second time.
    let mut lengths: Vec<f64> = dash.pattern.iter().map(|l| (l * ctm_scale).abs()).collect();
    if lengths.len() % 2 == 1 {
        lengths.extend(lengths.clone());
    }
    // Zero-length entries still occupy their alternation slot.
    let pattern: Vec<f64> = lengths
        .into_iter()
        .filter_map(|l| l.is_finite().then_some(if l <= 1e-9 { 0.0 } else { l }))
        .collect();
    if pattern.is_empty() || pattern.iter().all(|l| *l == 0.0) {
        return Ok(vec![polyline.to_vec()]);
    }
    let mut runs = Vec::new();
    let mut current_run: Vec<Point> = Vec::new();
    let mut index = 0usize;
    let mut remaining = pattern[0];
    // Reduce phase modulo the pattern length: a huge phase would spin.
    let total: f64 = pattern.iter().sum();
    let mut phase = dash.phase * ctm_scale;
    if !(phase > 0.0 && phase.is_finite() && total.is_finite()) {
        phase = 0.0;
    } else {
        phase %= total;
    }
    fn advance(pattern: &[f64], index: &mut usize, remaining: &mut f64) {
        *index = (*index + 1) % pattern.len();
        *remaining = pattern[*index];
    }
    while phase > 0.0 {
        if remaining > 0.0 && phase < remaining {
            remaining -= phase;
            break;
        }
        phase -= remaining.max(0.0);
        advance(&pattern, &mut index, &mut remaining);
    }
    while remaining <= 0.0 {
        advance(&pattern, &mut index, &mut remaining);
    }
    let mut on = index.is_multiple_of(2);
    if on {
        current_run.push(polyline[0]);
    }
    for window in polyline.array_windows::<2>() {
        let mut start = window[0];
        let end = window[1];
        let dx = end.x - start.x;
        let dy = end.y - start.y;
        let length = (dx * dx + dy * dy).sqrt();
        if length <= 1e-12 {
            continue;
        }
        let unit_x = dx / length;
        let unit_y = dy / length;
        let mut travelled = 0.0;
        while travelled < length {
            while remaining <= 0.0 {
                advance(&pattern, &mut index, &mut remaining);
                on = index.is_multiple_of(2);
            }
            if *budget == 0 {
                return Err(Error::TooMany {
                    what: "dash segments",
                    limit: MAX_DASH_SEGMENTS,
                });
            }
            *budget -= 1;
            let step = remaining.min(length - travelled);
            let next = Point::new(start.x + unit_x * step, start.y + unit_y * step);
            if on {
                if current_run.is_empty() {
                    current_run.push(start);
                }
                current_run.push(next);
            }
            travelled += step;
            remaining -= step;
            if remaining <= 1e-9 {
                if on && current_run.len() > 1 {
                    runs.push(std::mem::take(&mut current_run));
                }
                advance(&pattern, &mut index, &mut remaining);
                on = index.is_multiple_of(2);
            }
            start = next;
        }
    }
    if on && current_run.len() > 1 {
        runs.push(current_run);
    }
    Ok(runs)
}
