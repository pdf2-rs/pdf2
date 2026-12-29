//! Field `/AA` additional actions and `/AcroForm` `/CO` calculation-order
//! authoring (§12.6.3, §12.7.2).

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::vec::Vec;

use super::additional_actions_edit::{
    action_detail_object_for_edit, detail_entries_dictionary, entries_dictionary,
};
use crate::action_detail::ActionDetail;
use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::form_authoring::{
    FieldAdditionalActions, FieldAdditionalActionsDetail, MAX_FORM_AUTHORING_ENTRIES,
};
use crate::object::{Dictionary, Object, ObjectId};

fn field_write_id(edit: &MutableDocument, name: &str) -> Result<ObjectId> {
    let field = crate::forms::field(edit.base(), name)?
        .ok_or_else(|| Error::form(format!("no field named `{name}`")))?;
    field
        .write_id()
        .or_else(|| field.widgets.iter().find_map(|widget| widget.id))
        .ok_or_else(|| Error::form(format!("field `{name}` has no object to write")))
}

fn apply_calculation_order(acro: &mut Dictionary, ids: &[ObjectId]) {
    if ids.is_empty() {
        acro.remove(b"CO");
    } else {
        acro.insert(
            "CO",
            Object::Array(ids.iter().map(|id| Object::Reference(*id)).collect()),
        );
    }
}

impl MutableDocument {
    /// Replace one field's `/AA` additional-actions dictionary (§12.7.3).
    ///
    /// `/K`, `/F`, `/V` and `/C` are written from the modeled triggers; a
    /// trigger that is `None` is omitted and an all-`None` struct removes
    /// `/AA`. Modeled actions are serialized and validated before the field
    /// changes; `Action::Other` and an invalid destination are refused.
    pub fn set_field_additional_actions(
        &mut self,
        name: &str,
        actions: &FieldAdditionalActions,
    ) -> Result<()> {
        let entries = [
            ("K", actions.keystroke.as_ref()),
            ("F", actions.format.as_ref()),
            ("V", actions.validate.as_ref()),
            ("C", actions.calculate.as_ref()),
        ];
        let aa = entries_dictionary(self, &entries)?;
        self.replace_field_aa(name, aa)
    }

    /// Replace one field's `/AA` dictionary using the complete action model.
    pub fn set_field_additional_actions_detail(
        &mut self,
        name: &str,
        actions: &FieldAdditionalActionsDetail,
    ) -> Result<()> {
        let entries = [
            ("K", actions.keystroke.as_ref()),
            ("F", actions.format.as_ref()),
            ("V", actions.validate.as_ref()),
            ("C", actions.calculate.as_ref()),
        ];
        let aa = detail_entries_dictionary(self, &entries)?;
        self.replace_field_aa(name, aa)
    }

    fn replace_field_aa(&mut self, name: &str, aa: Option<Dictionary>) -> Result<()> {
        let id = field_write_id(self, name)?;
        let mut dict =
            self.get_object(id)?.as_dict().cloned().ok_or_else(|| {
                Error::form(format!("field `{name}`'s object is not a dictionary"))
            })?;
        match aa {
            Some(aa) => {
                dict.insert("AA", Object::Dictionary(aa));
            }
            None => {
                dict.remove(b"AA");
            }
        }
        self.set_object(id, Object::Dictionary(dict));
        Ok(())
    }

    /// Remove one field's `/AA` additional-actions dictionary.
    pub fn clear_field_additional_actions(&mut self, name: &str) -> Result<()> {
        self.set_field_additional_actions(name, &FieldAdditionalActions::default())
    }

    /// Remove one field's `/AA` additional-actions dictionary.
    pub fn clear_field_additional_actions_detail(&mut self, name: &str) -> Result<()> {
        self.set_field_additional_actions_detail(name, &FieldAdditionalActionsDetail::default())
    }

    /// Replace the `/AcroForm /CO` calculation order (§12.7.2).
    ///
    /// Each name must be a fully-qualified field name, listed at most once.
    /// An empty slice removes `/CO`. Validation and serialization happen
    /// before the `/AcroForm` dictionary changes; duplicate names, unknown
    /// fields and more than 4096 entries are refused.
    pub fn set_form_calculation_order(&mut self, names: &[&str]) -> Result<()> {
        if names.len() > MAX_FORM_AUTHORING_ENTRIES {
            return Err(Error::TooMany {
                what: "the /AcroForm /CO array",
                limit: MAX_FORM_AUTHORING_ENTRIES,
            });
        }
        let fields = crate::forms::fields(self.base())?;
        let mut seen: BTreeMap<&str, ()> = BTreeMap::new();
        let mut ids = Vec::with_capacity(names.len());
        for name in names {
            if seen.insert(*name, ()).is_some() {
                return Err(Error::form(format!(
                    "field `{name}` is listed twice in the calculation order"
                )));
            }
            let field = fields
                .iter()
                .find(|field| field.name == *name)
                .ok_or_else(|| Error::form(format!("no field named `{name}`")))?;
            let id = field
                .write_id()
                .ok_or_else(|| Error::form(format!("field `{name}` has no object to write")))?;
            ids.push(id);
        }
        let root_id = match self.base().trailer().get(b"Root") {
            Some(Object::Reference(id)) => *id,
            _ => return Err(Error::malformed("/Root must be an indirect object")),
        };
        let mut catalog = self
            .get_object(root_id)?
            .as_dict()
            .cloned()
            .ok_or_else(|| Error::malformed("the catalog is not a dictionary"))?;
        match catalog.get(b"AcroForm").cloned() {
            None => {
                if ids.is_empty() {
                    return Ok(());
                }
                Err(Error::form("the document has no /AcroForm"))
            }
            Some(Object::Reference(acro_id)) => {
                let mut acro = self
                    .get_object(acro_id)?
                    .as_dict()
                    .cloned()
                    .ok_or_else(|| Error::malformed("/AcroForm is not a dictionary"))?;
                apply_calculation_order(&mut acro, &ids);
                self.set_object(acro_id, Object::Dictionary(acro));
                Ok(())
            }
            Some(Object::Dictionary(mut acro)) => {
                apply_calculation_order(&mut acro, &ids);
                catalog.insert("AcroForm", Object::Dictionary(acro));
                self.set_object(root_id, Object::Dictionary(catalog));
                Ok(())
            }
            Some(_) => Err(Error::malformed("/AcroForm must be a dictionary")),
        }
    }

    /// Remove the `/AcroForm /CO` calculation order.
    pub fn clear_form_calculation_order(&mut self) -> Result<()> {
        self.set_form_calculation_order(&[])
    }

    /// Set the field `name`'s `/A` action dictionary (§12.6).
    ///
    /// The action is serialized and validated before the field changes:
    /// `Action::Other`, an out-of-range destination page, a reserved form
    /// flag bit and an undeclared optional content group are refused
    /// atomically. A missing field is [`Error::Form`].
    /// Form actions and `/SetOCGState` use [`crate::ActionDetail`].
    pub fn set_field_action(&mut self, name: &str, action: &ActionDetail) -> Result<()> {
        let value = action_detail_object_for_edit(self, action)?;
        let id = field_write_id(self, name)?;
        let mut dict =
            self.get_object(id)?.as_dict().cloned().ok_or_else(|| {
                Error::form(format!("field `{name}`'s object is not a dictionary"))
            })?;
        dict.insert("A", value);
        self.set_object(id, Object::Dictionary(dict));
        Ok(())
    }

    /// Remove the field `name`'s `/A` action dictionary.
    pub fn clear_field_action(&mut self, name: &str) -> Result<()> {
        let id = field_write_id(self, name)?;
        let mut dict =
            self.get_object(id)?.as_dict().cloned().ok_or_else(|| {
                Error::form(format!("field `{name}`'s object is not a dictionary"))
            })?;
        if dict.remove(b"A").is_some() {
            self.set_object(id, Object::Dictionary(dict));
        }
        Ok(())
    }
}
