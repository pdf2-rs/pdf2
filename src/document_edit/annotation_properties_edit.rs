//! Annotation review state, highlighting mode, line endings, popup pairing
//! and optional-content assignment authoring (§12.5.2, §12.5.3, §12.5.4).

use alloc::format;
use alloc::vec;

use crate::annotation_line_ends::{LINE_ENDINGS, LineEndings};
use crate::annotation_review::{
    ANNOTATION_STATE_MODELS, AnnotationReviewState, HIGHLIGHT_MODES, valid_state,
};
use crate::document::ObjectSource;
use crate::document_edit::MutableDocument;
use crate::document_edit::annotation_build::{MAX_PAGE_ANNOTATIONS, validate_rect};
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId};

fn read_annotation(
    edit: &MutableDocument,
    items: &[Object],
    annotation_index: usize,
) -> Result<(Option<ObjectId>, Dictionary)> {
    let item = items
        .get(annotation_index)
        .ok_or_else(|| Error::malformed("annotation index is past the last annotation"))?;
    match item {
        Object::Reference(id) => {
            let dict = edit
                .get_object(*id)?
                .as_dict()
                .cloned()
                .ok_or_else(|| Error::malformed("annotation is not a dictionary"))?;
            Ok((Some(*id), dict))
        }
        Object::Dictionary(dict) => Ok((None, dict.clone())),
        _ => Err(Error::malformed("annotation is not a dictionary")),
    }
}

impl MutableDocument {
    /// Set or clear one annotation's `/StateModel` and `/State` (§12.5.3
    /// Tables 170–171).
    ///
    /// `model` must be `Marked` (states `Marked`, `Unmarked`) or `Review`
    /// (states `Accepted`, `Rejected`, `Cancelled`, `Completed`, `None`);
    /// `None` removes both entries.
    pub fn set_page_annotation_review_state(
        &mut self,
        index: usize,
        annotation_index: usize,
        state: Option<&AnnotationReviewState>,
    ) -> Result<()> {
        if let Some(state) = state
            && (!ANNOTATION_STATE_MODELS.contains(&state.model.as_str())
                || !valid_state(&state.model, &state.state))
        {
            return Err(Error::form(format!(
                "annotations state `{}` does not belong to model `{}`",
                state.state, state.model
            )));
        }
        self.update_annotation(index, annotation_index, |dict| match state {
            Some(state) => {
                dict.insert("StateModel", Object::name(state.model.as_str()));
                dict.insert("State", Object::name(state.state.as_str()));
            }
            None => {
                dict.remove(b"StateModel");
                dict.remove(b"State");
            }
        })
    }

    /// Set or clear one annotation's `/H` highlighting mode (§12.5.2
    /// Table 164).
    ///
    /// The mode must be `N` (none), `I` (invert), `O` (outline) or `P`
    /// (push); `None` removes `/H`.
    pub fn set_page_annotation_highlight_mode(
        &mut self,
        index: usize,
        annotation_index: usize,
        mode: Option<&str>,
    ) -> Result<()> {
        if let Some(mode) = mode
            && !HIGHLIGHT_MODES.contains(&mode)
        {
            return Err(Error::malformed("an annotation /H must be N, I, O or P"));
        }
        self.update_annotation(index, annotation_index, |dict| match mode {
            Some(mode) => {
                dict.insert("H", Object::name(mode));
            }
            None => {
                dict.remove(b"H");
            }
        })
    }

    /// Set or clear one annotation's `/LE` line endings (§12.5.4 Table 176).
    ///
    /// Both styles must name entries of [`LINE_ENDINGS`]; `None` removes
    /// `/LE`.
    pub fn set_page_annotation_line_endings(
        &mut self,
        index: usize,
        annotation_index: usize,
        endings: Option<&LineEndings>,
    ) -> Result<()> {
        if let Some(endings) = endings {
            for style in [&endings.start, &endings.end] {
                if !LINE_ENDINGS.contains(&style.as_str()) {
                    return Err(Error::form(format!(
                        "`{style}` is not a standard annotation line ending"
                    )));
                }
            }
        }
        self.update_annotation(index, annotation_index, |dict| match endings {
            Some(endings) => {
                dict.insert(
                    "LE",
                    Object::Array(vec![
                        Object::name(endings.start.as_str()),
                        Object::name(endings.end.as_str()),
                    ]),
                );
            }
            None => {
                dict.remove(b"LE");
            }
        })
    }

    /// Link annotation `annotation_index` to popup annotation `popup_index`
    /// on the same page through `/Popup` and the reciprocal `/Parent`
    /// (§12.5.3 Table 166).
    ///
    /// Both annotations must be indirect objects, the target must have
    /// `/Subtype /Popup`, the indices must differ, and neither annotation may
    /// already point at a different popup or parent; refusals happen before
    /// either annotation changes.
    pub fn set_page_annotation_popup(
        &mut self,
        index: usize,
        annotation_index: usize,
        popup_index: usize,
    ) -> Result<()> {
        self.atomic(|edit| edit.set_popup_inner(index, annotation_index, popup_index))
    }

    /// Create a `/Subtype /Popup` annotation for the parent annotation at
    /// `parent_annotation_index` on page `index` and append it to the page's
    /// `/Annots` (§12.5.6.14 Table 166).
    ///
    /// The popup carries `/Rect`, `/Open` and `/Parent`, while the parent gets
    /// the reciprocal `/Popup`. The page and parent must exist, the parent
    /// must be an indirect non-popup annotation with no `/Popup` yet, and
    /// `rect` must have finite coordinates and positive dimensions; every
    /// refusal leaves the document unchanged.
    pub fn add_popup_annotation(
        &mut self,
        index: usize,
        parent_annotation_index: usize,
        rect: crate::Rect,
        open: bool,
    ) -> Result<ObjectId> {
        self.atomic(|edit| edit.add_popup_inner(index, parent_annotation_index, rect, open))
    }

    fn add_popup_inner(
        &mut self,
        index: usize,
        parent_annotation_index: usize,
        rect: crate::Rect,
        open: bool,
    ) -> Result<ObjectId> {
        let rect = validate_rect(rect)?;
        let (page_id, mut page_dict) = self.editable_page(index)?;
        let mut items = self.page_annotations(&page_dict)?;
        if items.len() >= MAX_PAGE_ANNOTATIONS {
            return Err(Error::TooMany {
                what: "page annotation entries",
                limit: MAX_PAGE_ANNOTATIONS,
            });
        }
        let (parent_id, mut parent) = read_annotation(self, &items, parent_annotation_index)?;
        let parent_id = parent_id
            .ok_or_else(|| Error::malformed("the parent annotation is not an indirect object"))?;
        let subtype = match parent.get(b"Subtype") {
            Some(value) => match self.resolve(Some(value))? {
                Some(Object::Name(name)) => Some(name),
                _ => None,
            },
            None => None,
        };
        if subtype.as_deref() == Some(b"Popup".as_slice()) {
            return Err(Error::malformed(
                "the parent annotation cannot be a Popup annotation",
            ));
        }
        match parent.get(b"Popup") {
            None | Some(Object::Null) => {}
            Some(_) => {
                return Err(Error::form(
                    "the annotation already has a popup; clear it first",
                ));
            }
        }
        let mut popup = Dictionary::new();
        popup.insert("Type", Object::name("Annot"));
        popup.insert("Subtype", Object::name("Popup"));
        popup.insert(
            "Rect",
            Object::Array(vec![
                Object::Real(rect.x0),
                Object::Real(rect.y0),
                Object::Real(rect.x1),
                Object::Real(rect.y1),
            ]),
        );
        popup.insert("Parent", Object::Reference(parent_id));
        popup.insert("Open", Object::Boolean(open));
        let popup_id = self.try_add_object(Object::Dictionary(popup))?;
        parent.insert("Popup", Object::Reference(popup_id));
        self.set_object(parent_id, Object::Dictionary(parent));
        items.push(Object::Reference(popup_id));
        page_dict.insert("Annots", Object::Array(items));
        self.set_object(page_id, Object::Dictionary(page_dict));
        Ok(popup_id)
    }

    fn set_popup_inner(
        &mut self,
        index: usize,
        annotation_index: usize,
        popup_index: usize,
    ) -> Result<()> {
        let (_, page_dict) = self.editable_page(index)?;
        let items = self.page_annotations(&page_dict)?;
        if annotation_index >= items.len() || popup_index >= items.len() {
            return Err(Error::malformed(
                "annotation index is past the last annotation",
            ));
        }
        if annotation_index == popup_index {
            return Err(Error::malformed("an annotation cannot be its own popup"));
        }
        let (parent_id, parent) = read_annotation(self, &items, annotation_index)?;
        let (popup_id, popup) = read_annotation(self, &items, popup_index)?;
        let parent_id = parent_id
            .ok_or_else(|| Error::malformed("the parent annotation is not an indirect object"))?;
        let popup_id = popup_id
            .ok_or_else(|| Error::malformed("the popup annotation is not an indirect object"))?;
        if parent_id == popup_id {
            return Err(Error::malformed("an annotation cannot be its own popup"));
        }
        let subtype = match popup.get(b"Subtype") {
            Some(value) => match self.resolve(Some(value))? {
                Some(Object::Name(name)) => Some(name),
                _ => None,
            },
            None => None,
        };
        if subtype.as_deref() != Some(b"Popup".as_slice()) {
            return Err(Error::malformed(
                "the popup target annotation must have /Subtype /Popup",
            ));
        }
        match parent.get(b"Popup") {
            None | Some(Object::Null) => {}
            Some(Object::Reference(id)) if *id == popup_id => {}
            Some(_) => {
                return Err(Error::form(
                    "the annotation already has a popup; clear it first",
                ));
            }
        }
        match popup.get(b"Parent") {
            None | Some(Object::Null) => {}
            Some(Object::Reference(id)) if *id == parent_id => {}
            Some(_) => {
                return Err(Error::form(
                    "the popup annotation already has a parent; clear it first",
                ));
            }
        }
        self.update_annotation(index, annotation_index, |dict| {
            dict.insert("Popup", Object::Reference(popup_id));
        })?;
        self.update_annotation(index, popup_index, |dict| {
            dict.insert("Parent", Object::Reference(parent_id));
        })
    }

    /// Remove one annotation's `/Popup` and `/Parent` links, clearing the
    /// reciprocal entry on the same-page annotation that names it.
    pub fn clear_page_annotation_popup(
        &mut self,
        index: usize,
        annotation_index: usize,
    ) -> Result<()> {
        self.atomic(|edit| edit.clear_popup_inner(index, annotation_index))
    }

    fn clear_popup_inner(&mut self, index: usize, annotation_index: usize) -> Result<()> {
        let (_, page_dict) = self.editable_page(index)?;
        let items = self.page_annotations(&page_dict)?;
        let (own_id, dict) = read_annotation(self, &items, annotation_index)?;
        let popup_ref = match dict.get(b"Popup") {
            None | Some(Object::Null) => None,
            Some(Object::Reference(id)) => Some(*id),
            Some(_) => {
                return Err(Error::malformed(
                    "an annotation /Popup must be an indirect reference",
                ));
            }
        };
        let parent_ref = match dict.get(b"Parent") {
            None | Some(Object::Null) => None,
            Some(Object::Reference(id)) => Some(*id),
            Some(_) => {
                return Err(Error::malformed(
                    "an annotation /Parent must be an indirect reference",
                ));
            }
        };
        self.update_annotation(index, annotation_index, |dict| {
            dict.remove(b"Popup");
            dict.remove(b"Parent");
        })?;
        if let Some(own_id) = own_id {
            if let Some(popup_id) = popup_ref
                && let Some(position) = items
                    .iter()
                    .position(|item| item.as_reference() == Some(popup_id))
            {
                self.update_annotation(index, position, |dict| {
                    if matches!(dict.get(b"Parent"), Some(Object::Reference(id)) if *id == own_id) {
                        dict.remove(b"Parent");
                    }
                })?;
            }
            if let Some(parent_id) = parent_ref
                && let Some(position) = items
                    .iter()
                    .position(|item| item.as_reference() == Some(parent_id))
            {
                self.update_annotation(index, position, |dict| {
                    if matches!(dict.get(b"Popup"), Some(Object::Reference(id)) if *id == own_id) {
                        dict.remove(b"Popup");
                    }
                })?;
            }
        }
        Ok(())
    }

    /// Set or clear one annotation's `/OC` optional-content reference
    /// (§12.5.2 Table 164).
    ///
    /// A present group id must match a group declared in the catalog's
    /// `/OCProperties /OCGs`; the canonical group reference is written so
    /// the renderer applies the layer's visibility. `None` removes `/OC`.
    pub fn set_page_annotation_optional_content(
        &mut self,
        index: usize,
        annotation_index: usize,
        group: Option<ObjectId>,
    ) -> Result<()> {
        let reference = match group {
            None => None,
            Some(id) => {
                let content = self.base().optional_content()?.ok_or_else(|| {
                    Error::form("the catalog declares no optional content groups")
                })?;
                let canonical = content
                    .groups
                    .iter()
                    .find(|group| group.id.number == id.number)
                    .map(|group| group.id)
                    .ok_or_else(|| {
                        Error::form(format!(
                            "optional content group {} is not declared",
                            id.number
                        ))
                    })?;
                Some(Object::Reference(canonical))
            }
        };
        self.update_annotation(index, annotation_index, |dict| match &reference {
            Some(value) => {
                dict.insert("OC", value.clone());
            }
            None => {
                dict.remove(b"OC");
            }
        })
    }

    /// Set or clear one annotation's `/AS` appearance state (§12.5.2
    /// Table 166, §12.5.5).
    ///
    /// A present `state` must name a stream entry of the annotation's
    /// `/AP /N` state dictionary: a missing or non-dictionary `/AP`, a direct
    /// stream `/N`, an absent state name and a state entry that does not
    /// resolve to a stream are refused before the annotation changes. The
    /// state name is written as a name object and unrelated keys are
    /// preserved. `None` removes `/AS` without consulting `/AP`, so a direct
    /// stream `/N` can still be cleared.
    pub fn set_page_annotation_appearance_state(
        &mut self,
        index: usize,
        annotation_index: usize,
        state: Option<&str>,
    ) -> Result<()> {
        if let Some(name) = state {
            appearance_state_name(name)?;
            let (_, page_dict) = self.editable_page(index)?;
            let items = self.page_annotations(&page_dict)?;
            let (_, dict) = read_annotation(self, &items, annotation_index)?;
            let Some(ap_value) = dict.get(b"AP") else {
                return Err(Error::malformed("the annotation has no /AP dictionary"));
            };
            let (_, ap) = self.resolve_with_id(ap_value)?;
            let Object::Dictionary(ap) = ap else {
                return Err(Error::malformed("the annotation /AP must be a dictionary"));
            };
            let Some(normal_value) = ap.get(b"N") else {
                return Err(Error::malformed("the annotation /AP has no /N appearance"));
            };
            let (_, normal) = self.resolve_with_id(normal_value)?;
            let Object::Dictionary(states) = normal else {
                return Err(Error::malformed(
                    "the annotation /AP /N is not a state dictionary",
                ));
            };
            let Some(entry) = states.get(name.as_bytes()) else {
                return Err(Error::form(format!(
                    "annotation /AP /N has no state `{name}`"
                )));
            };
            let (_, appearance) = self.resolve_with_id(entry)?;
            if !matches!(appearance, Object::Stream(_)) {
                return Err(Error::form(format!(
                    "annotation /AP /N state `{name}` is not a stream"
                )));
            }
        }
        self.update_annotation(index, annotation_index, |dict| match state {
            Some(name) => {
                dict.insert("AS", Object::name(name));
            }
            None => {
                dict.remove(b"AS");
            }
        })
    }

    /// Set or clear one annotation's `/RC` rich-text string (§12.5.2
    /// Table 164, §12.5.6).
    ///
    /// A present value is written as a PDF text string after checking it
    /// against the crate's text cap; `None` removes `/RC`. Unrelated
    /// annotation entries are preserved and every refusal happens before the
    /// document changes.
    pub fn set_page_annotation_rich_text(
        &mut self,
        index: usize,
        annotation_index: usize,
        rich_text: Option<&str>,
    ) -> Result<()> {
        let object = match rich_text {
            Some(text) => Some(crate::document_edit::text_object(text)?),
            None => None,
        };
        self.update_annotation(index, annotation_index, |dict| match &object {
            Some(value) => {
                dict.insert("RC", value.clone());
            }
            None => {
                dict.remove(b"RC");
            }
        })
    }
}

fn appearance_state_name(name: &str) -> Result<()> {
    if name.is_empty() || name.as_bytes().contains(&0) {
        return Err(Error::malformed(
            "an annotation /AS must be a non-empty name without NUL bytes",
        ));
    }
    if name.len() > crate::caps::MAX_TEXT_BYTES {
        return Err(Error::TooMany {
            what: "an annotation /AS name",
            limit: crate::caps::MAX_TEXT_BYTES,
        });
    }
    Ok(())
}
