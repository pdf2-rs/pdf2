//! Wave-12 PDF/A clause modules (permissions, signatures, JPEG2000 and
//! overprint mode), declared through one root module so `main.rs` stays under
//! the 500-line source gate.

#[path = "validate_jpeg2000.rs"]
pub(crate) mod validate_jpeg2000;
#[path = "validate_overprint.rs"]
pub(crate) mod validate_overprint;
#[path = "validate_permissions.rs"]
pub(crate) mod validate_permissions;
#[path = "validate_signature.rs"]
pub(crate) mod validate_signature;
