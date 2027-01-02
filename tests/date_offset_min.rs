//! `PdfDate::format` must not overflow on `i16::MIN` offsets.

use pdf2::PdfDate;

#[test]
fn the_minimum_offset_formats_without_overflow() {
    let date = PdfDate {
        year: 2026,
        month: 1,
        day: 2,
        hour: 3,
        minute: 4,
        second: 5,
        offset_minutes: Some(i16::MIN),
    };
    assert_eq!(date.format(), "D:20260102030405-546'08'");
}
