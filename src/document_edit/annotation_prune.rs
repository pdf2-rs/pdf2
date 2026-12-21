//! AcroForm widget pruning used after flattening annotations.

use alloc::collections::BTreeSet;
use alloc::vec::Vec;

use crate::document::ObjectSource;
use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId};

enum ArrayLocation {
    Direct,
    Indirect(ObjectId),
}

fn is_leaf_widget(dict: &Dictionary) -> bool {
    matches!(dict.get(b"Subtype"), Some(Object::Name(name)) if name == b"Widget")
        && dict.get(b"Kids").is_none()
}

/// A terminal field that names its widget through a separate `/Widget`
/// reference; flattening that widget leaves the field with no widget.
fn linked_widget_flattened(dict: &Dictionary, flattened: &BTreeSet<u32>) -> bool {
    matches!(
        dict.get(b"Widget"),
        Some(Object::Reference(id)) if flattened.contains(&id.number)
    )
}

impl MutableDocument {
    fn load_array(&self, value: &Object) -> Result<(ArrayLocation, Vec<Object>)> {
        let (id, object) = self.resolve_with_id(value)?;
        match object {
            Object::Array(items) => Ok((
                id.map_or(ArrayLocation::Direct, ArrayLocation::Indirect),
                items,
            )),
            _ => Err(Error::malformed("/Fields or /Kids must be an array")),
        }
    }

    fn prune_fields(
        &mut self,
        items: Vec<Object>,
        flattened: &BTreeSet<u32>,
        depth: usize,
    ) -> Result<(Vec<Object>, bool)> {
        if depth > 64 {
            return Err(Error::malformed("AcroForm field tree is too deep"));
        }
        let mut out = Vec::with_capacity(items.len());
        let mut changed = false;
        for item in items {
            match item {
                Object::Reference(id) => {
                    let object = self.get_object(id)?;
                    let Some(dict) = object.as_dict().cloned() else {
                        out.push(Object::Reference(id));
                        continue;
                    };
                    if flattened.contains(&id.number) && is_leaf_widget(&dict) {
                        changed = true;
                        continue;
                    }
                    if dict.get(b"Kids").is_none() && linked_widget_flattened(&dict, flattened) {
                        changed = true;
                        continue;
                    }
                    if let Some(kids_value) = dict.get(b"Kids").cloned() {
                        let (location, kids) = self.load_array(&kids_value)?;
                        let (new_kids, kids_changed) =
                            self.prune_fields(kids, flattened, depth + 1)?;
                        if kids_changed {
                            changed = true;
                            if new_kids.is_empty() {
                                continue;
                            }
                            match location {
                                ArrayLocation::Direct => {
                                    let mut updated = dict;
                                    updated.insert("Kids", Object::Array(new_kids));
                                    self.set_object(id, Object::Dictionary(updated));
                                }
                                ArrayLocation::Indirect(kids_id) => {
                                    self.set_object(kids_id, Object::Array(new_kids));
                                }
                            }
                        }
                    }
                    out.push(Object::Reference(id));
                }
                Object::Dictionary(mut dict) => {
                    if dict.get(b"Kids").is_none() && linked_widget_flattened(&dict, flattened) {
                        changed = true;
                        continue;
                    }
                    if let Some(kids_value) = dict.get(b"Kids").cloned() {
                        let (location, kids) = self.load_array(&kids_value)?;
                        let (new_kids, kids_changed) =
                            self.prune_fields(kids, flattened, depth + 1)?;
                        if kids_changed {
                            changed = true;
                            if new_kids.is_empty() {
                                continue;
                            }
                            match location {
                                ArrayLocation::Direct => {
                                    dict.insert("Kids", Object::Array(new_kids));
                                }
                                ArrayLocation::Indirect(kids_id) => {
                                    self.set_object(kids_id, Object::Array(new_kids));
                                }
                            }
                        }
                    }
                    out.push(Object::Dictionary(dict));
                }
                other => out.push(other),
            }
        }
        Ok((out, changed))
    }

    fn prune_acro_fields(
        &mut self,
        acro: &mut Dictionary,
        flattened: &BTreeSet<u32>,
    ) -> Result<bool> {
        let Some(fields_value) = acro.get(b"Fields").cloned() else {
            return Ok(false);
        };
        let (location, items) = self.load_array(&fields_value)?;
        let (new_items, changed) = self.prune_fields(items, flattened, 0)?;
        if changed {
            match location {
                ArrayLocation::Direct => {
                    acro.insert("Fields", Object::Array(new_items));
                }
                ArrayLocation::Indirect(fields_id) => {
                    self.set_object(fields_id, Object::Array(new_items));
                }
            }
        }
        Ok(changed)
    }

    /// Prune leaf widgets whose annotation object id was flattened.
    pub(super) fn prune_form_widgets(&mut self, flattened: &BTreeSet<u32>) -> Result<()> {
        let root_id = self.root_id()?;
        let Some(catalog) = self.get_object(root_id)?.as_dict().cloned() else {
            return Ok(());
        };
        let Some(acro_value) = catalog.get(b"AcroForm").cloned() else {
            return Ok(());
        };
        match acro_value {
            Object::Reference(acro_id) => {
                let Some(mut acro) = self.get_object(acro_id)?.as_dict().cloned() else {
                    return Ok(());
                };
                if self.prune_acro_fields(&mut acro, flattened)? {
                    self.set_object(acro_id, Object::Dictionary(acro));
                }
            }
            Object::Dictionary(mut acro) => {
                if self.prune_acro_fields(&mut acro, flattened)? {
                    let mut catalog = catalog;
                    catalog.insert("AcroForm", Object::Dictionary(acro));
                    self.set_object(root_id, Object::Dictionary(catalog));
                }
            }
            _ => {}
        }
        Ok(())
    }
}
