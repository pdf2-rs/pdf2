//! Effective page boxes (`7.7.3.3`) resolved without cloning page dictionaries.

use crate::document::Document;
use crate::error::{Error, Result};
use crate::object::Object;
use crate::page::{Page, PageBoxes, Rect};

/// Resolve `/TrimBox`, `/BleedBox` and `/ArtBox` from the page itself.
///
/// Only `/MediaBox`, `/CropBox`, `/Resources` and `/Rotate` are inheritable
/// page attributes (Table 30); these three boxes are page-local and default to
/// the effective crop box when absent.
pub(crate) fn page_boxes(document: &Document, page: &Page) -> Result<PageBoxes> {
    let (trim_value, bleed_value, art_value) = match page.id {
        Some(id) => document.with_object(id, |object| {
            Ok(match object.as_dict() {
                Some(dict) => (
                    dict.get(b"TrimBox").cloned(),
                    dict.get(b"BleedBox").cloned(),
                    dict.get(b"ArtBox").cloned(),
                ),
                None => (None, None, None),
            })
        })?,
        None => (None, None, None),
    };
    let trim = box_value(document, trim_value.as_ref())?;
    let bleed = box_value(document, bleed_value.as_ref())?;
    let art = box_value(document, art_value.as_ref())?;
    Ok(PageBoxes {
        media_box: page.media_box,
        crop_box: page.crop_box,
        trim_box: trim.or(page.crop_box),
        bleed_box: bleed.or(page.crop_box),
        art_box: art.or(page.crop_box),
    })
}

fn box_value(document: &Document, value: Option<&Object>) -> Result<Option<Rect>> {
    let Some(value) = value else {
        return Ok(None);
    };
    let resolved_array;
    let items: &[Object] = match value {
        Object::Array(items) => items.as_slice(),
        Object::Reference(_) => {
            resolved_array = match document.resolve_shallow(Some(value))? {
                Some(Object::Array(items)) => items,
                _ => {
                    return Err(Error::Malformed {
                        what: "a page box must be an array of four numbers",
                        offset: None,
                    });
                }
            };
            resolved_array.as_slice()
        }
        _ => {
            return Err(Error::Malformed {
                what: "a page box must be an array of four numbers",
                offset: None,
            });
        }
    };
    if items.len() != 4 {
        return Err(Error::Malformed {
            what: "a page box must be an array of four numbers",
            offset: None,
        });
    }
    let mut values = [0.0_f64; 4];
    for (slot, item) in values.iter_mut().zip(items) {
        *slot = match item {
            Object::Integer(value) => *value as f64,
            Object::Real(value) => *value,
            _ => match document
                .resolve_shallow(Some(item))?
                .unwrap_or(Object::Null)
            {
                Object::Integer(value) => value as f64,
                Object::Real(value) => value,
                _ => {
                    return Err(Error::Malformed {
                        what: "a page box must be an array of four numbers",
                        offset: None,
                    });
                }
            },
        };
    }
    Ok(Some(Rect::new(values[0], values[1], values[2], values[3])))
}
