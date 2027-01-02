//! A `/Differences` code at the top of the integer range is refused rather
//! than wrapping the code counter: on 32-bit targets `usize::MAX` fits an
//! `Object::Integer`, and incrementing it wrapped to 0, so the glyph name
//! after it silently aliased code 0.

use pdf2::{Encoding, Error, Object};

/// The largest code an `Object::Integer` can carry: `usize::MAX` on 32-bit
/// targets, `i64::MAX` on 64-bit ones.
fn largest_code() -> i64 {
    i64::try_from(usize::MAX).unwrap_or(i64::MAX)
}

#[test]
fn a_code_at_the_top_of_the_range_does_not_wrap() {
    let items = [Object::Integer(largest_code()), Object::name("bullet")];
    let mut encoding = Encoding::win_ansi();
    let result = encoding.apply_differences(&items);
    if usize::BITS == 32 {
        // The increment past `usize::MAX` is refused instead of wrapping to 0.
        let error = result.expect_err("a code at usize::MAX must be refused");
        assert!(
            matches!(
                error,
                Error::Malformed {
                    what: "/Differences code overflow",
                    ..
                }
            ),
            "{error:?}"
        );
    } else {
        // `i64::MAX` is below `usize::MAX`, so the increment is representable:
        // the out-of-range code is skipped and code 0 is left alone.
        result.expect("a representable code does not overflow");
        assert_eq!(
            encoding.character(0),
            Encoding::win_ansi().character(0),
            "the huge code must not alias code 0"
        );
    }
}
