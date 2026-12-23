//! Turning one sub-scanline's sorted edge crossings into horizontal spans.

/// Sort one sub-scanline's crossings and turn them into spans.
pub(crate) fn spans_from_crossings(
    crossings: &mut [(f64, i32)],
    even_odd: bool,
    result: &mut Vec<(f64, f64)>,
) {
    let count = crossings.len();
    if count <= 1 {
        return;
    }
    if count == 2 {
        let (first, second) = (crossings[0], crossings[1]);
        let (lo, hi) = if first.0.total_cmp(&second.0).is_gt() {
            (second, first)
        } else {
            (first, second)
        };
        if (even_odd || lo.1 != hi.1) && hi.0 > lo.0 {
            result.push((lo.0, hi.0));
        }
        return;
    }
    if count > 16 {
        // A dense self-overlapping outline (handwriting strokes, mesh edges)
        // can put hundreds of crossings on one scanline; insertion sort is
        // quadratic there, while the small fixed-cost path stays for glyphs.
        crossings.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
    } else {
        for index in 1..count {
            let crossing = crossings[index];
            let mut slot = index;
            while slot > 0 && crossings[slot - 1].0.total_cmp(&crossing.0).is_gt() {
                crossings[slot] = crossings[slot - 1];
                slot -= 1;
            }
            crossings[slot] = crossing;
        }
    }
    let mut winding = 0;
    let mut start_x: Option<f64> = None;
    for &(x, direction) in crossings.iter() {
        let was_inside = if even_odd {
            winding & 1 != 0
        } else {
            winding != 0
        };
        if even_odd {
            winding += 1;
        } else {
            winding += direction;
        }
        let is_inside = if even_odd {
            winding & 1 != 0
        } else {
            winding != 0
        };
        match (was_inside, is_inside) {
            (false, true) => start_x = Some(x),
            (true, false) => {
                if let Some(start) = start_x.take()
                    && x > start
                {
                    result.push((start, x));
                }
            }
            _ => {}
        }
    }
    if let Some(start) = start_x {
        result.push((start, start));
    }
}
