//! Catalog, page and form write helpers that build on the public overlay API.
mod additional_actions_edit;
mod annotation_appearance;
mod annotation_attachment_api;
mod annotation_author;
pub(crate) mod annotation_build;
mod annotation_edit;
mod annotation_flatten;
mod annotation_geometry;
mod annotation_metadata_edit;
mod annotation_properties_edit;
mod annotation_prune;
mod annotation_quadpoints_edit;
mod annotation_reply_edit;
mod annotation_rotation_edit;
mod annotation_style_edit;
mod annotation_text;
mod annotation_wave20;
mod attachment_annotation;
mod attachment_api;
mod attachment_edit;
mod attachment_params_edit;
mod authoring_text;
mod catalog_edit;
mod collection_edit;
mod extensions_edit;
mod file_spec_edit;
mod form_actions_edit;
mod form_appearance;
mod form_choice;
mod form_create;
mod form_create_buttons;
mod form_create_choice;
mod form_create_push;
mod form_create_signature;
mod form_default_resources_edit;
mod form_edit;
mod form_metadata_edit;
mod form_option_edit;
mod form_remove;
mod form_rename;
mod form_reset;
mod form_style;
mod form_text;
mod form_widget_appearance_edit;
mod free_text_edit;
mod image_page;
mod import_page;
mod line_annotation_edit;
mod link_action_edit;
mod watermark_annotation;
pub(crate) use additional_actions_edit::declared_oc_groups;
mod mark_info_edit;
mod measure_edit;
mod metadata_edit;
mod named_destination_edit;
mod named_link;
mod oc_config_edit;
mod oc_group_edit;
mod oc_layout_edit;
mod oc_properties;
mod oc_usage_edit;
mod optional_content_edit;
mod output_intents_edit;
mod page_edit;
mod page_extgstate_edit;
mod page_group_edit;
mod page_identity_edit;
mod page_metadata_edit;
mod page_prepress_edit;
mod page_pressteps_edit;
mod page_thumbnail_edit;
mod page_viewport_edit;
mod parts_edit;
mod piece_edit;
mod redact_edit;
mod requirements_edit;
mod stamp_annotation;
mod text_annotation_edit;
mod text_page;
mod threads_edit;
pub(crate) mod transition_edit;
mod viewer_boundary_edit;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId, PdfString, Stream};
use crate::{document::ObjectSource, edit::MutableDocument};
use alloc::{vec, vec::Vec};
pub(crate) use authoring_text::text_object;
pub(crate) use measure_edit::{geospatial_object, measurement_object};
/// Resolve one indirect reference through the overlay without expanding arrays.
pub(crate) fn shallow(edit: &MutableDocument, object: Option<&Object>) -> Result<Option<Object>> {
    match object {
        None => Ok(None),
        Some(Object::Reference(id)) => Ok(Some(edit.get_object(*id)?)),
        Some(other) => Ok(Some(other.clone())),
    }
}
impl MutableDocument {
    /// Insert a page drawing `content` at zero-based `index`.
    ///
    /// An index equal to the page count appends through [`add_page`](Self::add_page);
    /// otherwise the new page is placed before that page in its parent's `/Kids`
    /// array and `/Count` is incremented on every ancestor. Direct pages and
    /// out-of-range indexes are refused.
    pub fn insert_page(&mut self, index: usize, content: impl Into<Vec<u8>>) -> Result<ObjectId> {
        let count = self.page_count()?;
        if index > count {
            return Err(Error::malformed("page index is past the last page"));
        }
        if index == count {
            return self.add_page(content);
        }
        let limit = self.base().page_limit();
        if count + 1 > limit {
            return Err(Error::TooMany {
                what: "the page tree",
                limit,
            });
        }
        let target = self.page(index)?;
        let target_id = target
            .id
            .ok_or_else(|| Error::malformed("a direct page has no object to insert before"))?;
        let target_dict = self
            .get_object(target_id)?
            .as_dict()
            .cloned()
            .ok_or_else(|| Error::malformed("the page object is not a dictionary"))?;
        let Some(Object::Reference(parent_id)) = target_dict.get(b"Parent") else {
            return Err(Error::malformed("the page has no indirect /Parent"));
        };
        let content = content.into();
        let mut content_dict = Dictionary::new();
        content_dict.insert("Length", Object::Integer(content.len() as i64));
        let content_id = self.try_add_object(Object::Stream(Stream::new(content_dict, content)))?;
        let mut page = Dictionary::new();
        page.insert("Type", Object::Name(b"Page".to_vec()));
        page.insert("Parent", Object::Reference(*parent_id));
        page.insert("Contents", Object::Reference(content_id));
        if let Some(rect) = target.media_box {
            page.insert(
                "MediaBox",
                Object::Array(vec![
                    Object::Real(rect.x0),
                    Object::Real(rect.y0),
                    Object::Real(rect.x1),
                    Object::Real(rect.y1),
                ]),
            );
        }
        if let Some(resources) = target.resources.clone() {
            page.insert("Resources", Object::Dictionary(resources));
        }
        let page_id = self.try_add_object(Object::Dictionary(page))?;
        let mut node_id = *parent_id;
        for depth in 0..64 {
            let mut node = self
                .get_object(node_id)?
                .as_dict()
                .cloned()
                .ok_or_else(|| Error::malformed("a page tree node is not a dictionary"))?;
            if depth == 0 {
                let mut kids = match node.get(b"Kids") {
                    Some(Object::Array(items)) => items.clone(),
                    Some(kids) => match self.resolve(Some(kids))?.unwrap_or(Object::Null) {
                        Object::Array(items) => items,
                        _ => return Err(Error::malformed("/Kids must be an array")),
                    },
                    None => return Err(Error::malformed("the page parent has no /Kids")),
                };
                let position = kids
                    .iter()
                    .position(|kid| {
                        kid.as_reference().map(|id| id.number) == Some(target_id.number)
                    })
                    .ok_or_else(|| {
                        Error::malformed("the page is not listed in its parent's /Kids")
                    })?;
                kids.insert(position, Object::Reference(page_id));
                node.insert("Kids", Object::Array(kids));
            }
            if let Some(count) = node.get(b"Count").cloned()
                && let Some(Object::Integer(count)) = self.resolve(Some(&count))?
            {
                node.insert("Count", Object::Integer(count + 1));
            }
            let parent = node.get(b"Parent").cloned();
            self.set_object(node_id, Object::Dictionary(node));
            if let Some(Object::Reference(next)) = parent {
                node_id = next;
            } else {
                return Ok(page_id);
            }
        }
        Err(Error::TooMany {
            what: "page tree depth while inserting a page",
            limit: 64,
        })
    }

    /// Set or clear `/AcroForm /NeedAppearances` (§12.7.2).
    pub fn set_form_need_appearances(&mut self, value: bool) -> Result<()> {
        let root_id = match self.base().trailer().get(b"Root") {
            Some(Object::Reference(id)) => *id,
            _ => return Err(Error::malformed("/Root must be an indirect object")),
        };
        let catalog = self.get_object(root_id)?;
        let acro_id = match catalog.as_dict().and_then(|dict| dict.get(b"AcroForm")) {
            Some(Object::Reference(id)) => *id,
            _ => {
                return Err(Error::malformed(
                    "the catalog's /AcroForm must be an indirect reference to fill a form",
                ));
            }
        };
        let mut acro = self
            .get_object(acro_id)?
            .as_dict()
            .cloned()
            .ok_or_else(|| Error::malformed("/AcroForm is not a dictionary"))?;
        acro.insert("NeedAppearances", Object::Boolean(value));
        self.set_object(acro_id, Object::Dictionary(acro));
        Ok(())
    }

    /// Set the catalog's `/Lang` entry (§14.9.2) through the incremental overlay.
    ///
    /// The language string is capped at the reader's text limit; an over-long
    /// value is refused before the catalog changes.
    pub fn set_document_language(&mut self, language: &str) -> Result<()> {
        crate::caps::check_text(language)?;
        let root_id = match self.base().trailer().get(b"Root") {
            Some(Object::Reference(id)) => *id,
            _ => return Err(Error::malformed("/Root must be an indirect object")),
        };
        let mut catalog = self
            .get_object(root_id)?
            .as_dict()
            .cloned()
            .ok_or_else(|| Error::malformed("the catalog is not a dictionary"))?;
        let mut string = PdfString::literal(Vec::new());
        string.set_text_value(language);
        catalog.insert("Lang", Object::String(string));
        self.set_object(root_id, Object::Dictionary(catalog));
        Ok(())
    }

    /// Set a page's `/UserUnit` (§7.7.3.4) through the incremental overlay.
    ///
    /// The value must be finite and positive; a direct page (no object id) or
    /// an out-of-range index is refused.
    pub fn set_page_user_unit(&mut self, index: usize, unit: f64) -> Result<()> {
        if !unit.is_finite() || unit <= 0.0 {
            return Err(Error::malformed("/UserUnit must be positive"));
        }
        let page = self.page(index)?;
        let id = page
            .id
            .ok_or_else(|| Error::malformed("a direct page has no object to edit"))?;
        let mut dict = self
            .get_object(id)?
            .as_dict()
            .cloned()
            .ok_or_else(|| Error::malformed("the page object is not a dictionary"))?;
        dict.insert("UserUnit", Object::Real(unit));
        self.set_object(id, Object::Dictionary(dict));
        Ok(())
    }

    /// Reorder a page within its parent's `/Kids` array.
    ///
    /// `from` and `to` are zero-based page indexes; both pages must share the
    /// same indirect parent. An unchanged index is a no-op.
    pub fn move_page(&mut self, from: usize, to: usize) -> Result<()> {
        let count = self.page_count()?;
        if from >= count || to >= count {
            return Err(Error::malformed("page index is past the last page"));
        }
        if from == to {
            return Ok(());
        }
        let source = self.page(from)?;
        let source_id = source
            .id
            .ok_or_else(|| Error::malformed("a direct page has no object to move"))?;
        let destination = self.page(to)?;
        let destination_id = destination
            .id
            .ok_or_else(|| Error::malformed("a direct page has no object to move"))?;
        let source_dict = self
            .get_object(source_id)?
            .as_dict()
            .cloned()
            .ok_or_else(|| Error::malformed("the page object is not a dictionary"))?;
        let destination_dict = self
            .get_object(destination_id)?
            .as_dict()
            .cloned()
            .ok_or_else(|| Error::malformed("the page object is not a dictionary"))?;
        let (Some(Object::Reference(source_parent)), Some(Object::Reference(dest_parent))) = (
            source_dict.get(b"Parent").cloned(),
            destination_dict.get(b"Parent").cloned(),
        ) else {
            return Err(Error::malformed("both pages must have an indirect /Parent"));
        };
        if source_parent != dest_parent {
            return Err(Error::malformed(
                "move_page requires both pages to share a parent",
            ));
        }
        let mut parent = self
            .get_object(source_parent)?
            .as_dict()
            .cloned()
            .ok_or_else(|| Error::malformed("the page parent is not a dictionary"))?;
        let mut kids = match parent.get(b"Kids") {
            Some(Object::Array(items)) => items.clone(),
            Some(kids) => match self.resolve(Some(kids))?.unwrap_or(Object::Null) {
                Object::Array(items) => items,
                _ => return Err(Error::malformed("/Kids must be an array")),
            },
            None => return Err(Error::malformed("the page parent has no /Kids")),
        };
        let position = kids
            .iter()
            .position(|kid| kid.as_reference().map(|id| id.number) == Some(source_id.number))
            .ok_or_else(|| Error::malformed("the page is not listed in its parent's /Kids"))?;
        let destination_position = kids
            .iter()
            .position(|kid| kid.as_reference().map(|id| id.number) == Some(destination_id.number))
            .ok_or_else(|| Error::malformed("the destination page is not listed in /Kids"))?;
        kids.remove(position);
        kids.insert(destination_position, Object::Reference(source_id));
        parent.insert("Kids", Object::Array(kids));
        self.set_object(source_parent, Object::Dictionary(parent));
        Ok(())
    }

    /// Insert a shallow copy of page `index` immediately after it and return the
    /// new page's object id.
    pub fn duplicate_page(&mut self, index: usize) -> Result<ObjectId> {
        let count = self.page_count()?;
        if index >= count {
            return Err(Error::malformed("page index is past the last page"));
        }
        let limit = self.base().page_limit();
        if count + 1 > limit {
            return Err(Error::TooMany {
                what: "the page tree",
                limit,
            });
        }
        let target = self.page(index)?;
        let target_id = target
            .id
            .ok_or_else(|| Error::malformed("a direct page has no object to duplicate"))?;
        let dict = self
            .get_object(target_id)?
            .as_dict()
            .cloned()
            .ok_or_else(|| Error::malformed("the page object is not a dictionary"))?;
        let Some(Object::Reference(parent_id)) = dict.get(b"Parent").cloned() else {
            return Err(Error::malformed("the page has no indirect /Parent"));
        };
        let page_id = self.try_add_object(Object::Dictionary(dict))?;
        let mut node_id = parent_id;
        for depth in 0..64 {
            let mut node = self
                .get_object(node_id)?
                .as_dict()
                .cloned()
                .ok_or_else(|| Error::malformed("a page tree node is not a dictionary"))?;
            if depth == 0 {
                let mut kids = match node.get(b"Kids") {
                    Some(Object::Array(items)) => items.clone(),
                    Some(kids) => match self.resolve(Some(kids))?.unwrap_or(Object::Null) {
                        Object::Array(items) => items,
                        _ => return Err(Error::malformed("/Kids must be an array")),
                    },
                    None => return Err(Error::malformed("the page parent has no /Kids")),
                };
                let position = kids
                    .iter()
                    .position(|kid| {
                        kid.as_reference().map(|id| id.number) == Some(target_id.number)
                    })
                    .ok_or_else(|| {
                        Error::malformed("the page is not listed in its parent's /Kids")
                    })?;
                kids.insert(position + 1, Object::Reference(page_id));
                node.insert("Kids", Object::Array(kids));
            }
            if let Some(count) = node.get(b"Count").cloned()
                && let Some(Object::Integer(count)) = self.resolve(Some(&count))?
            {
                node.insert("Count", Object::Integer(count + 1));
            }
            let parent = node.get(b"Parent").cloned();
            self.set_object(node_id, Object::Dictionary(node));
            if let Some(Object::Reference(next)) = parent {
                node_id = next;
            } else {
                return Ok(page_id);
            }
        }
        Err(Error::TooMany {
            what: "page tree depth while duplicating a page",
            limit: 64,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::MutableDocument;
    use crate::Object;
    use crate::document::Document;

    fn opened() -> Document {
        Document::open(include_bytes!("../tests/fixtures/text.pdf")).expect("open")
    }

    fn opened_form() -> Document {
        Document::open(include_bytes!("../tests/fixtures/forms-fill.pdf")).expect("open")
    }

    #[test]
    fn insert_page_places_content_at_the_requested_index() {
        let mut edit = MutableDocument::new(opened());
        edit.insert_page(0, b"0 0 1 rg 10 10 50 50 re f")
            .expect("insert");
        assert_eq!(edit.page_count().expect("count"), 2);
        let saved = edit.save_incremental().expect("save");
        let reopened = Document::open(&saved[..]).expect("reopen");
        assert_eq!(reopened.page_count().expect("count"), 2);
        assert!(
            !reopened
                .extract_text(&reopened.page(0).expect("page"))
                .expect("text")
                .contains("Hello, PDF 2.0")
        );
        assert!(
            reopened
                .extract_text(&reopened.page(1).expect("page"))
                .expect("text")
                .contains("Hello, PDF 2.0")
        );
        assert!(edit.insert_page(9, b"").is_err());
    }

    #[test]
    fn form_need_appearances_round_trips() {
        let mut edit = MutableDocument::new(opened_form());
        edit.set_form_need_appearances(true).expect("set flag");
        let saved = edit.save_incremental().expect("save");
        let reopened = Document::open(&saved[..]).expect("reopen");
        let catalog = reopened.catalog().expect("catalog");
        let acro_id = catalog
            .as_dict()
            .and_then(|dict| dict.get(b"AcroForm"))
            .and_then(Object::as_reference)
            .expect("/AcroForm");
        let acro = reopened.get_object(acro_id).expect("acroform");
        assert_eq!(
            acro.as_dict().and_then(|dict| dict.get(b"NeedAppearances")),
            Some(&Object::Boolean(true))
        );
        assert!(
            MutableDocument::new(opened())
                .set_form_need_appearances(true)
                .is_err()
        );
    }

    #[test]
    fn document_language_round_trips() {
        let mut edit = MutableDocument::new(opened());
        edit.set_document_language("de-DE").expect("set language");
        let saved = edit.save_incremental().expect("save");
        let reopened = Document::open(&saved[..]).expect("reopen");
        let catalog = reopened.catalog().expect("catalog");
        let Some(Object::String(text)) = catalog.as_dict().and_then(|dict| dict.get(b"Lang"))
        else {
            panic!("catalog /Lang missing");
        };
        assert_eq!(text.text_value(), "de-DE");
    }

    #[test]
    fn page_user_unit_round_trips_and_refuses_non_positive_values() {
        let mut edit = MutableDocument::new(opened());
        assert!(edit.set_page_user_unit(0, 0.0).is_err());
        assert!(edit.set_page_user_unit(0, f64::NAN).is_err());
        edit.set_page_user_unit(0, 2.5).expect("set user unit");
        let saved = edit.save_incremental().expect("save");
        let reopened = Document::open(&saved[..]).expect("reopen");
        let page = reopened.page(0).expect("page");
        assert_eq!(reopened.page_user_unit(&page).expect("unit"), 2.5);
    }
}
