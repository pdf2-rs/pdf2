//! Wave-20 PDF/A clause modules: output-intent ICC device class, page
//! transparency blending groups, annotation blend modes, and PDF/A-4 `/Info`
//! and output-intent cardinality rules, declared through one root module so
//! `main.rs` stays under the 500-line source gate.

#[path = "validate_annotation_blend.rs"]
pub(crate) mod validate_annotation_blend;
#[path = "validate_output_intent_class.rs"]
pub(crate) mod validate_output_intent_class;
#[path = "validate_output_intent_count.rs"]
pub(crate) mod validate_output_intent_count;
#[path = "validate_page_transparency.rs"]
pub(crate) mod validate_page_transparency;
#[path = "validate_pdfa4_perms.rs"]
pub(crate) mod validate_pdfa4_perms;
