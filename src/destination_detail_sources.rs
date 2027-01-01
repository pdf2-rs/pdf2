//! Outline, link and remote `/GoToR` destination view details (§12.3.2.2).

use alloc::collections::BTreeSet;
use alloc::vec::Vec;

use crate::action::Action;
use crate::destination_detail::{
    DestinationDetail, OutlineDestinationDetail, RemoteDestinationDetail,
};
use crate::document::Document;
use crate::error::{Error, Result};
use crate::navigate::{MAX_OUTLINE_DEPTH, MAX_OUTLINE_NODES, rect_from_array};
use crate::object::{Dictionary, Object, ObjectId};
use crate::page::{Page, Rect};

impl Document {
    /// Every outline item's destination detail in the outline tree's shape.
    ///
    /// The returned tree matches [`Document::outlines`] item for item; an
    /// empty `Vec` when the document has no outlines. Malformed or cyclic
    /// outline trees and malformed destination views are refused.
    pub fn outline_destinations_detail(&self) -> Result<Vec<OutlineDestinationDetail>> {
        let Some(outlines) = self.catalog_entry(b"Outlines")? else {
            return Ok(Vec::new());
        };
        let root = self
            .resolve_shallow(Some(&outlines))?
            .unwrap_or(Object::Null);
        if matches!(root, Object::Null) {
            return Ok(Vec::new());
        }
        let Object::Dictionary(dict) = root else {
            return Err(Error::malformed("catalog /Outlines is not a dictionary"));
        };
        let mut nodes = 0;
        self.outline_detail_children(&dict, 0, &mut nodes)
    }

    /// The local destinations of every link annotation, in document order.
    ///
    /// Includes links whose `/A` is a `/GoTo` action and links carrying an
    /// older `/Dest` destination array; `/GoToR` links are reported by
    /// [`Document::link_remote_destinations_detail`].
    pub fn link_destinations_detail(&self) -> Result<Vec<(usize, DestinationDetail)>> {
        self.with_pages(|pages| {
            let mut links = Vec::with_capacity(pages.len());
            for (index, page) in pages.iter().enumerate() {
                crate::annotation_cap::extend_indexed(
                    &mut links,
                    index,
                    self.link_destinations_detail_on(page)?,
                )?;
            }
            Ok(links)
        })?
    }

    /// One page's local link destination details, in `/Annots` order.
    pub fn link_destinations_detail_on(&self, page: &Page) -> Result<Vec<DestinationDetail>> {
        let mut out = Vec::new();
        for dict in self.link_dictionaries_on(page)? {
            if let Some(detail) = self.link_annotation_destination(&dict)? {
                out.push(detail);
            }
        }
        Ok(out)
    }

    /// The remote `/GoToR` destinations of every link annotation, in document order.
    pub fn link_remote_destinations_detail(&self) -> Result<Vec<(usize, RemoteDestinationDetail)>> {
        self.with_pages(|pages| {
            let mut links = Vec::with_capacity(pages.len());
            for (index, page) in pages.iter().enumerate() {
                crate::annotation_cap::extend_indexed(
                    &mut links,
                    index,
                    self.link_remote_destinations_detail_on(page)?,
                )?;
            }
            Ok(links)
        })?
    }

    /// One page's remote `/GoToR` link destinations, in `/Annots` order.
    pub fn link_remote_destinations_detail_on(
        &self,
        page: &Page,
    ) -> Result<Vec<RemoteDestinationDetail>> {
        let mut out = Vec::new();
        for dict in self.link_dictionaries_on(page)? {
            if let Some(detail) = self.link_annotation_remote_destination(&dict)? {
                out.push(detail);
            }
        }
        Ok(out)
    }

    /// The catalog's `/OpenAction` destination detail, when it is a local
    /// destination array, named destination, or `/GoTo` action.
    pub fn open_action_destination_detail(&self) -> Result<Option<DestinationDetail>> {
        let Some(open) = self.catalog_entry(b"OpenAction")? else {
            return Ok(None);
        };
        let owned;
        let open = match &open {
            Object::Reference(_) => {
                let Some(resolved) = self.resolve_shallow(Some(&open))? else {
                    return Ok(None);
                };
                owned = resolved;
                &owned
            }
            other => other,
        };
        match open {
            Object::Null => Ok(None),
            Object::Array(_) | Object::Name(_) => Ok(Some(self.resolve_destination_detail(open)?)),
            Object::String(name) => {
                let destination = Object::Name(crate::caps::text(name)?.into_bytes());
                Ok(Some(self.resolve_destination_detail(&destination)?))
            }
            Object::Dictionary(dict) => {
                if !matches!(self.action_detail(Some(open))?, Action::GoTo(_)) {
                    return Ok(None);
                }
                match dict.get(b"D") {
                    Some(dest) => Ok(Some(self.resolve_destination_detail(dest)?)),
                    None => Ok(None),
                }
            }
            _ => Err(Error::malformed("/OpenAction is not a destination")),
        }
    }

    /// The catalog's `/OpenAction` remote `/GoToR` destination detail, when its
    /// action is a `/GoToR`.
    pub fn open_action_remote_destination_detail(&self) -> Result<Option<RemoteDestinationDetail>> {
        let Some(open) = self.catalog_entry(b"OpenAction")? else {
            return Ok(None);
        };
        let owned;
        let open = match &open {
            Object::Reference(_) => {
                let Some(resolved) = self.resolve_shallow(Some(&open))? else {
                    return Ok(None);
                };
                owned = resolved;
                &owned
            }
            other => other,
        };
        let Some(dict) = open.as_dict() else {
            return Ok(None);
        };
        let Action::GoToR { destination, .. } = self.action_detail(Some(open))? else {
            return Ok(None);
        };
        let view = self.remote_destination_view(dict.get(b"D"))?;
        Ok(Some(RemoteDestinationDetail { destination, view }))
    }

    /// Clone one catalog entry, borrowing the catalog object rather than
    /// cloning the whole dictionary.
    ///
    /// Refuses a missing or non-reference trailer `/Root` and a catalog that is
    /// not a dictionary with the same errors as [`Document::catalog_dict`].
    fn catalog_entry(&self, key: &[u8]) -> Result<Option<Object>> {
        let root = match self.trailer().get(b"Root") {
            Some(Object::Reference(id)) => *id,
            _ => {
                return Err(Error::Malformed {
                    what: "trailer /Root must be an indirect reference",
                    offset: None,
                });
            }
        };
        self.with_object(root, |object| {
            let Some(dict) = object.as_dict() else {
                return Err(Error::Malformed {
                    what: "catalog /Root is not a dictionary",
                    offset: None,
                });
            };
            Ok(dict.get(key).cloned())
        })
    }

    fn outline_detail_children(
        &self,
        dict: &Dictionary,
        depth: usize,
        nodes: &mut usize,
    ) -> Result<Vec<OutlineDestinationDetail>> {
        if depth > MAX_OUTLINE_DEPTH {
            return Err(Error::malformed("the outline tree is nested too deeply"));
        }
        let Some(first) = dict.get(b"First") else {
            return Ok(Vec::new());
        };
        let mut items = Vec::new();
        let mut seen = BTreeSet::new();
        if let Object::Reference(id) = first {
            seen.insert(*id);
        }
        let mut current = self.resolve_shallow(Some(first))?;
        let mut visited = 0;
        while let Some(object) = current.take() {
            visited += 1;
            if visited > self.page_limit() {
                return Err(Error::TooMany {
                    what: "the outline tree",
                    limit: self.page_limit(),
                });
            }
            *nodes += 1;
            if *nodes > MAX_OUTLINE_NODES {
                return Err(Error::TooMany {
                    what: "outline tree nodes",
                    limit: MAX_OUTLINE_NODES,
                });
            }
            let Object::Dictionary(item) = object else {
                return Err(Error::malformed("an outline item is not a dictionary"));
            };
            let next = item.get(b"Next");
            let destination = self.outline_item_destination_detail(&item)?;
            let children = match item.get(b"First") {
                Some(_) => self.outline_detail_children(&item, depth + 1, nodes)?,
                None => Vec::new(),
            };
            items.push(OutlineDestinationDetail {
                destination,
                children,
            });
            current = match next {
                Some(reference) => {
                    if let Object::Reference(id) = reference
                        && !seen.insert(*id)
                    {
                        break;
                    }
                    self.resolve_shallow(Some(reference))?
                }
                None => None,
            };
        }
        Ok(items)
    }

    fn outline_item_destination_detail(
        &self,
        dict: &Dictionary,
    ) -> Result<Option<DestinationDetail>> {
        if let Some(dest) = dict.get(b"Dest") {
            return Ok(Some(self.resolve_destination_detail(dest)?));
        }
        if let Some(action) = dict.get(b"A")
            && let Some(Object::Dictionary(action)) = self.resolve_shallow(Some(action))?
            && let Some(Object::Name(kind)) = self.resolve_shallow(action.get(b"S"))?
            && kind.as_slice() == b"GoTo"
            && let Some(dest) = action.get(b"D")
        {
            return Ok(Some(self.resolve_destination_detail(dest)?));
        }
        Ok(None)
    }

    fn link_dictionaries_on(&self, page: &Page) -> Result<Vec<Dictionary>> {
        let entries = self.annotation_entries(page)?;
        let mut out = Vec::new();
        for entry in &entries {
            if let Some((_, _, dict)) = self.link_dictionary_of(entry)? {
                out.push(dict);
            }
        }
        Ok(out)
    }

    /// Resolve one `/Annots` entry to a `/Link` annotation dictionary, its
    /// object id and its readable rectangle.
    pub(crate) fn link_dictionary_of(
        &self,
        entry: &Object,
    ) -> Result<Option<(Option<ObjectId>, Rect, Dictionary)>> {
        let id = match entry {
            Object::Reference(id) => Some(*id),
            _ => None,
        };
        let Some(Object::Dictionary(dict)) = self.resolve_shallow(Some(entry))? else {
            return Ok(None);
        };
        let subtype = match dict.get(b"Subtype") {
            Some(value) => self.resolve_shallow(Some(value))?.unwrap_or(Object::Null),
            None => return Ok(None),
        };
        if subtype.as_name() != Some(b"Link".as_slice()) {
            return Ok(None);
        }
        let Some(rect) = dict.get(b"Rect") else {
            return Ok(None);
        };
        let rect = rect_from_array(self, rect)?;
        Ok(Some((id, rect, dict)))
    }

    pub(crate) fn link_annotation_destination(
        &self,
        dict: &Dictionary,
    ) -> Result<Option<DestinationDetail>> {
        if let Some(action_entry) = dict.get(b"A") {
            let owned;
            let action = match action_entry {
                Object::Reference(_) => {
                    owned = self
                        .resolve_shallow(Some(action_entry))?
                        .unwrap_or(Object::Null);
                    &owned
                }
                other => other,
            };
            if !matches!(self.action_detail(Some(action))?, Action::GoTo(_)) {
                return Ok(None);
            }
            let Some(action_dict) = action.as_dict() else {
                return Ok(None);
            };
            return match action_dict.get(b"D") {
                Some(dest) => Ok(Some(self.resolve_destination_detail(dest)?)),
                None => Ok(None),
            };
        }
        match dict.get(b"Dest") {
            Some(dest) => Ok(Some(self.resolve_destination_detail(dest)?)),
            None => Ok(None),
        }
    }

    pub(crate) fn link_annotation_remote_destination(
        &self,
        dict: &Dictionary,
    ) -> Result<Option<RemoteDestinationDetail>> {
        let Some(action) = dict.get(b"A") else {
            return Ok(None);
        };
        let owned;
        let action = match action {
            Object::Reference(_) => {
                owned = self.resolve_shallow(Some(action))?.unwrap_or(Object::Null);
                &owned
            }
            other => other,
        };
        let Action::GoToR { destination, .. } = self.action_detail(Some(action))? else {
            return Ok(None);
        };
        let view = match action.as_dict() {
            Some(action) => self.remote_destination_view(action.get(b"D"))?,
            None => None,
        };
        Ok(Some(RemoteDestinationDetail { destination, view }))
    }
}
