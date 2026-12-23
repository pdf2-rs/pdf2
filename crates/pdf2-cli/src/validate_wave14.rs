//! Wave-14 PDF/A clause modules (file syntax, inline image properties and
//! image device colour spaces), declared through one root module so `main.rs`
//! stays under the 500-line source gate.

#[path = "validate_file_syntax.rs"]
pub(crate) mod validate_file_syntax;
#[path = "validate_image_colour.rs"]
pub(crate) mod validate_image_colour;
#[path = "validate_inline_props.rs"]
pub(crate) mod validate_inline_props;
