//! `/AcroForm /DR /Font` alias authoring on the editing overlay (§12.7.2,
//! Table 218).

use alloc::format;
use alloc::string::String;

use super::form_edit::editable_acro_form;
use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::form_default_resources::{font_resource, standard_type1_font, validate_font_alias};
use crate::object::{Dictionary, Object, ObjectId};

/// An existing resource dictionary together with the indirect id that holds
/// it, so edits can keep an indirect `/DR` or `/Font` indirect.
type Entry = (Option<ObjectId>, Dictionary);

fn entry_dictionary(
    edit: &MutableDocument,
    parent: &Dictionary,
    key: &[u8],
    message: &'static str,
) -> Result<Option<Entry>> {
    let Some(value) = parent.get(key) else {
        return Ok(None);
    };
    if matches!(value, Object::Null) {
        return Ok(None);
    }
    let id = value.as_reference();
    let mut current = value.clone();
    for _ in 0..32 {
        match current {
            Object::Reference(next) => current = edit.get_object(next)?,
            Object::Dictionary(dict) => return Ok(Some((id, dict))),
            Object::Null => return Ok(None),
            _ => return Err(Error::malformed(message)),
        }
    }
    Err(Error::malformed("an indirect reference chain is too deep"))
}

fn store_dictionary(
    edit: &mut MutableDocument,
    parent: &mut Dictionary,
    key: &[u8],
    id: Option<ObjectId>,
    dict: Dictionary,
) {
    match id {
        Some(id) => edit.set_object(id, Object::Dictionary(dict)),
        None => {
            parent.insert(key.to_vec(), Object::Dictionary(dict));
        }
    }
}

impl MutableDocument {
    /// Set one `/AcroForm /DR /Font` alias for a standard Type 1 font
    /// (§12.7.2).
    ///
    /// `base_font` must be one of the fourteen standard Type 1 base fonts
    /// (`Helvetica`, `Courier`, `Times-Roman`, …); a `Type1` font dictionary
    /// is written with WinAnsi encoding for the text fonts. The alias must be
    /// a non-empty ASCII PDF name and must not already be present in
    /// `/DR /Font` (remove it first to replace it). Other `/DR` resources,
    /// other font aliases and the other `/AcroForm` keys are preserved; a
    /// refused call leaves the overlay unchanged.
    pub fn set_form_default_font_alias(&mut self, alias: &str, base_font: &str) -> Result<()> {
        validate_font_alias(alias)?;
        let font = standard_type1_font(base_font)?;
        self.atomic(|edit| edit.set_default_font_entry(alias, font))
    }

    /// Set one `/AcroForm /DR /Font` alias with a reference to an existing
    /// font dictionary (§12.7.2).
    ///
    /// The referenced object must exist and carry a font dictionary (with
    /// `/Type /Font` or a `/Subtype` name) and the alias must not already be
    /// present; a duplicate alias, non-font object or malformed `/DR` is
    /// refused before the alias changes. Other `/DR` resources and the other
    /// `/AcroForm` keys are preserved.
    pub fn set_form_default_font_alias_reference(
        &mut self,
        alias: &str,
        font_id: ObjectId,
    ) -> Result<()> {
        validate_font_alias(alias)?;
        self.atomic(|edit| {
            font_resource(edit, String::from(alias), &Object::Reference(font_id))?;
            edit.set_default_font_entry(alias, Object::Reference(font_id))
        })
    }

    /// Remove one `/AcroForm /DR /Font` alias (§12.7.2).
    ///
    /// Other font aliases, `/DR` entries and `/AcroForm` keys are preserved;
    /// removing an absent alias or a document without `/DR /Font` is a no-op.
    pub fn remove_form_default_font_alias(&mut self, alias: &str) -> Result<()> {
        validate_font_alias(alias)?;
        self.atomic(|edit| edit.remove_default_font_entry(alias))
    }

    fn set_default_font_entry(&mut self, alias: &str, font: Object) -> Result<()> {
        let (acro_id, mut acro) = editable_acro_form(self)?;
        let (dr_id, mut dr) =
            entry_dictionary(self, &acro, b"DR", "/AcroForm /DR must be a dictionary")?
                .unwrap_or_else(|| (None, Dictionary::new()));
        let (font_id, mut fonts) = entry_dictionary(
            self,
            &dr,
            b"Font",
            "/AcroForm /DR /Font must be a dictionary",
        )?
        .unwrap_or_else(|| (None, Dictionary::new()));
        if fonts.contains_key(alias.as_bytes()) {
            return Err(Error::form(format!(
                "an /AcroForm /DR /Font alias named `{alias}` already exists"
            )));
        }
        fonts.insert(alias.as_bytes().to_vec(), font);
        store_dictionary(self, &mut dr, b"Font", font_id, fonts);
        store_dictionary(self, &mut acro, b"DR", dr_id, dr);
        self.set_object(acro_id, Object::Dictionary(acro));
        Ok(())
    }

    fn remove_default_font_entry(&mut self, alias: &str) -> Result<()> {
        let root_id = match self.base().trailer().get(b"Root") {
            Some(Object::Reference(id)) => *id,
            _ => return Err(Error::malformed("/Root must be an indirect object")),
        };
        let catalog = self
            .get_object(root_id)?
            .as_dict()
            .cloned()
            .ok_or_else(|| Error::malformed("the catalog is not a dictionary"))?;
        let (acro_id, mut acro, acro_direct) = match catalog.get(b"AcroForm") {
            None | Some(Object::Null) => return Ok(()),
            Some(Object::Reference(id)) => {
                let dict = self
                    .get_object(*id)?
                    .as_dict()
                    .cloned()
                    .ok_or_else(|| Error::malformed("/AcroForm is not a dictionary"))?;
                (*id, dict, false)
            }
            Some(Object::Dictionary(dict)) => (root_id, dict.clone(), true),
            Some(_) => return Err(Error::malformed("/AcroForm is not a dictionary")),
        };
        let Some((dr_id, mut dr)) =
            entry_dictionary(self, &acro, b"DR", "/AcroForm /DR must be a dictionary")?
        else {
            return Ok(());
        };
        let Some((font_id, mut fonts)) = entry_dictionary(
            self,
            &dr,
            b"Font",
            "/AcroForm /DR /Font must be a dictionary",
        )?
        else {
            return Ok(());
        };
        if fonts.remove(alias.as_bytes()).is_none() {
            return Ok(());
        }
        if fonts.is_empty() {
            dr.remove(b"Font");
        } else {
            store_dictionary(self, &mut dr, b"Font", font_id, fonts);
        }
        store_dictionary(self, &mut acro, b"DR", dr_id, dr);
        if acro_direct {
            let mut catalog = self
                .get_object(acro_id)?
                .as_dict()
                .cloned()
                .ok_or_else(|| Error::malformed("the catalog is not a dictionary"))?;
            catalog.insert("AcroForm", Object::Dictionary(acro));
            self.set_object(acro_id, Object::Dictionary(catalog));
        } else {
            self.set_object(acro_id, Object::Dictionary(acro));
        }
        Ok(())
    }
}
