//! Effective page boxes (`7.7.3.3`) resolved without cloning page dictionaries.

use crate::document::Document;
use crate::error::{Error, Result};
use crate::object::Object;
use crate::page::{Page, PageBoxes, Rect};

/// Resolve `/TrimBox`, `/BleedBox` and `/ArtBox` from the page and its
/// ancestor chain, borrowing cached dictionaries and copying only the box
/// values that still need to be resolved.
pub(crate) fn page_boxes(document: &Document, page: &Page) -> Result<PageBoxes> {
    let (mut trim, mut bleed, mut art) = (None, None, None);
    if let Some(id) = page.id {
        let mut current = Some(id);
        for _ in 0..64 {
            let Some(object_id) = current else {
                break;
            };
            let (trim_value, bleed_value, art_value, parent) =
                document.with_object(object_id, |object| {
                    let Some(dict) = object.as_dict() else {
                        return Ok((None, None, None, None));
                    };
                    Ok((
                        if trim.is_none() {
                            dict.get(b"TrimBox").cloned()
                        } else {
                            None
                        },
                        if bleed.is_none() {
                            dict.get(b"BleedBox").cloned()
                        } else {
                            None
                        },
                        if art.is_none() {
                            dict.get(b"ArtBox").cloned()
                        } else {
                            None
                        },
                        dict.get(b"Parent").and_then(Object::as_reference),
                    ))
                })?;
            if trim.is_none() {
                trim = box_value(document, trim_value.as_ref())?;
            }
            if bleed.is_none() {
                bleed = box_value(document, bleed_value.as_ref())?;
            }
            if art.is_none() {
                art = box_value(document, art_value.as_ref())?;
            }
            if trim.is_some() && bleed.is_some() && art.is_some() {
                break;
            }
            current = parent;
        }
    }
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
            resolved_array = match document.resolve(Some(value))? {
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
            _ => match document.resolve(Some(item))?.unwrap_or(Object::Null) {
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
