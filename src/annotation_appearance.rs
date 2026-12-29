//! Annotation normal appearance extraction (§12.5.5, Table 166).
//!
//! [`Document::page_annotation_appearance`] resolves one annotation's
//! `/AP /N` entry, selecting the `/AS` state from a state dictionary exactly as
//! the renderer and the flattening path do, and decodes the selected stream
//! through [`Document::stream_data`].

use alloc::string::String;
use alloc::vec::Vec;

use crate::document::Document;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId, Stream};
use crate::page::Rect;

/// Deepest indirect reference chain followed while resolving `/AP` entries.
const MAX_INDIRECT_DEPTH: usize = 16;

/// The identity matrix used when an appearance has no usable `/Matrix`.
const IDENTITY_MATRIX: [f64; 6] = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];

/// One annotation's selected normal appearance stream.
#[derive(Debug, Clone, PartialEq)]
pub struct AnnotationAppearance {
    /// The appearance state selected from an `/AP /N` state dictionary, or
    /// `None` when `/AP /N` is a direct stream.
    pub state: Option<String>,
    /// The object id of the selected appearance stream.
    pub stream: ObjectId,
    /// The stream's `/BBox`, normalised to `x0 <= x1` and `y0 <= y1`; `None`
    /// when absent or malformed.
    pub bbox: Option<Rect>,
    /// The stream's `/Matrix` entries, or the identity matrix
    /// `[1, 0, 0, 1, 0, 0]` when absent or malformed.
    pub matrix: [f64; 6],
    /// The selected stream's bytes, decrypted and decoded by
    /// [`Document::stream_data`].
    pub data: Vec<u8>,
}

/// Follow indirect references, remembering the last reference so the object id
/// of an appearance stream can be returned.
fn resolve_with_id(document: &Document, value: &Object) -> Result<(Option<ObjectId>, Object)> {
    let mut current = value.clone();
    let mut id = None;
    let mut seen: Vec<ObjectId> = Vec::new();
    loop {
        let Object::Reference(next) = current else {
            return Ok((id, current));
        };
        if seen.contains(&next) {
            return Err(Error::malformed("a cyclic indirect reference"));
        }
        if seen.len() >= MAX_INDIRECT_DEPTH {
            return Err(Error::malformed(
                "an indirect reference chain deeper than 16",
            ));
        }
        seen.push(next);
        id = Some(next);
        current = document.get_object(next)?;
    }
}

fn indirect_stream(id: Option<ObjectId>, stream: Stream) -> Result<(ObjectId, Stream)> {
    let Some(id) = id else {
        return Err(Error::malformed(
            "an annotation appearance stream must be indirect",
        ));
    };
    Ok((id, stream))
}

impl Document {
    fn appearance_number(&self, item: &Object) -> Option<f64> {
        let (_, object) = resolve_with_id(self, item).ok()?;
        object.as_real().filter(|value| value.is_finite())
    }

    fn appearance_bbox(&self, dict: &Dictionary) -> Option<Rect> {
        let value = dict.get(b"BBox")?;
        let (_, resolved) = resolve_with_id(self, value).ok()?;
        let Object::Array(items) = resolved else {
            return None;
        };
        if items.len() != 4 {
            return None;
        }
        let x0 = self.appearance_number(items.first()?)?;
        let y0 = self.appearance_number(items.get(1)?)?;
        let x1 = self.appearance_number(items.get(2)?)?;
        let y1 = self.appearance_number(items.get(3)?)?;
        Some(Rect::new(x0, y0, x1, y1))
    }

    fn appearance_matrix(&self, dict: &Dictionary) -> [f64; 6] {
        let Some(value) = dict.get(b"Matrix") else {
            return IDENTITY_MATRIX;
        };
        let Ok((_, resolved)) = resolve_with_id(self, value) else {
            return IDENTITY_MATRIX;
        };
        let Object::Array(items) = resolved else {
            return IDENTITY_MATRIX;
        };
        if items.len() != 6 {
            return IDENTITY_MATRIX;
        }
        let mut matrix = [0.0; 6];
        for (slot, item) in matrix.iter_mut().zip(&items) {
            let Some(value) = self.appearance_number(item) else {
                return IDENTITY_MATRIX;
            };
            *slot = value;
        }
        matrix
    }

    /// Extract one annotation's normal appearance stream from its `/AP /N`
    /// entry (§12.5.5, Table 166).
    ///
    /// `page_index` is the zero-based page index and `annotation_index` is the
    /// zero-based position in that page's `/Annots` array. `/AP /N` may be a
    /// form stream (returned with `state` `None`) or a dictionary of streams
    /// keyed by state names. For a state dictionary, an `/AS` name selects
    /// that entry; an absent or non-name `/AS` selects the first entry, and an
    /// `/AS` naming an undefined state returns `None` (matching the renderer's
    /// `/AS`-miss behaviour, so `annotation-missing-state.pdf`'s `/Missing`
    /// selection yields nothing). A direct `/AP /N` stream must be indirect so
    /// its [`AnnotationAppearance::stream`] id is meaningful.
    ///
    /// The selected stream's bytes are decoded through
    /// [`Document::stream_data`], so decryption, filters and the document's
    /// decoded-byte limit apply. `/BBox` is returned normalised when it has
    /// exactly four finite numeric entries (indirect entries resolved) and
    /// `None` when absent or malformed; `/Matrix` is returned when it has
    /// exactly six finite numeric entries and the identity matrix otherwise.
    ///
    /// Returns `None` when the annotation has no `/AP`, `/AP /N` is absent or
    /// `null`, a state dictionary is empty, or `/AS` names no state. An
    /// out-of-range page or annotation index, a non-dictionary annotation, a
    /// non-dictionary `/AP`, an `/AP /N` that is neither a stream nor a
    /// dictionary, or a selected state entry that is not a stream is refused
    /// with [`Error::Malformed`]; cyclic or over-deep indirect references and
    /// stream decode failures are refused too.
    pub fn page_annotation_appearance(
        &self,
        page_index: usize,
        annotation_index: usize,
    ) -> Result<Option<AnnotationAppearance>> {
        let page = self.page(page_index)?;
        let entries = self.annotation_entries(&page)?;
        let Some(entry) = entries.get(annotation_index) else {
            return Err(Error::malformed(
                "annotation index is past the last annotation",
            ));
        };
        let (_, annotation) = resolve_with_id(self, entry)?;
        let Object::Dictionary(dict) = annotation else {
            return Err(Error::malformed("annotation is not a dictionary"));
        };
        let Some(ap_value) = dict.get(b"AP") else {
            return Ok(None);
        };
        let (_, ap) = resolve_with_id(self, ap_value)?;
        let ap = match ap {
            Object::Null => return Ok(None),
            Object::Dictionary(ap) => ap,
            _ => return Err(Error::malformed("annotation /AP must be a dictionary")),
        };
        let Some(normal_value) = ap.get(b"N") else {
            return Ok(None);
        };
        let (normal_id, normal) = resolve_with_id(self, normal_value)?;
        let (stream_id, stream, state) = match normal {
            Object::Null => return Ok(None),
            Object::Stream(stream) => {
                let (id, stream) = indirect_stream(normal_id, stream)?;
                (id, stream, None)
            }
            Object::Dictionary(states) => {
                if states.is_empty() {
                    return Ok(None);
                }
                let requested = match dict.get(b"AS") {
                    None => None,
                    Some(value) => match resolve_with_id(self, value)?.1 {
                        Object::Name(name) => Some(name),
                        // A null or non-name `/AS` is ignored, as in the
                        // renderer's state selection.
                        _ => None,
                    },
                };
                let selected = match requested {
                    Some(name) => states
                        .get(name.as_slice())
                        .cloned()
                        .map(|value| (name, value)),
                    None => states
                        .iter()
                        .next()
                        .map(|(name, value)| (name.to_vec(), value.clone())),
                };
                let Some((state, value)) = selected else {
                    return Ok(None);
                };
                let state = crate::caps::bytes(&state)?;
                let (entry_id, entry) = resolve_with_id(self, &value)?;
                match entry {
                    Object::Null => return Ok(None),
                    Object::Stream(stream) => {
                        let (id, stream) = indirect_stream(entry_id, stream)?;
                        (id, stream, Some(state))
                    }
                    _ => {
                        return Err(Error::malformed(
                            "annotation /AP /N state entry must be a stream",
                        ));
                    }
                }
            }
            _ => {
                return Err(Error::malformed(
                    "annotation /AP /N must be a stream or a dictionary",
                ));
            }
        };
        let bbox = self.appearance_bbox(stream.dict());
        let matrix = self.appearance_matrix(stream.dict());
        let data = self.stream_data(stream_id)?;
        Ok(Some(AnnotationAppearance {
            state,
            stream: stream_id,
            bbox,
            matrix,
            data,
        }))
    }
}
