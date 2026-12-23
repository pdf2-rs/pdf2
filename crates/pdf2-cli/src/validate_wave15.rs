//! Wave-15 PDF/A clause modules (simple-font metrics, `.notdef` references,
//! trailing data after the last `%%EOF`, and PDF/A-4 ToUnicode values),
//! declared through one root module so `main.rs` stays under the 500-line
//! source gate.

#[path = "validate_font_widths.rs"]
pub(crate) mod validate_font_widths;
#[path = "validate_notdef.rs"]
pub(crate) mod validate_notdef;
#[path = "validate_tounicode.rs"]
pub(crate) mod validate_tounicode;
#[path = "validate_trailing_data.rs"]
pub(crate) mod validate_trailing_data;
