//! Flatten visible annotation appearances into page content.

use alloc::collections::BTreeSet;
use alloc::format;
use alloc::vec::Vec;

use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId, Stream};
use crate::optional_content_visibility::OcVisibility;
use crate::page::{Page, Rect};

const HIDDEN_MASK: i64 = 0b100011;

struct PlanEntry {
    stream: Stream,
    stream_id: Option<ObjectId>,
    matrix: [f64; 6],
}

struct Appearance {
    stream: Stream,
    stream_id: Option<ObjectId>,
}

fn rect_from_object(object: &Object) -> Option<Rect> {
    let items = object.as_array()?;
    if items.len() < 4 {
        return None;
    }
    let value = |index: usize| items.get(index).and_then(Object::as_real);
    let (x0, y0, x1, y1) = (value(0)?, value(1)?, value(2)?, value(3)?);
    Some(Rect::new(x0.min(x1), y0.min(y1), x0.max(x1), y0.max(y1)))
}

impl MutableDocument {
    /// Follow indirect references, remembering the object number that held the
    /// final value so a stream can be reused as an XObject resource.
    pub(super) fn resolve_with_id(&self, value: &Object) -> Result<(Option<ObjectId>, Object)> {
        let mut id = None;
        let mut current = value.clone();
        for _ in 0..32 {
            match current {
                Object::Reference(next) => {
                    id = Some(next);
                    current = self.get_object(next)?;
                }
                other => return Ok((id, other)),
            }
        }
        Err(Error::malformed("an indirect reference chain is too deep"))
    }

    fn annotation_hidden(&self, dict: &Dictionary) -> Result<bool> {
        let Some(value) = dict.get(b"F") else {
            return Ok(false);
        };
        let (_, object) = self.resolve_with_id(value)?;
        let flags = object.as_integer().unwrap_or_default();
        Ok(flags & HIDDEN_MASK != 0)
    }

    fn flatten_normal_appearance(&self, dict: &Dictionary) -> Result<Option<Appearance>> {
        let Some(ap_value) = dict.get(b"AP") else {
            return Ok(None);
        };
        let (_, ap) = self.resolve_with_id(ap_value)?;
        let Object::Dictionary(ap) = ap else {
            return Ok(None);
        };
        let Some(normal_value) = ap.get(b"N") else {
            return Ok(None);
        };
        let (id, normal) = self.resolve_with_id(normal_value)?;
        match normal {
            Object::Stream(stream) => Ok(Some(Appearance {
                stream,
                stream_id: id,
            })),
            Object::Dictionary(states) => {
                let state = match dict.get(b"AS") {
                    Some(value) => match self.resolve_with_id(value)?.1 {
                        Object::Name(name) => states.get(name.as_slice()).cloned(),
                        _ => None,
                    },
                    None => None,
                }
                .or_else(|| states.iter().next().map(|(_, value)| value.clone()));
                let Some(state) = state else {
                    return Ok(None);
                };
                let (id, object) = self.resolve_with_id(&state)?;
                match object {
                    Object::Stream(stream) => Ok(Some(Appearance {
                        stream,
                        stream_id: id,
                    })),
                    _ => Ok(None),
                }
            }
            _ => Ok(None),
        }
    }

    fn appearance_matrix(&self, dict: &Dictionary) -> Result<[f64; 6]> {
        let identity = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];
        let Some(value) = dict.get(b"Matrix") else {
            return Ok(identity);
        };
        let (_, object) = self.resolve_with_id(value)?;
        let Some(items) = object.as_array() else {
            return Ok(identity);
        };
        if items.len() < 6 {
            return Ok(identity);
        }
        let value = |index: usize| {
            items
                .get(index)
                .and_then(Object::as_real)
                .unwrap_or_default()
        };
        Ok([value(0), value(1), value(2), value(3), value(4), value(5)])
    }

    fn xobject_names(&self, page: &Page) -> Result<BTreeSet<Vec<u8>>> {
        let mut names = BTreeSet::new();
        let Some(resources) = page.resources.as_ref() else {
            return Ok(names);
        };
        let Some(xobjects) = resources.get(b"XObject") else {
            return Ok(names);
        };
        let (_, object) = self.resolve_with_id(xobjects)?;
        if let Object::Dictionary(map) = object {
            for (name, _) in map.iter() {
                names.insert(Vec::from(name));
            }
        }
        Ok(names)
    }

    fn insert_page_xobjects(
        &mut self,
        resources: &mut Dictionary,
        entries: &[(Vec<u8>, ObjectId)],
    ) -> Result<()> {
        let existing = resources.get(b"XObject").cloned();
        let mut map = match existing.clone() {
            Some(Object::Dictionary(map)) => map,
            Some(Object::Reference(id)) => {
                let (_, object) = self.resolve_with_id(&Object::Reference(id))?;
                object.as_dict().cloned().ok_or_else(|| {
                    Error::malformed("page /Resources /XObject must be a dictionary")
                })?
            }
            Some(Object::Null) | None => Dictionary::new(),
            Some(_) => {
                return Err(Error::malformed(
                    "page /Resources /XObject must be a dictionary",
                ));
            }
        };
        for (name, id) in entries {
            map.insert(name.clone(), Object::Reference(*id));
        }
        if let Some(Object::Reference(original)) = existing {
            let (target, _) = self.resolve_with_id(&Object::Reference(original))?;
            self.set_object(target.unwrap_or(original), Object::Dictionary(map));
        } else {
            resources.insert("XObject", Object::Dictionary(map));
        }
        Ok(())
    }

    fn add_page_xobjects(
        &mut self,
        page: &Page,
        page_dict: &mut Dictionary,
        entries: &[(Vec<u8>, ObjectId)],
    ) -> Result<()> {
        match page_dict.get(b"Resources").cloned() {
            Some(Object::Reference(original)) => {
                let (target, object) = self.resolve_with_id(&Object::Reference(original))?;
                let mut resources = object
                    .as_dict()
                    .cloned()
                    .ok_or_else(|| Error::malformed("page /Resources must be a dictionary"))?;
                self.insert_page_xobjects(&mut resources, entries)?;
                self.set_object(target.unwrap_or(original), Object::Dictionary(resources));
            }
            Some(Object::Dictionary(mut resources)) => {
                self.insert_page_xobjects(&mut resources, entries)?;
                page_dict.insert("Resources", Object::Dictionary(resources));
            }
            Some(Object::Null) | None => {
                let mut resources = page.resources.clone().unwrap_or_default();
                self.insert_page_xobjects(&mut resources, entries)?;
                page_dict.insert("Resources", Object::Dictionary(resources));
            }
            Some(_) => {
                return Err(Error::malformed("page /Resources must be a dictionary"));
            }
        }
        Ok(())
    }

    /// Flatten every visible annotation appearance on page `index` into the
    /// page's content and return how many annotations were flattened.
    ///
    /// Each annotation's normal appearance stream is drawn with the same
    /// transformed-`/BBox`-onto-`/Rect` placement the renderer uses, after the
    /// existing page content, and registered under a unique `/Pdf2FlatN` name
    /// in the page's `/XObject` resources (indirect resource dictionaries are
    /// updated in place and existing entries are preserved). Flattened entries
    /// leave `/Annots`; a page with no annotations, with only hidden
    /// annotations or with entries lacking a usable appearance is left alone.
    /// Link annotations without an appearance are therefore kept.
    ///
    /// Widget appearances are flattened as well. Leaf `/Widget` entries in the
    /// `/AcroForm /Fields` tree are pruned when their indirect object id was
    /// flattened, as is a field whose `/Kids` array becomes empty; direct or
    /// otherwise unlinked form entries are left alone.
    pub fn flatten_page_annotations(&mut self, index: usize) -> Result<usize> {
        let page = self.page(index)?;
        let (page_id, mut page_dict) = self.editable_page(index)?;
        let items = self.page_annotations(&page_dict)?;
        if items.is_empty() {
            return Ok(0);
        }
        let mut plan = Vec::new();
        let mut flattened_indices = BTreeSet::new();
        let mut flattened_ids = BTreeSet::new();
        let oc = OcVisibility::from_document(self.base());
        for (item_index, item) in items.iter().enumerate() {
            let (annotation_id, resolved) = match self.resolve_with_id(item) {
                Ok(pair) => pair,
                Err(_) => continue,
            };
            let Some(dict) = resolved.as_dict() else {
                continue;
            };
            if self.annotation_hidden(dict)?
                || oc
                    .as_ref()
                    .is_some_and(|oc| !oc.allows_annotation(self.base(), dict))
            {
                continue;
            }
            let Some(rect_value) = dict.get(b"Rect") else {
                continue;
            };
            let Ok((_, rect_object)) = self.resolve_with_id(rect_value) else {
                continue;
            };
            let Some(rect) = rect_from_object(&rect_object) else {
                continue;
            };
            if !rect.width().is_finite()
                || !rect.height().is_finite()
                || rect.width() <= 0.0
                || rect.height() <= 0.0
            {
                continue;
            }
            let Ok(Some(appearance)) = self.flatten_normal_appearance(dict) else {
                continue;
            };
            let Some(bbox_value) = appearance.stream.dict().get(b"BBox") else {
                continue;
            };
            let Ok((_, bbox_object)) = self.resolve_with_id(bbox_value) else {
                continue;
            };
            let Some(bbox) = rect_from_object(&bbox_object) else {
                continue;
            };
            let matrix = self.appearance_matrix(appearance.stream.dict())?;
            let corners = [
                (bbox.x0, bbox.y0),
                (bbox.x1, bbox.y0),
                (bbox.x1, bbox.y1),
                (bbox.x0, bbox.y1),
            ]
            .map(|(x, y)| {
                (
                    matrix[0] * x + matrix[2] * y + matrix[4],
                    matrix[1] * x + matrix[3] * y + matrix[5],
                )
            });
            let (mut min_x, mut min_y) = (f64::MAX, f64::MAX);
            let (mut max_x, mut max_y) = (f64::MIN, f64::MIN);
            for (x, y) in corners {
                min_x = min_x.min(x);
                min_y = min_y.min(y);
                max_x = max_x.max(x);
                max_y = max_y.max(y);
            }
            let width = max_x - min_x;
            let height = max_y - min_y;
            if !width.is_finite() || !height.is_finite() || width <= 0.0 || height <= 0.0 {
                continue;
            }
            let scale_x = rect.width() / width;
            let scale_y = rect.height() / height;
            let translate_x = rect.x0 - min_x * scale_x;
            let translate_y = rect.y0 - min_y * scale_y;
            if ![scale_x, scale_y, translate_x, translate_y]
                .iter()
                .all(|value| value.is_finite())
            {
                continue;
            }
            if let Some(id) = annotation_id {
                flattened_ids.insert(id.number);
            }
            flattened_indices.insert(item_index);
            plan.push(PlanEntry {
                stream: appearance.stream,
                stream_id: appearance.stream_id,
                matrix: [scale_x, 0.0, 0.0, scale_y, translate_x, translate_y],
            });
        }
        if plan.is_empty() {
            return Ok(0);
        }

        let mut existing = self.xobject_names(&page)?;
        let mut entries = Vec::with_capacity(plan.len());
        let mut content = Vec::new();
        let mut counter = 0_u32;
        for entry in plan {
            let stream_id = match entry.stream_id {
                Some(id) => id,
                None => self.add_object(Object::Stream(entry.stream)),
            };
            let name = loop {
                let candidate = format!("Pdf2Flat{counter}").into_bytes();
                counter += 1;
                if existing.insert(candidate.clone()) {
                    break candidate;
                }
            };
            content.extend_from_slice(b"q\n");
            for value in entry.matrix {
                Object::Real(value).write_to(&mut content);
                content.push(b' ');
            }
            content.extend_from_slice(b"cm\n/");
            content.extend_from_slice(&name);
            content.extend_from_slice(b" Do\nQ\n");
            entries.push((name, stream_id));
        }

        let flattened_count = flattened_indices.len();
        self.add_page_xobjects(&page, &mut page_dict, &entries)?;
        let remaining: Vec<Object> = items
            .into_iter()
            .enumerate()
            .filter(|(item_index, _)| !flattened_indices.contains(item_index))
            .map(|(_, item)| item)
            .collect();
        if remaining.is_empty() {
            page_dict.remove(b"Annots");
        } else {
            page_dict.insert("Annots", Object::Array(remaining));
        }
        self.set_object(page_id, Object::Dictionary(page_dict));
        self.append_page_content(index, content)?;
        if !flattened_ids.is_empty() {
            self.prune_form_widgets(&flattened_ids)?;
        }
        Ok(flattened_count)
    }

    /// Flatten every visible annotation appearance on every page, returning
    /// the total number of annotations flattened.
    pub fn flatten_all_annotations(&mut self) -> Result<usize> {
        let pages = self.page_count()?;
        let mut total = 0;
        for index in 0..pages {
            total += self.flatten_page_annotations(index)?;
        }
        Ok(total)
    }
}
