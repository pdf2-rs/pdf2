//! Page `/Resources /Pattern` pattern resource authoring (§8.7.3 Table 75,
//! §8.7.4.1 Table 75).

use crate::caps;
use crate::document_edit::authoring_text::name_bytes;
use crate::document_edit::page_extgstate_edit::editable_page_resources;
use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId, Stream};
use crate::page_pattern::{
    MAX_PATTERN_ENTRIES, PatternResourceDetail, parse_pattern_dictionary, resolve_pattern_chain,
    resolved_pattern_entry,
};

fn check_entries(dict: &Dictionary, what: &'static str) -> Result<()> {
    if dict.entries().len() > MAX_PATTERN_ENTRIES {
        return Err(Error::TooMany {
            what,
            limit: MAX_PATTERN_ENTRIES,
        });
    }
    Ok(())
}

fn number_object(value: f64) -> Object {
    if value.is_finite() && value > -9.0e15 && value < 9.0e15 && value as i64 as f64 == value {
        Object::Integer(value as i64)
    } else {
        Object::Real(value)
    }
}

fn matrix_object(matrix: [f64; 6]) -> Result<Object> {
    if !matrix.iter().all(|value| value.is_finite()) {
        return Err(Error::malformed(
            "a pattern /Matrix must be an array of six finite numbers",
        ));
    }
    Ok(Object::Array(
        matrix.into_iter().map(number_object).collect(),
    ))
}

fn pattern_map(edit: &MutableDocument, resources: &Dictionary) -> Result<Dictionary> {
    let Some(value) = resources.get(b"Pattern") else {
        return Ok(Dictionary::new());
    };
    let map = match resolve_pattern_chain(edit, value)? {
        None => return Ok(Dictionary::new()),
        Some(Object::Dictionary(map)) => map,
        Some(_) => return Err(Error::malformed("/Resources /Pattern must be a dictionary")),
    };
    check_entries(&map, "/Pattern entries")?;
    for (name, value) in map.iter() {
        if name.is_empty() {
            return Err(Error::malformed(
                "a /Pattern resource name must not be empty",
            ));
        }
        caps::bytes(name)?;
        if let Some((_, dict, _)) = resolved_pattern_entry(edit, value)? {
            parse_pattern_dictionary(edit, &dict)?;
        }
    }
    Ok(map)
}

fn tiling_object(
    source: &impl crate::document::ObjectSource,
    pattern: &PatternResourceDetail,
) -> Result<Dictionary> {
    let paint_type = pattern
        .paint_type
        .ok_or_else(|| Error::malformed("a tiling pattern detail is missing /PaintType"))?;
    if !matches!(paint_type, 1 | 2) {
        return Err(Error::malformed(
            "a tiling pattern /PaintType must be 1 or 2",
        ));
    }
    let tiling_type = pattern
        .tiling_type
        .ok_or_else(|| Error::malformed("a tiling pattern detail is missing /TilingType"))?;
    if !matches!(tiling_type, 1..=3) {
        return Err(Error::malformed(
            "a tiling pattern /TilingType must be 1, 2 or 3",
        ));
    }
    let bbox = pattern
        .bbox
        .ok_or_else(|| Error::malformed("a tiling pattern detail is missing /BBox"))?;
    if !bbox.x0.is_finite()
        || !bbox.y0.is_finite()
        || !bbox.x1.is_finite()
        || !bbox.y1.is_finite()
        || !bbox.width().is_finite()
        || !bbox.height().is_finite()
    {
        return Err(Error::malformed(
            "a tiling pattern /BBox must have finite coordinates and extents",
        ));
    }
    let x_step = pattern
        .x_step
        .ok_or_else(|| Error::malformed("a tiling pattern detail is missing /XStep"))?;
    let y_step = pattern
        .y_step
        .ok_or_else(|| Error::malformed("a tiling pattern detail is missing /YStep"))?;
    if !x_step.is_finite() || x_step == 0.0 {
        return Err(Error::malformed(
            "a tiling pattern /XStep must be a finite nonzero number",
        ));
    }
    if !y_step.is_finite() || y_step == 0.0 {
        return Err(Error::malformed(
            "a tiling pattern /YStep must be a finite nonzero number",
        ));
    }
    let mut dict = Dictionary::new();
    dict.insert("Type", Object::name("Pattern"));
    dict.insert("PatternType", Object::Integer(1));
    dict.insert("PaintType", Object::Integer(paint_type));
    dict.insert("TilingType", Object::Integer(tiling_type));
    dict.insert("BBox", crate::writer_support::rect_object(bbox));
    dict.insert("XStep", number_object(x_step));
    dict.insert("YStep", number_object(y_step));
    if let Some(matrix) = pattern.matrix {
        dict.insert("Matrix", matrix_object(matrix)?);
    }
    if let Some(resources) = &pattern.resources {
        check_entries(
            resources,
            "a tiling pattern /Resources dictionary's entries",
        )?;
        dict.insert("Resources", Object::Dictionary(resources.clone()));
    }
    parse_pattern_dictionary(source, &dict)?;
    Ok(dict)
}

fn shading_object(
    source: &impl crate::document::ObjectSource,
    pattern: &PatternResourceDetail,
) -> Result<Dictionary> {
    let shading = pattern
        .shading
        .as_ref()
        .ok_or_else(|| Error::malformed("a shading pattern detail is missing /Shading"))?;
    let mut dict = Dictionary::new();
    dict.insert("Type", Object::name("Pattern"));
    dict.insert("PatternType", Object::Integer(2));
    dict.insert("Shading", shading.clone());
    if let Some(matrix) = pattern.matrix {
        dict.insert("Matrix", matrix_object(matrix)?);
    }
    if let Some(gstate) = &pattern.ext_gstate {
        check_entries(gstate, "a shading pattern /ExtGState dictionary's entries")?;
        dict.insert("ExtGState", Object::Dictionary(gstate.clone()));
    }
    parse_pattern_dictionary(source, &dict)?;
    Ok(dict)
}

fn pattern_object(
    source: &impl crate::document::ObjectSource,
    pattern: &PatternResourceDetail,
) -> Result<Object> {
    let dict = match pattern.pattern_type {
        1 => tiling_object(source, pattern)?,
        2 => shading_object(source, pattern)?,
        _ => {
            return Err(Error::malformed("a pattern /PatternType must be 1 or 2"));
        }
    };
    Ok(match &pattern.stream {
        Some(data) => {
            let mut stream_dict = dict;
            stream_dict.insert("Length", Object::Integer(data.len() as i64));
            Object::Stream(Stream::new(stream_dict, data.clone()))
        }
        None => Object::Dictionary(dict),
    })
}

fn store_pattern_map(
    edit: &mut MutableDocument,
    page_id: ObjectId,
    mut page_dict: Dictionary,
    mut resources: Dictionary,
    map: Dictionary,
) {
    if map.is_empty() {
        resources.remove(b"Pattern");
    } else {
        resources.insert("Pattern", Object::Dictionary(map));
    }
    page_dict.insert("Resources", Object::Dictionary(resources));
    edit.set_object(page_id, Object::Dictionary(page_dict));
}

impl MutableDocument {
    /// Set or replace the named `/Resources /Pattern` resource on page
    /// `index` (§8.7.3 Table 75, §8.7.4.1 Table 75).
    ///
    /// `name` becomes the `/Pattern` key and must be non-empty and at most
    /// 4096 bytes. `pattern` is validated before the document changes:
    /// `/PatternType` must be 1 or 2; a tiling pattern requires `/PaintType` 1
    /// or 2, `/TilingType` 1, 2 or 3, a finite four-number `/BBox`, finite
    /// nonzero `/XStep` and `/YStep` and optional finite six-number `/Matrix`
    /// and bounded `/Resources`; a shading pattern requires a `/Shading`
    /// dictionary or stream (an indirect reference is resolved and validated),
    /// and optional finite six-number `/Matrix` and bounded `/ExtGState`.
    /// When [`PatternResourceDetail::stream`] is `Some`, the pattern is
    /// written as a stream carrying those bytes; otherwise it is written as a
    /// dictionary. The detail's `name` and `object` are ignored.
    ///
    /// Other `/Pattern` entries, unrelated `/Resources` entries and unrelated
    /// page entries are preserved. The `/Pattern` map and `/Resources` are
    /// written as page-local copies so pages sharing resources stay unchanged;
    /// a missing `/Resources` or `/Pattern` is created. A direct page, an
    /// out-of-range index, malformed existing resources, maps or pattern
    /// entries, an unresolved or malformed `/Shading` reference and a
    /// `/Pattern` map at its 4096-entry cap when adding a new name are
    /// refused.
    pub fn set_page_pattern_resource(
        &mut self,
        index: usize,
        name: &str,
        pattern: &PatternResourceDetail,
    ) -> Result<()> {
        let key = name_bytes(name, "a /Pattern resource name must not be empty")?;
        let object = pattern_object(self, pattern)?;
        let (page_id, page_dict, resources) = editable_page_resources(self, index)?;
        let mut map = pattern_map(self, &resources)?;
        if !map.contains_key(&key) && map.entries().len() >= MAX_PATTERN_ENTRIES {
            return Err(Error::TooMany {
                what: "/Pattern entries",
                limit: MAX_PATTERN_ENTRIES,
            });
        }
        if matches!(object, Object::Stream(_)) {
            return self.atomic(|edit| {
                let id = edit.try_add_object(object)?;
                map.insert(key, Object::Reference(id));
                store_pattern_map(edit, page_id, page_dict, resources, map);
                Ok(())
            });
        }
        map.insert(key, object);
        store_pattern_map(self, page_id, page_dict, resources, map);
        Ok(())
    }

    /// Remove the named `/Resources /Pattern` resource from page `index`
    /// (§8.7.3 Table 75, §8.7.4.1 Table 75).
    ///
    /// Every other `/Pattern` entry, unrelated `/Resources` entry and
    /// unrelated page entry is preserved; an emptied `/Pattern` map is
    /// removed. The `/Pattern` map and `/Resources` are written as page-local
    /// copies so pages sharing resources stay unchanged. An absent resource
    /// dictionary, map or name is left untouched; a direct page, an
    /// out-of-range index and malformed existing resources, maps or pattern
    /// entries are refused.
    pub fn clear_page_pattern_resource(&mut self, index: usize, name: &str) -> Result<()> {
        let key = name_bytes(name, "a /Pattern resource name must not be empty")?;
        let (page_id, page_dict, resources) = editable_page_resources(self, index)?;
        let mut map = pattern_map(self, &resources)?;
        if map.remove(&key).is_none() {
            return Ok(());
        }
        store_pattern_map(self, page_id, page_dict, resources, map);
        Ok(())
    }
}
