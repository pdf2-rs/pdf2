use crate::canvas::Color;

/// CIE L*a*b* to sRGB (8.6.5.5), adapted from the Lab white point to D65.
pub(super) fn lab_color(values: &[f64], white: [f64; 3], range: [f64; 4]) -> Color {
    let l = values.first().copied().unwrap_or(0.0).clamp(0.0, 100.0);
    let a = values
        .get(1)
        .copied()
        .unwrap_or(0.0)
        .clamp(range[0].min(range[1]), range[0].max(range[1]));
    let b = values
        .get(2)
        .copied()
        .unwrap_or(0.0)
        .clamp(range[2].min(range[3]), range[2].max(range[3]));
    let fy = (l + 16.0) / 116.0;
    let fx = fy + a / 500.0;
    let fz = fy - b / 200.0;
    let inv = |t: f64| {
        let cube = t * t * t;
        if cube > 0.008_856 {
            cube
        } else {
            (t - 16.0 / 116.0) / 7.787
        }
    };
    let xyz = [inv(fx) * white[0], inv(fy) * white[1], inv(fz) * white[2]];
    crate::cie::xyz_to_srgb(xyz, white)
}
