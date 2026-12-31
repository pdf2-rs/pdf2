//! `/Launch` action `/Win` platform dictionary authoring on `/Link`
//! annotations (§12.4, §12.6.4.6 Tables 207 and 208).

use alloc::vec::Vec;

use crate::action_detail::MAX_ACTION_ENTRIES;
use crate::action_launch_win::{LaunchWinDetail, launch_win_operation_bytes};
use crate::document::ObjectSource;
use crate::document_edit::link_action_edit::link_annotation_index;
use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, PdfString};

fn win_text_object(value: &str) -> Result<Object> {
    crate::caps::check_text(value)?;
    let mut string = PdfString::literal(Vec::new());
    string.set_text_value(value);
    Ok(Object::String(string))
}

fn validate_win_detail(detail: &LaunchWinDetail) -> Result<()> {
    if detail.file.is_empty() {
        return Err(Error::malformed(
            "a /Launch action /Win needs an /F file name",
        ));
    }
    crate::caps::check_text(&detail.file)?;
    if let Some(directory) = &detail.directory {
        crate::caps::check_text(directory)?;
    }
    if let Some(parameters) = &detail.parameters {
        crate::caps::check_text(parameters)?;
    }
    Ok(())
}

fn launch_action_dictionary(edit: &MutableDocument, dict: &Dictionary) -> Result<Dictionary> {
    match dict.get(b"A") {
        Some(value) => match edit.resolve(Some(value))? {
            Some(Object::Dictionary(existing)) => Ok(existing),
            _ => Ok(Dictionary::new()),
        },
        None => Ok(Dictionary::new()),
    }
}

fn win_dictionary(
    edit: &MutableDocument,
    action: &Dictionary,
    detail: &LaunchWinDetail,
) -> Result<Dictionary> {
    let mut win = match action.get(b"Win") {
        Some(value) => match edit.resolve(Some(value))? {
            Some(Object::Dictionary(existing)) => existing,
            _ => Dictionary::new(),
        },
        None => Dictionary::new(),
    };
    win.insert("F", win_text_object(&detail.file)?);
    match &detail.directory {
        Some(directory) => win.insert("D", win_text_object(directory)?),
        None => win.remove(b"D"),
    };
    match &detail.parameters {
        Some(parameters) => win.insert("P", win_text_object(parameters)?),
        None => win.remove(b"P"),
    };
    match detail.operation {
        Some(operation) => {
            win.insert(
                "O",
                Object::String(PdfString::literal(
                    launch_win_operation_bytes(operation).to_vec(),
                )),
            );
        }
        None => {
            win.remove(b"O");
        }
    }
    Ok(win)
}

impl MutableDocument {
    /// Set or clear one `/Link` annotation's `/Launch` action `/Win`
    /// platform dictionary (§12.6.4.6, Tables 207 and 208).
    ///
    /// `Some` writes `/S /Launch` and the `/Win` dictionary with `/F` and the
    /// optional `/D`, `/O` and `/P` entries into the existing `/A` dictionary,
    /// preserving `/F`, `/NewWindow`, `/Next` and unrelated action keys, plus
    /// unknown keys inside an existing `/Win` dictionary. `None` removes only
    /// `/Win` while preserving the action and annotation. Validation happens
    /// before any annotation changes.
    pub fn set_page_annotation_launch_win_detail(
        &mut self,
        index: usize,
        annotation_index: usize,
        detail: Option<&LaunchWinDetail>,
    ) -> Result<()> {
        if let Some(detail) = detail {
            validate_win_detail(detail)?;
        }
        let (page_id, mut page_dict, mut items) =
            link_annotation_index(self, index, annotation_index)?;
        let (id, mut dict) = match items[annotation_index].clone() {
            Object::Reference(id) => {
                let dict = self
                    .get_object(id)?
                    .as_dict()
                    .cloned()
                    .ok_or_else(|| Error::malformed("annotation is not a dictionary"))?;
                (Some(id), dict)
            }
            Object::Dictionary(dict) => (None, dict),
            _ => return Err(Error::malformed("annotation is not a dictionary")),
        };
        match detail {
            Some(detail) => {
                let mut action_dict = launch_action_dictionary(self, &dict)?;
                action_dict.insert("S", Object::name("Launch"));
                let win = win_dictionary(self, &action_dict, detail)?;
                let win_entries = win.entries().len();
                action_dict.insert("Win", Object::Dictionary(win));
                if action_dict.entries().len() > MAX_ACTION_ENTRIES {
                    return Err(Error::TooMany {
                        what: "a /Launch action dictionary's entries",
                        limit: MAX_ACTION_ENTRIES,
                    });
                }
                if win_entries > MAX_ACTION_ENTRIES {
                    return Err(Error::TooMany {
                        what: "a /Launch action /Win dictionary's entries",
                        limit: MAX_ACTION_ENTRIES,
                    });
                }
                dict.insert("A", Object::Dictionary(action_dict));
            }
            None => {
                let mut action_dict = match self.resolve(dict.get(b"A"))? {
                    Some(Object::Dictionary(existing)) => existing,
                    _ => return Ok(()),
                };
                if action_dict.remove(b"Win").is_none() {
                    return Ok(());
                }
                dict.insert("A", Object::Dictionary(action_dict));
            }
        }
        match id {
            Some(id) => self.set_object(id, Object::Dictionary(dict)),
            None => {
                items[annotation_index] = Object::Dictionary(dict);
                page_dict.insert("Annots", Object::Array(items));
                self.set_object(page_id, Object::Dictionary(page_dict));
            }
        }
        Ok(())
    }
}
