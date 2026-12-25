//! Named validation profiles accepted by `check --profile`.

use pdf2::Document;

use crate::args::Failure;
use crate::validate::{self, Finding};

/// Run one named profile, refusing names this build does not know.
pub(crate) fn findings(document: &Document, profile: &str) -> Result<Vec<Finding>, Failure> {
    match profile {
        "pdf2" => Ok(validate::pdf2(document)),
        "pdfa-1b" => Ok(validate::pdfa1b(document)),
        "pdfa-2b" => Ok(validate::pdfa2b(document)),
        "pdfa-3b" => Ok(validate::pdfa3b(document)),
        "pdfa-4" => Ok(validate::pdfa4(document)),
        other => Err(Failure::usage(format!(
            "unknown profile `{other}`; this build knows `pdf2`, `pdfa-1b`, `pdfa-2b`, `pdfa-3b` and `pdfa-4`"
        ))),
    }
}
