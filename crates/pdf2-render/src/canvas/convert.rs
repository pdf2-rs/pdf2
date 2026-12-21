//! Normalized component to byte conversion.

/// Convert a clamped `[0, 1]` component to a byte.
///
/// This matches `f64::round()` without the wasm out-of-line libcall: floor plus
/// a half-step compare, bit-identical for every clamped value.
#[inline]
pub(crate) fn component_to_byte(value: f64) -> u8 {
    let scaled = value.clamp(0.0, 1.0) * 255.0;
    let whole = scaled.floor();
    let rounded = whole + if scaled - whole >= 0.5 { 1.0 } else { 0.0 };
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let byte = rounded as u8;
    byte
}
