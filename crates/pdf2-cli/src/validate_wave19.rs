//! Wave-19 PDF/A clause modules: the embedded TrueType `cmap` table rule and
//! optional-content group dictionary names/intents, declared through one root
//! module so `main.rs` stays under the 500-line source gate.

#[path = "validate_ocg_name.rs"]
pub(crate) mod validate_ocg_name;
#[path = "validate_truetype_cmap.rs"]
pub(crate) mod validate_truetype_cmap;
