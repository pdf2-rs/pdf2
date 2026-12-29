//! `/AcroForm /DR /Font` alias authoring on [`DocumentBuilder`] (§12.7.2,
//! Table 218).

use alloc::format;

use crate::error::{Error, Result};
use crate::form_default_resources::{standard_type1_font, validate_font_alias};
use crate::object::{Dictionary, Object, ObjectId};

use super::DocumentBuilder;

fn entry(
    builder: &DocumentBuilder,
    parent: &Dictionary,
    key: &[u8],
    message: &'static str,
) -> Result<Option<(Option<u32>, Dictionary)>> {
    let Some(value) = parent.get(key) else {
        return Ok(None);
    };
    match value {
        Object::Null => Ok(None),
        Object::Dictionary(dict) => Ok(Some((None, dict.clone()))),
        Object::Reference(id) => match builder.objects.get(&id.number) {
            Some(Object::Dictionary(dict)) => Ok(Some((Some(id.number), dict.clone()))),
            Some(Object::Null) => Ok(None),
            _ => Err(Error::malformed(message)),
        },
        _ => Err(Error::malformed(message)),
    }
}

fn validate_font_object(object: &Object) -> Result<()> {
    let Object::Dictionary(dict) = object else {
        return Err(Error::malformed(
            "an /AcroForm /DR /Font reference must point to a font dictionary",
        ));
    };
    let mut typed = false;
    match dict.get(b"Type") {
        Some(Object::Name(name)) if name == b"Font" => typed = true,
        Some(Object::Null) | None => {}
        Some(_) => {
            return Err(Error::malformed(
                "an /AcroForm /DR /Font entry must have /Type /Font",
            ));
        }
    }
    let subtype = match dict.get(b"Subtype") {
        Some(Object::Name(_)) => true,
        Some(Object::Null) | None => false,
        Some(_) => {
            return Err(Error::malformed(
                "an /AcroForm /DR /Font /Subtype must be a name",
            ));
        }
    };
    if !typed && !subtype {
        return Err(Error::malformed(
            "an /AcroForm /DR /Font entry must be a font dictionary",
        ));
    }
    match dict.get(b"BaseFont") {
        Some(Object::Name(_) | Object::Null) | None => {}
        Some(_) => {
            return Err(Error::malformed(
                "an /AcroForm /DR /Font /BaseFont must be a name",
            ));
        }
    }
    match dict.get(b"Encoding") {
        Some(Object::Name(_) | Object::Dictionary(_) | Object::Stream(_) | Object::Null) | None => {
        }
        Some(_) => {
            return Err(Error::malformed(
                "an /AcroForm /DR /Font /Encoding must be a name or dictionary",
            ));
        }
    }
    Ok(())
}

impl DocumentBuilder {
    fn acro_form(&self) -> Result<Option<(Option<u32>, Dictionary)>> {
        let Some(Object::Dictionary(catalog)) = self.objects.get(&self.catalog) else {
            return Err(Error::malformed("the catalog object is not a dictionary"));
        };
        match catalog.get(b"AcroForm") {
            None | Some(Object::Null) => Ok(None),
            Some(Object::Dictionary(dict)) => Ok(Some((None, dict.clone()))),
            Some(Object::Reference(id)) => match self.objects.get(&id.number) {
                Some(Object::Dictionary(dict)) => Ok(Some((Some(id.number), dict.clone()))),
                Some(Object::Null) => Ok(None),
                _ => Err(Error::malformed("/AcroForm is not a dictionary")),
            },
            Some(_) => Err(Error::malformed("/AcroForm is not a dictionary")),
        }
    }

    fn store_acro_form(&mut self, slot: Option<u32>, acro: Dictionary) -> Result<()> {
        match slot {
            Some(number) => {
                self.objects.insert(number, Object::Dictionary(acro));
            }
            None => {
                let number = self.add_object(Object::Dictionary(acro));
                let catalog = self.catalog_dictionary_mut()?;
                catalog.insert("AcroForm", Object::reference(ObjectId::new(number, 0)));
            }
        }
        Ok(())
    }

    fn store_entry(
        &mut self,
        parent: &mut Dictionary,
        key: &[u8],
        slot: Option<u32>,
        dict: Dictionary,
    ) {
        match slot {
            Some(number) => {
                self.objects.insert(number, Object::Dictionary(dict));
            }
            None => {
                parent.insert(key.to_vec(), Object::Dictionary(dict));
            }
        }
    }

    fn set_default_font_entry(&mut self, alias: &str, font: Object) -> Result<()> {
        let (acro_slot, mut acro) = match self.acro_form()? {
            Some((slot, dict)) => (slot, dict),
            None => (None, Dictionary::new()),
        };
        let (dr_slot, mut dr) = entry(self, &acro, b"DR", "/AcroForm /DR must be a dictionary")?
            .unwrap_or_else(|| (None, Dictionary::new()));
        let (font_slot, mut fonts) = entry(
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
        self.store_entry(&mut dr, b"Font", font_slot, fonts);
        self.store_entry(&mut acro, b"DR", dr_slot, dr);
        self.store_acro_form(acro_slot, acro)
    }

    /// Set one `/AcroForm /DR /Font` alias for a standard Type 1 font on a
    /// newly authored document (§12.7.2).
    ///
    /// `base_font` must be one of the fourteen standard Type 1 base fonts and
    /// `alias` a non-empty ASCII PDF name not already present in `/DR /Font`.
    /// Other `/DR` entries and `/AcroForm` keys are preserved, and the saved
    /// document encrypts the new objects with the rest when
    /// [`DocumentBuilder::encrypt`] is active.
    pub fn set_form_default_font_alias(&mut self, alias: &str, base_font: &str) -> Result<()> {
        validate_font_alias(alias)?;
        let font = standard_type1_font(base_font)?;
        self.set_default_font_entry(alias, font)
    }

    /// Set one `/AcroForm /DR /Font` alias with a reference to an object
    /// already added to this builder (§12.7.2).
    ///
    /// The object must exist and carry a font dictionary and the alias must
    /// not already be present; otherwise the builder is left unchanged.
    pub fn set_form_default_font_alias_reference(
        &mut self,
        alias: &str,
        font: ObjectId,
    ) -> Result<()> {
        validate_font_alias(alias)?;
        let object = self.objects.get(&font.number).ok_or_else(|| {
            Error::malformed("an /AcroForm /DR /Font reference names an unknown object")
        })?;
        validate_font_object(object)?;
        self.set_default_font_entry(alias, Object::Reference(font))
    }

    /// Remove one `/AcroForm /DR /Font` alias from a newly authored document
    /// (§12.7.2), preserving the other default resources; removing an absent
    /// alias is a no-op.
    pub fn remove_form_default_font_alias(&mut self, alias: &str) -> Result<()> {
        validate_font_alias(alias)?;
        let Some((acro_slot, mut acro)) = self.acro_form()? else {
            return Ok(());
        };
        let Some((dr_slot, mut dr)) =
            entry(self, &acro, b"DR", "/AcroForm /DR must be a dictionary")?
        else {
            return Ok(());
        };
        let Some((font_slot, mut fonts)) = entry(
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
            self.store_entry(&mut dr, b"Font", font_slot, fonts);
        }
        self.store_entry(&mut acro, b"DR", dr_slot, dr);
        self.store_acro_form(acro_slot, acro)
    }
}
