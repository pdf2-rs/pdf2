//! Normalized component to byte conversion.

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
