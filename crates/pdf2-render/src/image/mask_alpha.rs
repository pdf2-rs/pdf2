//! The `/SMask` luminosity at the source sample nearest to `(u, v)`.
//!
//! The soft mask is sampled nearest, not interpolated: the colour is filtered
//! but the coverage is a per-sample property, so a masked or translucent sample
//! keeps its own coverage at every magnification. This is the one lookup both
//! the bilinear and the bicubic paint paths share.

use super::Image;

/// The `/SMask` luminosity (0–1) at the source sample nearest to `(u, v)`.
pub(super) fn mask_alpha(image: &Image, u: f64, v: f64) -> f64 {
    let Some(alpha) = &image.alpha else {
        return 1.0;
    };
    if image.width == 0 || image.height == 0 {
        return 1.0;
    }
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let x = (u.clamp(0.0, 1.0) * f64::from(image.width)) as u32;
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let y = (v.clamp(0.0, 1.0) * f64::from(image.height)) as u32;
    let x = x.min(image.width - 1);
    let y = y.min(image.height - 1);
    super::BYTE_VALUE[usize::from(alpha[(y * image.width + x) as usize])]
}
