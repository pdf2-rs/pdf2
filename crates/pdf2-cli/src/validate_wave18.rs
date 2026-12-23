//! Wave-18 PDF/A clause modules (Type 3 glyph procedures, embedded font
//! program formats, black-generation ExtGState keys, annotation dictionaries
//! and interactive form fields), declared through one root module so `main.rs`
//! stays under the 500-line source gate.

#[path = "validate_annotation_dict.rs"]
pub(crate) mod validate_annotation_dict;
#[path = "validate_extgstate_keys.rs"]
pub(crate) mod validate_extgstate_keys;
#[path = "validate_font_program.rs"]
pub(crate) mod validate_font_program;
