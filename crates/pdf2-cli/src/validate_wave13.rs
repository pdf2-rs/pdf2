//! Wave-13 PDF/A clause modules (identification schema, hexadecimal strings,
//! font-subset naming, CIDSystemInfo supplements and Indexed colour bases),
//! declared through one root module so `main.rs` stays under the 500-line
//! source gate.

#[path = "validate_cid_system_info.rs"]
pub(crate) mod validate_cid_system_info;
#[path = "validate_font_subset.rs"]
pub(crate) mod validate_font_subset;
#[path = "validate_hex_strings.rs"]
pub(crate) mod validate_hex_strings;
#[path = "validate_identification_schema.rs"]
pub(crate) mod validate_identification_schema;
#[path = "validate_indexed_base.rs"]
pub(crate) mod validate_indexed_base;
