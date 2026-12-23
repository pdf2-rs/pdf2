//! Fixed-width ASCII digit parsing for canonical cross-reference rows.
//!
//! A classic table row is ten digits of byte offset, five digits of
//! generation, a separator and an `n`/`f` flag. Reading each digit with a
//! multiply and a bounds check per byte is a measurable share of opening a
//! large catalogue, so these helpers check and convert a word at a time.

/// The decimal value of two ASCII digit bytes.
#[inline]
pub(super) fn two_digits(high: u8, low: u8) -> Option<u64> {
    let high = high.wrapping_sub(b'0');
    let low = low.wrapping_sub(b'0');
    if high > 9 || low > 9 {
        return None;
    }
    Some(u64::from(high) * 10 + u64::from(low))
}

/// The decimal value of four little-endian ASCII digit bytes.
///
/// Every byte must be `'0'..='9'`: the high nibbles are checked as one mask
/// and a low nibble above 9 sets bit 4 after adding 6. Two-digit pairs are
/// formed in one multiply-add, where each lane stays below 100 so no carry
/// crosses a byte boundary.
#[inline]
pub(super) fn four_digits(word: u32) -> Option<u64> {
    const LOW: u32 = 0x0f0f_0f0f;
    if word & (LOW << 4) != 0x3030_3030 {
        return None;
    }
    let digits = word & LOW;
    if digits.wrapping_add(0x0606_0606) & 0x1010_1010 != 0 {
        return None;
    }
    let pairs = digits.wrapping_mul(10).wrapping_add(digits >> 8);
    Some(u64::from(pairs & 0xff) * 100 + u64::from((pairs >> 16) & 0xff))
}

/// The decimal value of eight little-endian ASCII digit bytes.
#[inline]
pub(super) fn eight_digits(word: u64) -> Option<u64> {
    const LOW: u64 = 0x0f0f_0f0f_0f0f_0f0f;
    if word & (LOW << 4) != 0x3030_3030_3030_3030 {
        return None;
    }
    let digits = word & LOW;
    if digits.wrapping_add(0x0606_0606_0606_0606) & 0x1010_1010_1010_1010 != 0 {
        return None;
    }
    let pairs = digits.wrapping_mul(10).wrapping_add(digits >> 8);
    let first = pairs & 0xff;
    let second = (pairs >> 16) & 0xff;
    let third = (pairs >> 32) & 0xff;
    let fourth = (pairs >> 48) & 0xff;
    Some((first * 100 + second) * 10_000 + third * 100 + fourth)
}
