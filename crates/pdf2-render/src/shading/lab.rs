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
    const BRADFORD: [[f64; 3]; 3] = [
        [0.8951, 0.2664, -0.1614],
        [-0.7502, 1.7135, 0.0367],
        [0.0389, -0.0685, 1.0296],
    ];
    const BRADFORD_INV: [[f64; 3]; 3] = [
        [0.986_992_929, -0.147_054_380, 0.159_962_654],
        [0.432_305_464, 0.518_360_269, 0.049_291_267],
        [-0.008_528_713, 0.040_042_755, 0.968_486_068],
    ];
    let apply = |matrix: &[[f64; 3]; 3], v: [f64; 3]| {
        [
            matrix[0][0] * v[0] + matrix[0][1] * v[1] + matrix[0][2] * v[2],
            matrix[1][0] * v[0] + matrix[1][1] * v[1] + matrix[1][2] * v[2],
            matrix[2][0] * v[0] + matrix[2][1] * v[1] + matrix[2][2] * v[2],
        ]
    };
    const D65: [f64; 3] = [0.950_47, 1.0, 1.088_83];
    let src_cone = apply(&BRADFORD, white);
    let dst_cone = apply(&BRADFORD, D65);
    let cone = apply(&BRADFORD, xyz);
    let adapted_cone = [
        cone[0] * dst_cone[0] / src_cone[0],
        cone[1] * dst_cone[1] / src_cone[1],
        cone[2] * dst_cone[2] / src_cone[2],
    ];
    let adapted = apply(&BRADFORD_INV, adapted_cone);
    let red = 3.240_454_2 * adapted[0] - 1.537_138_5 * adapted[1] - 0.498_531_4 * adapted[2];
    let green = -0.969_266 * adapted[0] + 1.876_010_8 * adapted[1] + 0.041_556 * adapted[2];
    let blue = 0.055_643_4 * adapted[0] - 0.204_025_9 * adapted[1] + 1.057_225_2 * adapted[2];
    let encode = |linear: f64| {
        let linear = linear.clamp(0.0, 1.0);
        if linear <= 0.003_130_8 {
            12.92 * linear
        } else {
            1.055 * linear.powf(1.0 / 2.4) - 0.055
        }
    };
    Color::rgb(encode(red), encode(green), encode(blue))
}
