//! Complete structured action model beyond [`Action`]: form actions (§12.7.5)
//! and `/SetOCGState` (§12.6.4.12), plus detailed link-action reads.

use alloc::string::String;
use alloc::vec::Vec;

use crate::action::{Action, GoToETarget, RemoteDestination};
use crate::document::Document;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId};
use crate::page::{Page, Rect};

/// Most field names one form action may carry.
pub(crate) const MAX_ACTION_ENTRIES: usize = 4096;

/// Submit-form flag bit 1: include/exclude the listed fields (§12.7.5.2).
pub const SUBMIT_FORM_INCLUDE_EXCLUDE: u32 = 1 << 0;
/// Submit-form flag bit 2: include fields with no value.
pub const SUBMIT_FORM_INCLUDE_NO_VALUE_FIELDS: u32 = 1 << 1;
/// Submit-form flag bit 3: submit in HTML form format.
pub const SUBMIT_FORM_EXPORT_FORMAT: u32 = 1 << 2;
/// Submit-form flag bit 4: use an HTTP GET request.
pub const SUBMIT_FORM_GET_METHOD: u32 = 1 << 3;
/// Submit-form flag bit 5: submit the click coordinates.
pub const SUBMIT_FORM_SUBMIT_COORDINATES: u32 = 1 << 4;
/// Submit-form flag bit 6: submit as XFDF.
pub const SUBMIT_FORM_XFDF: u32 = 1 << 5;
/// Submit-form flag bit 7: include incremental updates in the FDF data.
pub const SUBMIT_FORM_INCLUDE_APPEND_SAVES: u32 = 1 << 6;
/// Submit-form flag bit 8: include markup annotations in the FDF data.
pub const SUBMIT_FORM_INCLUDE_ANNOTATIONS: u32 = 1 << 7;
/// Submit-form flag bit 9: submit the document as PDF.
pub const SUBMIT_FORM_SUBMIT_PDF: u32 = 1 << 8;
/// Submit-form flag bit 10: convert date values to canonical format.
pub const SUBMIT_FORM_CANONICAL_FORMAT: u32 = 1 << 9;
/// Submit-form flag bit 11: include only the current user's annotations.
pub const SUBMIT_FORM_EXCLUDE_NON_USER_ANNOTATIONS: u32 = 1 << 10;
/// Submit-form flag bit 12: omit the F entry from the submitted FDF.
pub const SUBMIT_FORM_EXCLUDE_F_KEY: u32 = 1 << 11;
/// Submit-form flag bit 14: embed the source PDF in the FDF file.
pub const SUBMIT_FORM_EMBED_FORM: u32 = 1 << 13;
/// Every defined submit-form flag bit; bits outside this mask are reserved.
pub const SUBMIT_FORM_FLAG_MASK: u32 = SUBMIT_FORM_INCLUDE_EXCLUDE
    | SUBMIT_FORM_INCLUDE_NO_VALUE_FIELDS
    | SUBMIT_FORM_EXPORT_FORMAT
    | SUBMIT_FORM_GET_METHOD
    | SUBMIT_FORM_SUBMIT_COORDINATES
    | SUBMIT_FORM_XFDF
    | SUBMIT_FORM_INCLUDE_APPEND_SAVES
    | SUBMIT_FORM_INCLUDE_ANNOTATIONS
    | SUBMIT_FORM_SUBMIT_PDF
    | SUBMIT_FORM_CANONICAL_FORMAT
    | SUBMIT_FORM_EXCLUDE_NON_USER_ANNOTATIONS
    | SUBMIT_FORM_EXCLUDE_F_KEY
    | SUBMIT_FORM_EMBED_FORM;
/// Reset-form flag bit 1: exclude the listed fields (§12.7.5.3).
pub const RESET_FORM_INCLUDE_EXCLUDE: u32 = 1 << 0;
/// Every defined reset-form flag bit; bits outside this mask are reserved.
pub const RESET_FORM_FLAG_MASK: u32 = RESET_FORM_INCLUDE_EXCLUDE;

/// One state sequence in a `/SetOCGState` action (§12.6.4.12).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OcgStateChange {
    /// `/ON`: turn the optional content group on.
    On(ObjectId),
    /// `/OFF`: turn the optional content group off.
    Off(ObjectId),
    /// `/Toggle`: reverse the optional content group's state.
    Toggle(ObjectId),
}

/// A structured action dictionary, including form and optional-content kinds.
///
/// The exhaustive [`Action`] enum keeps its original variants for
/// compatibility; the form actions (§12.7.5) and `/SetOCGState` (§12.6.4.12)
/// live here so adding them did not break `Action` matches.
#[derive(Debug, Clone, PartialEq)]
pub enum ActionDetail {
    /// One of the base interactive actions read into [`Action`].
    Action(Action),
    /// A `/SubmitForm` action: submit form fields to a URL (§12.7.5.2).
    SubmitForm {
        /// `/F`: the URL that receives the submission.
        file: String,
        /// `/Fields`: fully-qualified field names to include or exclude.
        fields: Vec<String>,
        /// `/Flags`: the submit-form flag bits (bits 1–12 and 14).
        flags: u32,
    },
    /// A `/ResetForm` action: reset form fields to their `/DV` defaults
    /// (§12.7.5.3).
    ResetForm {
        /// `/Fields`: fully-qualified field names to include or exclude.
        fields: Vec<String>,
        /// `/Flags`: the reset-form flag bits (bit 1 only).
        flags: u32,
    },
    /// An `/ImportData` action: import FDF or XFDF data (§12.7.5.4).
    ImportData {
        /// `/F`: the file specification name to import.
        file: String,
    },
    /// A `/SetOCGState` action: set optional content group states.
    SetOcgState {
        /// `/State`: the ordered state changes applied left to right.
        changes: Vec<OcgStateChange>,
        /// `/PreserveRB`: preserve radio-button relationships (default `true`).
        preserve_radio_buttons: bool,
    },
    /// A `/GoToE` action: a destination in an embedded file (§12.6.4.4).
    GoToE {
        /// `/F`: the root document file specification name.
        file: String,
        /// `/D`: the destination in the target document.
        destination: RemoteDestination,
        /// `/NewWindow`: open the target in a new window.
        new_window: bool,
        /// `/T`: the optional bounded target dictionary chain.
        target: Option<GoToETarget>,
    },
    /// A `/GoToDp` action: jump to a document part (§12.6.4.5).
    GoToDp {
        /// `/Dp`: the declared, `/Type /DPart` object id.
        part: ObjectId,
    },
}

impl From<Action> for ActionDetail {
    fn from(action: Action) -> Self {
        Self::Action(action)
    }
}

/// A link annotation with its complete structured action (§12.4, §12.6).
#[derive(Debug, Clone, PartialEq)]
pub struct LinkActionDetail {
    /// The annotation's object id, `None` when it sits inline in `/Annots`.
    pub id: Option<ObjectId>,
    /// The link rectangle in page user space.
    pub rect: Rect,
    /// Where the link goes, using the complete action model.
    pub action: ActionDetail,
    /// The `/Contents` string, when the annotation carries one.
    pub contents: Option<String>,
}

fn field_write_id(field: &crate::forms::Field) -> Option<ObjectId> {
    field
        .write_id()
        .or_else(|| field.widgets.iter().find_map(|widget| widget.id))
}

impl Document {
    /// Read the field `name`'s `/A` action (§12.5.2, §12.6).
    ///
    /// Returns `None` when the field carries no `/A`; a missing field is
    /// [`Error::Form`].
    pub fn form_field_action(&self, name: &str) -> Result<Option<ActionDetail>> {
        let field = crate::forms::field(self, name)?
            .ok_or_else(|| Error::form(alloc::format!("no field named `{name}`")))?;
        let Some(id) = field_write_id(&field) else {
            return Ok(None);
        };
        let object = self.get_object(id)?;
        let dict = object
            .as_dict()
            .ok_or_else(|| Error::malformed("the field's object is not a dictionary"))?;
        self.action_detail_entry(dict.get(b"A"))
    }

    /// Every link annotation's action using the complete action model (§12.6).
    pub fn link_actions_detail(&self) -> Result<Vec<(usize, LinkActionDetail)>> {
        self.with_pages(|pages| {
            let mut links = Vec::with_capacity(pages.len());
            for (index, page) in pages.iter().enumerate() {
                crate::annotation_cap::extend_indexed(
                    &mut links,
                    index,
                    self.link_actions_detail_on(page)?,
                )?;
            }
            Ok(links)
        })?
    }

    /// One page's link annotations with the complete action model (§12.6).
    pub fn link_actions_detail_on(&self, page: &Page) -> Result<Vec<LinkActionDetail>> {
        let entries = self.annotation_entries(page)?;
        let mut links = Vec::with_capacity(entries.len());
        for entry in &entries {
            let id = match entry {
                Object::Reference(id) => Some(*id),
                _ => None,
            };
            if let Some(link) = self.link_detail_full_of(entry, id)? {
                links.push(link);
            }
        }
        Ok(links)
    }

    /// Read a `/A` action entry, returning `None` for a missing or null
    /// action and the complete action model otherwise.
    pub(crate) fn action_detail_entry(
        &self,
        value: Option<&Object>,
    ) -> Result<Option<ActionDetail>> {
        let Some(value) = value else {
            return Ok(None);
        };
        let resolved;
        let value = match value {
            Object::Reference(_) => {
                resolved = self.resolve(Some(value))?.unwrap_or(Object::Null);
                &resolved
            }
            other => other,
        };
        if matches!(value, Object::Null) {
            return Ok(None);
        }
        self.action_full_detail(Some(value)).map(Some)
    }

    pub(crate) fn action_full_detail(&self, action: Option<&Object>) -> Result<ActionDetail> {
        let Some(Object::Dictionary(dict)) = action else {
            return Ok(ActionDetail::Action(Action::Other("none")));
        };
        let kind = match dict.get(b"S") {
            Some(value) => self
                .resolve_shallow(Some(value))?
                .and_then(|value| value.as_name().map(<[u8]>::to_vec)),
            None => None,
        };
        match kind.as_deref() {
            Some(name) if name == b"SubmitForm" => self.submit_form_action(dict),
            Some(name) if name == b"ResetForm" => self.reset_form_action(dict),
            Some(name) if name == b"ImportData" => self.import_data_action(dict),
            Some(name) if name == b"SetOCGState" => self.set_ocg_state_action(dict),
            Some(name) if name == b"GoToE" => self.goto_e_action(dict),
            Some(name) if name == b"GoToDp" => self.goto_dp_action(dict),
            _ => self.action_detail(action).map(ActionDetail::Action),
        }
    }

    fn link_detail_full_of(
        &self,
        value: &Object,
        id: Option<ObjectId>,
    ) -> Result<Option<LinkActionDetail>> {
        let resolved = self.resolve_shallow(Some(value))?;
        let Some(Object::Dictionary(dict)) = resolved else {
            return Ok(None);
        };
        let subtype = match dict.get(b"Subtype") {
            Some(value) => self.resolve_shallow(Some(value))?.unwrap_or(Object::Null),
            None => return Ok(None),
        };
        if subtype.as_name() != Some(b"Link".as_slice()) {
            return Ok(None);
        }
        let rect = match dict.get(b"Rect") {
            Some(rect) => crate::navigate::rect_from_array(self, rect)?,
            None => return Ok(None),
        };
        let action = if let Some(object) = dict.get(b"A") {
            let resolved = if matches!(object, Object::Reference(_)) {
                Some(self.resolve_shallow(Some(object))?.unwrap_or(Object::Null))
            } else {
                None
            };
            self.action_full_detail(Some(resolved.as_ref().unwrap_or(object)))?
        } else if let Some(dest) = dict.get(b"Dest") {
            let resolved = if matches!(dest, Object::Reference(_)) {
                Some(self.resolve_shallow(Some(dest))?.unwrap_or(Object::Null))
            } else {
                None
            };
            ActionDetail::Action(Action::GoTo(
                self.resolve_destination(resolved.as_ref().unwrap_or(dest))?,
            ))
        } else {
            ActionDetail::Action(Action::Other("none"))
        };
        let contents = match dict.get(b"Contents") {
            Some(value) => match self.resolve_shallow(Some(value))? {
                Some(Object::String(string)) => Some(crate::caps::text(&string)?),
                _ => None,
            },
            None => None,
        };
        Ok(Some(LinkActionDetail {
            id,
            rect,
            action,
            contents,
        }))
    }

    fn action_file_name(&self, value: Option<&Object>) -> Result<Option<String>> {
        let Some(value) = value else {
            return Ok(None);
        };
        let Some(resolved) = self.resolve_shallow(Some(value))? else {
            return Ok(None);
        };
        match resolved {
            Object::String(string) => Ok(Some(crate::caps::text(&string)?)),
            Object::Dictionary(dict) => {
                let Some(entry) = dict.get(b"UF").or_else(|| dict.get(b"F")) else {
                    return Ok(None);
                };
                match self.resolve_shallow(Some(entry))? {
                    Some(Object::String(string)) => Ok(Some(crate::caps::text(&string)?)),
                    _ => Ok(None),
                }
            }
            _ => Ok(None),
        }
    }

    fn action_flags(&self, dict: &Dictionary) -> Result<Option<u32>> {
        match dict.get(b"Flags") {
            None | Some(Object::Null) => Ok(Some(0)),
            Some(value) => match self.resolve_shallow(Some(value))? {
                Some(Object::Integer(value)) => Ok(u32::try_from(value).ok()),
                Some(Object::Null) | None => Ok(Some(0)),
                Some(_) => Ok(None),
            },
        }
    }

    fn form_fields(&self, value: Option<&Object>) -> Result<Option<Vec<String>>> {
        let Some(value) = value else {
            return Ok(Some(Vec::new()));
        };
        let owned;
        let value = match value {
            Object::Reference(_) => {
                owned = self.resolve(Some(value))?.unwrap_or(Object::Null);
                &owned
            }
            other => other,
        };
        let Object::Array(items) = value else {
            if matches!(value, Object::Null) {
                return Ok(Some(Vec::new()));
            }
            return Ok(None);
        };
        if items.len() > MAX_ACTION_ENTRIES {
            return Err(Error::TooMany {
                what: "a form action's /Fields entries",
                limit: MAX_ACTION_ENTRIES,
            });
        }
        let mut fields = Vec::with_capacity(items.len());
        let mut known: Option<Vec<crate::forms::Field>> = None;
        for item in items {
            match item {
                Object::String(string) => fields.push(crate::caps::text(string)?),
                Object::Reference(id) => match self.resolve_shallow(Some(item))? {
                    Some(Object::String(string)) => fields.push(crate::caps::text(&string)?),
                    Some(Object::Dictionary(_)) => {
                        if known.is_none() {
                            known = Some(crate::forms::fields(self)?);
                        }
                        let name = known.as_ref().and_then(|entries| {
                            entries
                                .iter()
                                .find(|field| {
                                    field_write_id(field) == Some(*id)
                                        || field.widgets.iter().any(|widget| widget.id == Some(*id))
                                })
                                .map(|field| field.name.clone())
                        });
                        match name {
                            Some(name) => fields.push(name),
                            None => return Ok(None),
                        }
                    }
                    _ => return Ok(None),
                },
                _ => return Ok(None),
            }
        }
        Ok(Some(fields))
    }

    fn submit_form_action(&self, dict: &Dictionary) -> Result<ActionDetail> {
        let Some(file) = self.action_file_name(dict.get(b"F"))? else {
            return Ok(ActionDetail::Action(Action::Other("other")));
        };
        let Some(fields) = self.form_fields(dict.get(b"Fields"))? else {
            return Ok(ActionDetail::Action(Action::Other("other")));
        };
        let Some(flags) = self.action_flags(dict)? else {
            return Ok(ActionDetail::Action(Action::Other("other")));
        };
        Ok(ActionDetail::SubmitForm {
            file,
            fields,
            flags,
        })
    }

    fn reset_form_action(&self, dict: &Dictionary) -> Result<ActionDetail> {
        let Some(fields) = self.form_fields(dict.get(b"Fields"))? else {
            return Ok(ActionDetail::Action(Action::Other("other")));
        };
        let Some(flags) = self.action_flags(dict)? else {
            return Ok(ActionDetail::Action(Action::Other("other")));
        };
        Ok(ActionDetail::ResetForm { fields, flags })
    }

    fn import_data_action(&self, dict: &Dictionary) -> Result<ActionDetail> {
        match self.action_file_name(dict.get(b"F"))? {
            Some(file) => Ok(ActionDetail::ImportData { file }),
            None => Ok(ActionDetail::Action(Action::Other("other"))),
        }
    }

    fn set_ocg_state_action(&self, dict: &Dictionary) -> Result<ActionDetail> {
        let Some(state) = dict.get(b"State") else {
            return Ok(ActionDetail::Action(Action::Other("other")));
        };
        let owned;
        let state = match state {
            Object::Reference(_) => {
                owned = self.resolve(Some(state))?.unwrap_or(Object::Null);
                &owned
            }
            other => other,
        };
        let Object::Array(items) = state else {
            return Ok(ActionDetail::Action(Action::Other("other")));
        };
        if items.len() > MAX_ACTION_ENTRIES {
            return Err(Error::TooMany {
                what: "a /SetOCGState action's /State entries",
                limit: MAX_ACTION_ENTRIES,
            });
        }
        let mut changes = Vec::new();
        let mut current: Option<u8> = None;
        for item in items {
            match item {
                Object::Name(name) => match name.as_slice() {
                    b"ON" => current = Some(0),
                    b"OFF" => current = Some(1),
                    b"Toggle" => current = Some(2),
                    _ => return Ok(ActionDetail::Action(Action::Other("other"))),
                },
                Object::Reference(id) => {
                    let Some(state) = current else {
                        return Ok(ActionDetail::Action(Action::Other("other")));
                    };
                    let id = *id;
                    changes.push(match state {
                        0 => OcgStateChange::On(id),
                        1 => OcgStateChange::Off(id),
                        _ => OcgStateChange::Toggle(id),
                    });
                }
                _ => return Ok(ActionDetail::Action(Action::Other("other"))),
            }
        }
        if changes.is_empty() {
            return Ok(ActionDetail::Action(Action::Other("other")));
        }
        let preserve_radio_buttons = match dict.get(b"PreserveRB") {
            None | Some(Object::Null) => true,
            Some(value) => match self.resolve_shallow(Some(value))? {
                Some(Object::Boolean(value)) => value,
                Some(Object::Null) | None => true,
                Some(_) => return Ok(ActionDetail::Action(Action::Other("other"))),
            },
        };
        Ok(ActionDetail::SetOcgState {
            changes,
            preserve_radio_buttons,
        })
    }
}
