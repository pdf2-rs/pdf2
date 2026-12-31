//! Page viewport `/PtData` point data authoring (§12.9.1, Table 272).

use alloc::vec::Vec;

use super::authoring_text::name_object;
use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object};
use crate::point_data::{PointData, validate_point_data};

/// Ceiling on the page's `/VP` array entries.
const MAX_VIEWPORTS: usize = 4096;

fn point_data_object(data: &PointData) -> Result<Object> {
    validate_point_data(data)?;
    let mut dict = Dictionary::new();
    dict.insert("Type", Object::name("PtData"));
    if let Some(subtype) = &data.subtype {
        dict.insert(
            "Subtype",
            name_object(subtype, "a point data /Subtype must not be empty")?,
        );
    }
    let mut names = Vec::with_capacity(data.names.len());
    for name in &data.names {
        names.push(name_object(
            name,
            "a point data /Names entry must not be empty",
        )?);
    }
    dict.insert("Names", Object::Array(names));
    let mut xpts = Vec::with_capacity(data.xpts.len());
    for point in &data.xpts {
        let mut coords = Vec::with_capacity(point.len());
        for &coordinate in point {
            coords.push(Object::Real(coordinate));
        }
        xpts.push(Object::Array(coords));
    }
    dict.insert("XPTS", Object::Array(xpts));
    Ok(Object::Dictionary(dict))
}

/// Replace or remove one viewport's `/PtData` entry, preserving every other
/// key of that viewport dictionary and every other viewport.
fn update_viewport_pt_data(
    edit: &mut MutableDocument,
    page_index: usize,
    viewport_index: usize,
    update: impl FnOnce(&mut Dictionary) -> bool,
) -> Result<()> {
    let (page_id, mut page) = edit.editable_page(page_index)?;
    let value = match page.get(b"VP").cloned() {
        Some(value) => value,
        None => {
            return Err(Error::malformed("viewport index is past the last viewport"));
        }
    };
    let (mut items, array_id) = match value {
        Object::Array(items) => (items, None),
        Object::Reference(id) => match edit.get_object(id)? {
            Object::Array(items) => (items, Some(id)),
            Object::Null => (Vec::new(), Some(id)),
            _ => return Err(Error::malformed("page /VP must be an array")),
        },
        Object::Null => (Vec::new(), None),
        _ => return Err(Error::malformed("page /VP must be an array")),
    };
    if items.len() > MAX_VIEWPORTS {
        return Err(Error::TooMany {
            what: "page /VP entries",
            limit: MAX_VIEWPORTS,
        });
    }
    let entry = items
        .get(viewport_index)
        .cloned()
        .ok_or_else(|| Error::malformed("viewport index is past the last viewport"))?;
    match entry {
        Object::Reference(id) => {
            let mut dict = edit
                .get_object(id)?
                .as_dict()
                .cloned()
                .ok_or_else(|| Error::malformed("a page viewport must be a dictionary"))?;
            if update(&mut dict) {
                edit.set_object(id, Object::Dictionary(dict));
            }
        }
        Object::Dictionary(mut dict) => {
            if !update(&mut dict) {
                return Ok(());
            }
            items[viewport_index] = Object::Dictionary(dict);
            match array_id {
                Some(id) => edit.set_object(id, Object::Array(items)),
                None => {
                    page.insert("VP", Object::Array(items));
                    edit.set_object(page_id, Object::Dictionary(page));
                }
            }
        }
        _ => return Err(Error::malformed("a page viewport must be a dictionary")),
    }
    Ok(())
}

impl MutableDocument {
    /// Set page `page_index`'s viewport `viewport_index`'s `/PtData` point data
    /// dictionary (§12.9.1, Table 272).
    ///
    /// The dictionary is written with `/Type /PtData`, `/Subtype /Cloud` when
    /// `data.subtype` is set, `/Names` and `/XPTS`. The value is fully validated
    /// before the overlay changes: `/Names` must be a permutation of `LAT`,
    /// `LON` and `ALT`, each point must hold three finite numbers, and at most
    /// [`MAX_POINT_DATA_POINTS`](crate::MAX_POINT_DATA_POINTS) points are stored. The target viewport's other
    /// keys, every other viewport, and the page's unrelated entries are
    /// preserved; out-of-range pages or viewports are refused.
    pub fn set_page_viewport_point_data(
        &mut self,
        page_index: usize,
        viewport_index: usize,
        data: &PointData,
    ) -> Result<()> {
        let object = point_data_object(data)?;
        update_viewport_pt_data(self, page_index, viewport_index, move |dict| {
            dict.insert("PtData", object);
            true
        })
    }

    /// Remove page `page_index`'s viewport `viewport_index`'s `/PtData` point
    /// data dictionary, if present.
    ///
    /// The viewport's other keys, every other viewport, and the page's
    /// unrelated entries are preserved; a viewport without `/PtData` leaves the
    /// overlay unchanged.
    pub fn clear_page_viewport_point_data(
        &mut self,
        page_index: usize,
        viewport_index: usize,
    ) -> Result<()> {
        update_viewport_pt_data(self, page_index, viewport_index, |dict| {
            dict.remove(b"PtData").is_some()
        })
    }
}
