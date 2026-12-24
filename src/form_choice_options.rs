//! `/Opt` choice entries (12.7.4.4), kept out of `forms.rs` by the file-length gate.

use alloc::vec::Vec;

use crate::document::Document;
use crate::error::{Error, Result};
use crate::forms::ChoiceOption;
use crate::object::Object;

pub(crate) fn parse(document: &Document, opt: &Object) -> Result<Vec<ChoiceOption>> {
    let items: &[Object] = match opt {
        Object::Array(items) => {
            if items.len() > 4096 {
                return Err(Error::TooMany {
                    what: "/Opt entries",
                    limit: 4096,
                });
            }
            items.as_slice()
        }
        _ => return Err(Error::malformed("/Opt must be an array")),
    };
    let mut options = Vec::with_capacity(items.len());
    for item in items {
        if let Object::Array(parts) = item
            && parts.len() > 4096
        {
            return Err(Error::TooMany {
                what: "/Opt choice option entries",
                limit: 4096,
            });
        }
        let resolved;
        let item = match item {
            Object::Array(_) => item,
            _ => {
                resolved = document
                    .resolve_shallow(Some(item))?
                    .unwrap_or(Object::Null);
                &resolved
            }
        };
        match item {
            Object::String(string) => {
                let text = string.text_value();
                crate::caps::check_text(&text)?;
                options.push(ChoiceOption {
                    export: text.clone(),
                    display: text,
                });
            }
            Object::Array(parts) => {
                if parts.len() > 4096 {
                    return Err(Error::TooMany {
                        what: "/Opt choice option entries",
                        limit: 4096,
                    });
                }
                if !(1..=2).contains(&parts.len()) {
                    return Err(Error::malformed(
                        "/Opt array entries must hold one or two strings",
                    ));
                }
                let mut strings = Vec::with_capacity(parts.len());
                for part in parts {
                    let resolved;
                    let part = if matches!(part, Object::String(_)) {
                        part
                    } else {
                        resolved = document
                            .resolve_shallow(Some(part))?
                            .unwrap_or(Object::Null);
                        &resolved
                    };
                    let Object::String(string) = part else {
                        return Err(Error::malformed(
                            "/Opt entries must be strings or arrays of strings",
                        ));
                    };
                    strings.push(string.text_value());
                }
                match strings.as_slice() {
                    [export, display] => {
                        crate::caps::check_text(export)?;
                        crate::caps::check_text(display)?;
                        options.push(ChoiceOption {
                            export: export.clone(),
                            display: display.clone(),
                        });
                    }
                    [text] => {
                        crate::caps::check_text(text)?;
                        options.push(ChoiceOption {
                            export: text.clone(),
                            display: text.clone(),
                        });
                    }
                    _ => unreachable!("array length was checked"),
                }
            }
            _ => {
                return Err(Error::malformed(
                    "/Opt entries must be strings or arrays of strings",
                ));
            }
        }
    }
    Ok(options)
}
