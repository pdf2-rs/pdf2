//! Removing an authored or existing form field and its widgets (§12.7.2).

use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use crate::document::ObjectSource;
use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId};

fn counter_text(edit: &MutableDocument, dict: &Dictionary) -> Result<Option<String>> {
    let Some(value) = dict.get(b"T") else {
        return Ok(None);
    };
    match edit.resolve(Some(value))? {
        Some(Object::String(text)) => Ok(Some(crate::caps::text(&text)?)),
        Some(Object::Name(name)) => Ok(Some(String::from_utf8_lossy(&name).into_owned())),
        _ => Ok(None),
    }
}

fn read_acro_form(edit: &MutableDocument) -> Result<Option<(Option<ObjectId>, Dictionary)>> {
    let root_id = match edit.base().trailer().get(b"Root") {
        Some(Object::Reference(id)) => *id,
        _ => return Err(Error::malformed("/Root must be an indirect object")),
    };
    let catalog = edit
        .get_object(root_id)?
        .as_dict()
        .cloned()
        .ok_or_else(|| Error::malformed("the catalog is not a dictionary"))?;
    match catalog.get(b"AcroForm").cloned() {
        None | Some(Object::Null) => Ok(None),
        Some(Object::Reference(id)) => {
            let dict = edit
                .get_object(id)?
                .as_dict()
                .cloned()
                .ok_or_else(|| Error::malformed("/AcroForm is not a dictionary"))?;
            Ok(Some((Some(id), dict)))
        }
        Some(Object::Dictionary(dict)) => Ok(Some((None, dict))),
        Some(other) => match edit.resolve(Some(&other))? {
            Some(Object::Dictionary(dict)) => Ok(Some((None, dict))),
            _ => Err(Error::malformed("/AcroForm is not a dictionary")),
        },
    }
}

fn write_acro_form(
    edit: &mut MutableDocument,
    id: Option<ObjectId>,
    dict: Dictionary,
) -> Result<()> {
    if let Some(id) = id {
        edit.set_object(id, Object::Dictionary(dict));
        return Ok(());
    }
    let root_id = match edit.base().trailer().get(b"Root") {
        Some(Object::Reference(id)) => *id,
        _ => return Err(Error::malformed("/Root must be an indirect object")),
    };
    let mut catalog = edit
        .get_object(root_id)?
        .as_dict()
        .cloned()
        .ok_or_else(|| Error::malformed("the catalog is not a dictionary"))?;
    catalog.insert("AcroForm", Object::Dictionary(dict));
    edit.set_object(root_id, Object::Dictionary(catalog));
    Ok(())
}

fn remove_reference_from_array(
    edit: &mut MutableDocument,
    dict: &mut Dictionary,
    key: &[u8],
    targets: &[ObjectId],
) -> Result<usize> {
    let filter = |items: Vec<Object>| -> (Vec<Object>, bool) {
        let before = items.len();
        let kept: Vec<Object> = items
            .into_iter()
            .filter(|item| item.as_reference().is_none_or(|id| !targets.contains(&id)))
            .collect();
        let changed = kept.len() != before;
        (kept, changed)
    };
    match dict.get(key).cloned() {
        None | Some(Object::Null) => Ok(0),
        Some(Object::Array(items)) => {
            let (items, changed) = filter(items);
            let remaining = items.len();
            if changed {
                if remaining == 0 {
                    dict.remove(key);
                } else {
                    dict.insert(key.to_vec(), Object::Array(items));
                }
            }
            Ok(remaining)
        }
        Some(Object::Reference(array_id)) => {
            let items = match edit.get_object(array_id)? {
                Object::Array(items) => items,
                Object::Null => Vec::new(),
                _ => return Err(Error::malformed("a field tree array is not an array")),
            };
            let (items, changed) = filter(items);
            let remaining = items.len();
            if changed {
                edit.set_object(array_id, Object::Array(items));
            }
            Ok(remaining)
        }
        Some(_) => Err(Error::malformed("a field tree array is not an array")),
    }
}

fn remove_page_annotations(edit: &mut MutableDocument, targets: &[ObjectId]) -> Result<()> {
    if targets.is_empty() {
        return Ok(());
    }
    let count = edit.page_count()?;
    for index in 0..count {
        let page = edit.page(index)?;
        let Some(page_id) = page.id else {
            continue;
        };
        let Some(mut page_dict) = edit.get_object(page_id)?.as_dict().cloned() else {
            continue;
        };
        let changed = match page_dict.get(b"Annots").cloned() {
            None | Some(Object::Null) => false,
            Some(Object::Array(items)) => {
                let before = items.len();
                let kept: Vec<Object> = items
                    .into_iter()
                    .filter(|item| item.as_reference().is_none_or(|id| !targets.contains(&id)))
                    .collect();
                let changed = kept.len() != before;
                if changed {
                    if kept.is_empty() {
                        page_dict.remove(b"Annots");
                    } else {
                        page_dict.insert("Annots", Object::Array(kept));
                    }
                }
                changed
            }
            Some(Object::Reference(array_id)) => match edit.get_object(array_id)? {
                Object::Array(items) => {
                    let before = items.len();
                    let kept: Vec<Object> = items
                        .into_iter()
                        .filter(|item| item.as_reference().is_none_or(|id| !targets.contains(&id)))
                        .collect();
                    let changed = kept.len() != before;
                    if changed {
                        edit.set_object(array_id, Object::Array(kept));
                    }
                    changed
                }
                _ => false,
            },
            Some(_) => false,
        };
        if changed {
            edit.set_object(page_id, Object::Dictionary(page_dict));
        }
    }
    Ok(())
}

fn clear_calculation_order(
    edit: &mut MutableDocument,
    acro: &mut Dictionary,
    targets: &[ObjectId],
) {
    let Some(value) = acro.get(b"CO").cloned() else {
        return;
    };
    let filter = |items: Vec<Object>| -> Vec<Object> {
        items
            .into_iter()
            .filter(|item| item.as_reference().is_none_or(|id| !targets.contains(&id)))
            .collect()
    };
    match value {
        Object::Array(items) => {
            let items = filter(items);
            if items.is_empty() {
                acro.remove(b"CO");
            } else {
                acro.insert("CO", Object::Array(items));
            }
        }
        Object::Reference(id) => {
            if let Ok(Object::Array(items)) = edit.get_object(id) {
                let items = filter(items);
                edit.set_object(id, Object::Array(items));
            }
        }
        _ => {}
    }
}

impl MutableDocument {
    /// Remove the form field named `name`, its widgets and its page
    /// annotation entries (§12.7.2).
    ///
    /// The fully-qualified name is resolved through the form field tree (or
    /// the overlay's own newly added fields). The field's reference is removed
    /// from `/AcroForm /Fields` (or its parent's `/Kids`), each widget is
    /// removed from its page's `/Annots`, references in `/AcroForm /CO` are
    /// dropped, and the removed objects are deleted from the incremental
    /// update. A parent field left with no children is pruned as well. An
    /// unknown name is refused without changing the overlay.
    pub fn remove_form_field(&mut self, name: &str) -> Result<()> {
        self.atomic(|edit| edit.remove_form_field_inner(name))
    }

    fn remove_form_field_inner(&mut self, name: &str) -> Result<()> {
        if let Some(field) = crate::forms::field(self.base(), name)? {
            let target_id = field
                .write_id()
                .ok_or_else(|| Error::form(format!("field `{name}` has no object to remove")))?;
            let mut removed = Vec::new();
            if field.ids.len() == 1 {
                let Some((acro_id, mut acro)) = read_acro_form(self)? else {
                    return Err(Error::malformed("the document has no /AcroForm"));
                };
                let _ = remove_reference_from_array(self, &mut acro, b"Fields", &[target_id])?;
                clear_calculation_order(self, &mut acro, &[target_id]);
                write_acro_form(self, acro_id, acro)?;
            } else {
                let mut current = target_id;
                let mut pruned_current = false;
                let mut all_removed = vec![target_id];
                for parent_id in field.ids.iter().skip(1) {
                    let Some(mut parent) = self.get_object(*parent_id)?.as_dict().cloned() else {
                        break;
                    };
                    let remaining =
                        remove_reference_from_array(self, &mut parent, b"Kids", &[current])?;
                    self.set_object(*parent_id, Object::Dictionary(parent));
                    if remaining > 0 {
                        pruned_current = false;
                        break;
                    }
                    all_removed.push(*parent_id);
                    current = *parent_id;
                    pruned_current = true;
                }
                if pruned_current {
                    let Some((acro_id, mut acro)) = read_acro_form(self)? else {
                        return Err(Error::malformed("the document has no /AcroForm"));
                    };
                    let _ = remove_reference_from_array(self, &mut acro, b"Fields", &all_removed)?;
                    clear_calculation_order(self, &mut acro, &all_removed);
                    write_acro_form(self, acro_id, acro)?;
                    removed.extend(all_removed);
                } else {
                    removed.push(target_id);
                }
            }
            for widget in &field.widgets {
                if let Some(id) = widget.id
                    && !removed.contains(&id)
                {
                    removed.push(id);
                }
            }
            remove_page_annotations(self, &removed)?;
            for id in removed {
                self.delete_object(id);
            }
            return Ok(());
        }
        // A field added in this same overlay is not visible to the base
        // readers yet: find it in the overlay's /AcroForm /Fields array.
        let Some((acro_id, mut acro)) = read_acro_form(self)? else {
            return Err(Error::form(format!("no field named `{name}`")));
        };
        let mut items = match acro.get(b"Fields").cloned() {
            None | Some(Object::Null) => Vec::new(),
            Some(Object::Array(items)) => items,
            Some(Object::Reference(id)) => match self.get_object(id)? {
                Object::Array(items) => items,
                Object::Null => Vec::new(),
                _ => return Err(Error::malformed("/AcroForm /Fields must be an array")),
            },
            Some(_) => return Err(Error::malformed("/AcroForm /Fields must be an array")),
        };
        let mut position = None;
        for (index, item) in items.iter().enumerate() {
            let Some(id) = item.as_reference() else {
                continue;
            };
            let Some(dict) = self.get_object(id)?.as_dict().cloned() else {
                continue;
            };
            if counter_text(self, &dict)?.as_deref() == Some(name) {
                position = Some(index);
                break;
            }
        }
        let Some(position) = position else {
            return Err(Error::form(format!("no field named `{name}`")));
        };
        let target_id = items[position]
            .as_reference()
            .ok_or_else(|| Error::malformed("a direct field cannot be removed"))?;
        let field_dict = self
            .get_object(target_id)?
            .as_dict()
            .cloned()
            .ok_or_else(|| Error::malformed("the field is not a dictionary"))?;
        let mut removed = vec![target_id];
        if let Some(value) = field_dict.get(b"Kids") {
            let kids = match self.resolve(Some(value))? {
                Some(Object::Array(items)) => items,
                _ => Vec::new(),
            };
            for kid in kids {
                if let Some(id) = kid.as_reference() {
                    removed.push(id);
                }
            }
        }
        items.remove(position);
        if items.is_empty() {
            acro.remove(b"Fields");
        } else {
            acro.insert("Fields", Object::Array(items));
        }
        clear_calculation_order(self, &mut acro, &removed);
        write_acro_form(self, acro_id, acro)?;
        remove_page_annotations(self, &removed)?;
        for id in removed {
            self.delete_object(id);
        }
        Ok(())
    }
}
