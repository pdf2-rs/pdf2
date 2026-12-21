//! Normalized component to byte conversion and bounded canvas sizing.

/// Largest side of a canvas constructor, matching the render walker's cap
/// (`16384²` of RGBA is ~1 GiB).
pub(crate) const MAX_CANVAS_DIM: u32 = 16384;

/// Largest RGBA buffer a canvas constructor allocates.
pub(crate) const MAX_CANVAS_BYTES: usize = 64 << 20;

/// Clamp requested canvas dimensions to a bounded, safely allocatable size.
///
/// A zero side produces a zero-sized canvas; non-zero sides are clamped to
/// `1..=MAX_CANVAS_DIM` and, if the RGBA buffer would still exceed
/// `MAX_CANVAS_BYTES`, both sides are scaled down proportionally (never below
/// one pixel). The returned byte length always equals `width * height * 4`.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
pub(crate) fn bounded_dims(width: u32, height: u32) -> (u32, u32, usize) {
    if width == 0 || height == 0 {
        return (0, 0, 0);
    }
    let mut width = width.min(MAX_CANVAS_DIM);
    let mut height = height.min(MAX_CANVAS_DIM);
    let mut len = (width as usize) * (height as usize) * 4;
    if len > MAX_CANVAS_BYTES {
        let scale = (MAX_CANVAS_BYTES as f64 / len as f64).sqrt();
        width = ((f64::from(width) * scale).floor() as u32).max(1);
        height = ((f64::from(height) * scale).floor() as u32).max(1);
        len = (width as usize) * (height as usize) * 4;
        if len > MAX_CANVAS_BYTES {
            height = (MAX_CANVAS_BYTES / (width as usize * 4)).max(1) as u32;
            len = (width as usize) * (height as usize) * 4;
        }
    }
    (width, height, len)
}

/// Round a non-negative value to the nearest byte, half away from zero.
///
/// Used for luminosity coverage (0..=255). wasm32 avoids the out-of-line
/// `f64::round` libcall with an exact floor/half-step compare; native keeps
/// the hardware round instruction.
#[inline]
pub(crate) fn round_byte(value: f64) -> u8 {
    #[cfg(target_arch = "wasm32")]
    {
        let whole = value.floor();
        let rounded = whole + if value - whole >= 0.5 { 1.0 } else { 0.0 };
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let byte = rounded as u8;
        byte
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let byte = value.round() as u8;
        byte
    }
}

/// Convert a clamped `[0, 1]` component to a byte.
///
/// On wasm32 `f64::round()` is an out-of-line libcall, so this uses floor plus
/// a half-step compare; off wasm32 the single hardware round instruction is
/// faster. The two are bit-identical for every clamped value.
#[inline]
pub(crate) fn component_to_byte(value: f64) -> u8 {
    #[cfg(target_arch = "wasm32")]
    {
        let scaled = value.clamp(0.0, 1.0) * 255.0;
        let whole = scaled.floor();
        let rounded = whole + if scaled - whole >= 0.5 { 1.0 } else { 0.0 };
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let byte = rounded as u8;
        byte
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let byte = (value.clamp(0.0, 1.0) * 255.0).round() as u8;
        byte
    }
}
