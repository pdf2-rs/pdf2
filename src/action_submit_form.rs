//! Submit-form action model including the PDF 2.0 `/CharSet` entry
//! (§12.7.6.2, Tables 239 and 240).
//!
//! The existing [`ActionDetail::SubmitForm`](crate::ActionDetail::SubmitForm)
//! variant keeps its original shape; this parallel type adds the optional
//! `/CharSet` encoding name without changing exhaustive matches.

use alloc::string::String;

use crate::action_detail::{ActionBudget, ActionDetail, MAX_ACTION_ENTRIES};
use crate::document::{Document, ObjectSource};
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object};

/// Most bytes a `/SubmitForm` action's `/CharSet` encoding name may hold.
pub const MAX_SUBMIT_FORM_CHARSET_BYTES: usize = 256;

/// A `/SubmitForm` action (§12.7.6.2, Table 239), including the optional
/// PDF 2.0 `/CharSet` entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubmitFormAction {
    /// `/F`: the URL that receives the submission.
    pub file: String,
    /// `/Fields`: fully-qualified field names to include or exclude.
    pub fields: alloc::vec::Vec<String>,
    /// `/Flags`: the submit-form flag bits (Table 240).
    pub flags: u32,
    /// `/CharSet`: the PDF 2.0 character-encoding name; `None` when absent.
    pub charset: Option<String>,
}

/// Validate a `/SubmitForm` action's `/CharSet` encoding name.
///
/// The specification lists character set names such as `utf-8`; names are
/// bounded non-empty ASCII text.
pub(crate) fn validate_submit_form_charset(charset: &str) -> Result<()> {
    if charset.is_empty() {
        return Err(Error::malformed("a /SubmitForm action's /CharSet is empty"));
    }
    if charset.len() > MAX_SUBMIT_FORM_CHARSET_BYTES {
        return Err(Error::TooMany {
            what: "a /SubmitForm action's /CharSet bytes",
            limit: MAX_SUBMIT_FORM_CHARSET_BYTES,
        });
    }
    if !charset.is_ascii() {
        return Err(Error::malformed(
            "a /SubmitForm action's /CharSet must be ASCII",
        ));
    }
    Ok(())
}

/// Read and validate a `/SubmitForm` action dictionary's `/CharSet` entry.
pub(crate) fn read_submit_form_charset<S: ObjectSource + ?Sized>(
    source: &S,
    dict: &Dictionary,
) -> Result<Option<String>> {
    match source.resolve_shallow(dict.get(b"CharSet"))? {
        None | Some(Object::Null) => Ok(None),
        Some(Object::String(string)) => {
            let charset = crate::caps::text(&string)?;
            validate_submit_form_charset(&charset)?;
            Ok(Some(charset))
        }
        Some(_) => Err(Error::malformed(
            "a /SubmitForm action's /CharSet must be a string",
        )),
    }
}

impl Document {
    /// The `/SubmitForm` actions of the page's link annotations, aligned to
    /// `/Annots` (§12.7.6.2, Table 239).
    ///
    /// Only `/Link` annotations whose `/A` action has `/S /SubmitForm` produce
    /// `Some`; every other annotation and action produces `None`. Malformed
    /// `/F`, `/Fields` or `/Flags` entries and a `/CharSet` that is not a
    /// non-empty bounded ASCII string are refused as malformed or
    /// [`Error::TooMany`]. Retained fields share the
    /// [`ACTION_AGGREGATE_MAX_ENTRIES`](crate::ACTION_AGGREGATE_MAX_ENTRIES)
    /// budget across the page's annotations.
    pub fn page_annotation_submit_form_actions(
        &self,
        index: usize,
    ) -> Result<alloc::vec::Vec<Option<SubmitFormAction>>> {
        let page = self.page(index)?;
        let entries = self.annotation_entries(&page)?;
        let mut budget = ActionBudget::new();
        let mut out = alloc::vec::Vec::with_capacity(entries.len());
        for entry in &entries {
            out.push(self.submit_form_action_of(entry, &mut budget)?);
        }
        Ok(out)
    }

    fn submit_form_action_of(
        &self,
        entry: &Object,
        budget: &mut ActionBudget,
    ) -> Result<Option<SubmitFormAction>> {
        let Some(Object::Dictionary(dict)) = self.resolve_shallow(Some(entry))? else {
            return Ok(None);
        };
        let subtype = self.resolve_shallow(dict.get(b"Subtype"))?;
        if subtype.as_ref().and_then(Object::as_name) != Some(b"Link".as_slice()) {
            return Ok(None);
        }
        let action = self.resolve_shallow(dict.get(b"A"))?;
        let Some(Object::Dictionary(action)) = action else {
            return Ok(None);
        };
        let kind = self.resolve_shallow(action.get(b"S"))?;
        if kind.as_ref().and_then(Object::as_name) != Some(b"SubmitForm".as_slice()) {
            return Ok(None);
        }
        if action.entries().len() > MAX_ACTION_ENTRIES {
            return Err(Error::TooMany {
                what: "a /SubmitForm action dictionary's entries",
                limit: MAX_ACTION_ENTRIES,
            });
        }
        let detail = self.submit_form_action(&action, budget)?;
        let ActionDetail::SubmitForm {
            file,
            fields,
            flags,
        } = detail
        else {
            return Err(Error::malformed(
                "a /SubmitForm action has malformed /F, /Fields or /Flags entries",
            ));
        };
        let charset = read_submit_form_charset(self, &action)?;
        Ok(Some(SubmitFormAction {
            file,
            fields,
            flags,
            charset,
        }))
    }
}
