//! Annotation review state (`/State`, `/StateModel`) and highlighting mode
//! (`/H`) reads (§12.5.2 Table 164, §12.5.3 Table 170).

use alloc::string::String;
use alloc::vec::Vec;

use crate::document::Document;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object};

/// The standard annotation state models (§12.5.3 Table 171).
pub const ANNOTATION_STATE_MODELS: [&str; 2] = ["Marked", "Review"];

/// States defined for the `Marked` state model (§12.5.3 Table 170).
pub const MARKED_STATES: [&str; 2] = ["Marked", "Unmarked"];

/// States defined for the `Review` state model (§12.5.3 Table 170).
pub const REVIEW_STATES: [&str; 5] = ["Accepted", "Rejected", "Cancelled", "Completed", "None"];

/// The standard annotation highlighting modes (§12.5.2 Table 164).
pub const HIGHLIGHT_MODES: [&str; 4] = ["N", "I", "O", "P"];

/// The review state of an annotation (`/StateModel` and `/State`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnnotationReviewState {
    /// The `/StateModel`: `Marked` or `Review`.
    pub model: String,
    /// The `/State` name, valid for `model`.
    pub state: String,
}

/// Whether `state` is defined for `model`.
pub(crate) fn valid_state(model: &str, state: &str) -> bool {
    match model {
        "Marked" => MARKED_STATES.contains(&state),
        "Review" => REVIEW_STATES.contains(&state),
        _ => false,
    }
}

pub(crate) fn annotation_name(
    document: &Document,
    dict: &Dictionary,
    key: &[u8],
    what: &'static str,
) -> Result<Option<String>> {
    let Some(value) = dict.get(key) else {
        return Ok(None);
    };
    match document.resolve_shallow(Some(value))? {
        Some(Object::Name(name)) => {
            let name = crate::caps::bytes(&name)?;
            Ok(Some(name))
        }
        Some(Object::Null) | None => Ok(None),
        Some(_) => Err(Error::malformed(what)),
    }
}

impl Document {
    /// The `/StateModel` and `/State` of the page's annotations, in `/Annots`
    /// order.
    ///
    /// Each entry is `None` when the annotation carries neither entry. A
    /// model or state outside the standard tables, a pair that does not match
    /// (`Marked` accepts `Marked`/`Unmarked`; `Review` accepts `Accepted`,
    /// `Rejected`, `Cancelled`, `Completed` or `None`) and only one of the
    /// pair present are refused as malformed.
    pub fn page_annotation_review_states(
        &self,
        index: usize,
    ) -> Result<Vec<Option<AnnotationReviewState>>> {
        let entries = self.annotation_dicts(index)?;
        let mut out = Vec::with_capacity(entries.len());
        for (_, dict) in entries {
            let model = annotation_name(
                self,
                &dict,
                b"StateModel",
                "an annotation /StateModel must be a name",
            )?;
            let state =
                annotation_name(self, &dict, b"State", "an annotation /State must be a name")?;
            match (model, state) {
                (None, None) => out.push(None),
                (Some(model), Some(state)) => {
                    if !ANNOTATION_STATE_MODELS.contains(&model.as_str())
                        || !valid_state(&model, &state)
                    {
                        return Err(Error::malformed(
                            "an annotation /State does not belong to its /StateModel",
                        ));
                    }
                    out.push(Some(AnnotationReviewState { model, state }));
                }
                _ => {
                    return Err(Error::malformed(
                        "an annotation /State and /StateModel must be present together",
                    ));
                }
            }
        }
        Ok(out)
    }

    /// The `/H` highlighting modes of the page's annotations, `None` when
    /// absent.
    ///
    /// The mode must be one of `N` (none), `I` (invert), `O` (outline) or `P`
    /// (push); any other value is refused as malformed.
    pub fn page_annotation_highlight_modes(&self, index: usize) -> Result<Vec<Option<String>>> {
        let entries = self.annotation_dicts(index)?;
        let mut out = Vec::with_capacity(entries.len());
        for (_, dict) in entries {
            let mode = annotation_name(self, &dict, b"H", "an annotation /H must be a name")?;
            if let Some(mode) = &mode
                && !HIGHLIGHT_MODES.contains(&mode.as_str())
            {
                return Err(Error::malformed("an annotation /H must be N, I, O or P"));
            }
            out.push(mode);
        }
        Ok(out)
    }
}
