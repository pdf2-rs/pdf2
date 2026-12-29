//! New-document authoring on [`DocumentBuilder`]: the trailer `/Info`
//! dictionary, catalog viewer preferences, page mode, page layout, page
//! labels, outlines and page geometry (§12.2, §12.3.3, §12.4.2, §14.3.3).

use alloc::vec::Vec;

use crate::OutlineEntry;
use crate::document::DEFAULT_PAGE_LIMIT;
use crate::error::{Error, Result};
use crate::info::DocumentInfo;
use crate::labels::PageLabelRange;
use crate::object::{Dictionary, Object, ObjectId};
use crate::outline_author::{ActionOutlineEntry, OutlinePage, action_entries, build_outline_tree};
use crate::outline_entry::{ActionStepOutlineEntry, OutlineEntryLike};
use crate::page::Rect;
use crate::viewer::ViewerPreferences;

use super::DocumentBuilder;

mod additional_actions;
mod annotations;
mod attachments;
mod collection;
mod destinations;
mod extensions;
mod form_default_resources;
mod mark_info;
mod output_intents;
mod page_group;
mod page_identity;
mod page_metadata;
mod page_presentation;
mod page_thumbnail;
mod page_viewport;
mod pdf2;
mod transition_effect;
mod viewer_boundary;

impl DocumentBuilder {
    /// Author the trailer's `/Info` dictionary (§14.3.3).
    ///
    /// Only present fields are written, encoded as text strings capped at the
    /// reader's text limit; `/CreationDate` and `/ModDate` are validated with
    /// [`PdfDate::parse`](crate::PdfDate::parse). Calling it again replaces
    /// the dictionary in place. [`DocumentBuilder::save`] carries the `/Info`
    /// reference in the cross-reference stream dictionary (the PDF 2.0
    /// trailer) and keeps the dictionary encrypted with the other non-stream
    /// objects when [`DocumentBuilder::encrypt`] is active.
    pub fn set_info_fields(&mut self, info: &DocumentInfo) -> Result<()> {
        let dict = crate::info::dictionary(info)?;
        if let Some(number) = self.info {
            self.objects.insert(number, Object::Dictionary(dict));
        } else {
            let number = self.add_object(Object::Dictionary(dict));
            self.info = Some(number);
        }
        Ok(())
    }

    /// Write the catalog's `/ViewerPreferences` dictionary (§12.2).
    ///
    /// Writes the modeled flags and name modes, omitting false flags and
    /// absent/`None` name modes; an empty result removes the entry. Empty or
    /// over-long name modes (`NonFullScreenPageMode`, `Duplex`) are refused
    /// before the catalog changes.
    pub fn set_viewer_preferences(&mut self, preferences: &ViewerPreferences) -> Result<()> {
        let mut dict = Dictionary::new();
        crate::viewer::write_into(&mut dict, preferences)?;
        let catalog = self.catalog_dictionary_mut()?;
        if dict.entries().is_empty() {
            catalog.remove(b"ViewerPreferences");
        } else {
            catalog.insert("ViewerPreferences", Object::Dictionary(dict));
        }
        Ok(())
    }

    /// Write the print-related `/ViewerPreferences` entries (§12.2), preserving
    /// any other entries already in the dictionary.
    pub fn set_viewer_print_preferences(
        &mut self,
        preferences: &crate::viewer_print::ViewerPrintPreferences,
    ) -> Result<()> {
        let mut dict = match self.catalog_dictionary_mut()?.get(b"ViewerPreferences") {
            Some(Object::Dictionary(dict)) => dict.clone(),
            _ => Dictionary::new(),
        };
        crate::viewer_print::write_into(&mut dict, preferences)?;
        let catalog = self.catalog_dictionary_mut()?;
        if dict.entries().is_empty() {
            catalog.remove(b"ViewerPreferences");
        } else {
            catalog.insert("ViewerPreferences", Object::Dictionary(dict));
        }
        Ok(())
    }

    /// Replace the catalog's `/PageLabels` number tree (§12.4.2).
    ///
    /// Ranges must be non-empty, start within the pages added so far with
    /// unique start indices, use one of the five label styles (`D`, `R`, `r`,
    /// `A`, `a`) when present, start at a positive `/St` and keep any prefix
    /// within the text limit. The tree is written as one `/Nums` array sorted
    /// by start. A refusal leaves the previous labels unchanged.
    pub fn set_page_labels(&mut self, ranges: &[PageLabelRange]) -> Result<()> {
        let pages = self.page_object_ids()?.len();
        let tree = crate::page_label_write::page_labels_tree(pages, ranges)?;
        self.catalog_dictionary_mut()?
            .insert("PageLabels", Object::Dictionary(tree));
        Ok(())
    }

    /// Remove the catalog's `/PageLabels` number tree (§12.4.2), if present.
    pub fn clear_page_labels(&mut self) -> Result<()> {
        self.catalog_dictionary_mut()?.remove(b"PageLabels");
        Ok(())
    }

    /// Set or clear the catalog's `/Version` name (§7.7.2, Table 29).
    ///
    /// `version` must be `1.0`–`1.7` or `2.0`; `None` removes the entry. An
    /// invalid name is refused before the catalog changes.
    pub fn set_catalog_version(&mut self, version: Option<&str>) -> Result<()> {
        if let Some(value) = version {
            crate::viewer::validate_catalog_version(value)?;
        }
        let catalog = self.catalog_dictionary_mut()?;
        match version {
            Some(value) => {
                catalog.insert("Version", Object::name(value));
            }
            None => {
                catalog.remove(b"Version");
            }
        }
        Ok(())
    }

    /// Remove the catalog's `/Version` entry.
    pub fn clear_catalog_version(&mut self) -> Result<()> {
        self.set_catalog_version(None)
    }

    /// Set or clear the catalog's `/PageMode` entry (§12.2).
    ///
    /// `mode` is written as a name and must be one of `UseNone`, `UseOutlines`,
    /// `UseThumbs`, `FullScreen`, `UseOC` or `UseAttachments`; `None` removes
    /// the entry. An unknown value is refused before the catalog changes.
    pub fn set_document_page_mode(&mut self, mode: Option<&str>) -> Result<()> {
        if let Some(value) = mode
            && !matches!(
                value,
                "UseNone" | "UseOutlines" | "UseThumbs" | "FullScreen" | "UseOC" | "UseAttachments"
            )
        {
            return Err(Error::malformed("unknown /PageMode value"));
        }
        let catalog = self.catalog_dictionary_mut()?;
        match mode {
            Some(value) => catalog.insert("PageMode", Object::name(value)),
            None => catalog.remove(b"PageMode"),
        };
        Ok(())
    }

    /// Set or clear the catalog's `/PageLayout` entry (§12.2).
    ///
    /// `layout` is written as a name and must be one of `SinglePage`,
    /// `OneColumn`, `TwoColumnLeft`, `TwoColumnRight`, `TwoPageLeft` or
    /// `TwoPageRight`; `None` removes the entry. An unknown value is refused
    /// before the catalog changes.
    pub fn set_document_page_layout(&mut self, layout: Option<&str>) -> Result<()> {
        if let Some(value) = layout
            && !matches!(
                value,
                "SinglePage"
                    | "OneColumn"
                    | "TwoColumnLeft"
                    | "TwoColumnRight"
                    | "TwoPageLeft"
                    | "TwoPageRight"
            )
        {
            return Err(Error::malformed("unknown /PageLayout value"));
        }
        let catalog = self.catalog_dictionary_mut()?;
        match layout {
            Some(value) => catalog.insert("PageLayout", Object::name(value)),
            None => catalog.remove(b"PageLayout"),
        };
        Ok(())
    }

    /// Set a page's clockwise `/Rotate` value, normalised into `0..360`.
    ///
    /// `index` is the zero-based page index among the pages added so far and
    /// `degrees` must be a multiple of 90; an out-of-range index or other
    /// value is refused before the page changes.
    pub fn set_page_rotation(&mut self, index: usize, degrees: i64) -> Result<()> {
        if degrees % 90 != 0 {
            return Err(Error::malformed("/Rotate must be a multiple of 90"));
        }
        let page = self.page_dictionary_mut(index)?;
        page.insert("Rotate", Object::Integer(degrees.rem_euclid(360)));
        Ok(())
    }

    /// Set a page's `/MediaBox` to `rect` (§7.7.3.3).
    ///
    /// `index` is the zero-based page index among the pages added so far;
    /// coordinates are normalised through [`Rect::new`] and must be finite.
    /// An out-of-range index or non-finite coordinate is refused before the
    /// page changes.
    pub fn set_page_media_box(&mut self, index: usize, rect: Rect) -> Result<()> {
        self.write_page_box(index, "MediaBox", rect)
    }

    /// Set a page's `/CropBox` to `rect` (§7.7.3.3), validating like
    /// [`DocumentBuilder::set_page_media_box`].
    pub fn set_page_crop_box(&mut self, index: usize, rect: Rect) -> Result<()> {
        self.write_page_box(index, "CropBox", rect)
    }

    /// Set a page's `/TrimBox` to `rect` (§7.7.3.3), validating like
    /// [`DocumentBuilder::set_page_media_box`].
    pub fn set_page_trim_box(&mut self, index: usize, rect: Rect) -> Result<()> {
        self.write_page_box(index, "TrimBox", rect)
    }

    /// Set a page's `/BleedBox` to `rect` (§7.7.3.3), validating like
    /// [`DocumentBuilder::set_page_media_box`].
    pub fn set_page_bleed_box(&mut self, index: usize, rect: Rect) -> Result<()> {
        self.write_page_box(index, "BleedBox", rect)
    }

    /// Set a page's `/ArtBox` to `rect` (§7.7.3.3), validating like
    /// [`DocumentBuilder::set_page_media_box`].
    pub fn set_page_art_box(&mut self, index: usize, rect: Rect) -> Result<()> {
        self.write_page_box(index, "ArtBox", rect)
    }

    /// Replace the catalog's `/Outlines` tree (§12.3.3).
    ///
    /// Each entry becomes an outline item with `/Title`, `/Parent`, `/Prev`,
    /// `/Next`, `/F` and, when present, `/First`, `/Last`, `/Count` (negative
    /// for a closed subtree) and an explicit `/Dest` array naming the page
    /// object that [`DocumentBuilder::add_page`] generated for the
    /// destination's zero-based page index. An empty slice removes `/Outlines`.
    ///
    /// Out-of-range page indices, empty titles, titles past the text cap,
    /// non-finite view values, trees deeper than the reader accepts and trees
    /// past the node cap are refused before the builder changes.
    pub fn set_outlines(&mut self, entries: &[OutlineEntry]) -> Result<()> {
        let converted = action_entries(entries);
        self.set_outlines_with_actions(&converted)
    }

    /// Replace the catalog's `/Outlines` tree, allowing `/A` actions on items
    /// (§12.3.3, §12.6).
    ///
    /// Like [`DocumentBuilder::set_outlines`], but each entry may carry an
    /// [`Action`](crate::Action) instead of a destination. An entry giving
    /// both is refused, as are an invalid action, an action page out of range,
    /// an undeclared optional-content group and every constraint of
    /// [`DocumentBuilder::set_outlines`].
    pub fn set_outlines_with_actions(&mut self, entries: &[ActionOutlineEntry]) -> Result<()> {
        self.write_outline_entries(entries)
    }

    /// Replace the catalog's `/Outlines` tree, allowing `/A` actions with
    /// `/Next` chains on items (§12.3.3, §12.6.2).
    ///
    /// Like [`DocumentBuilder::set_outlines_with_actions`], but each entry's
    /// action is an [`ActionStep`](crate::ActionStep) whose `/Next` follow-ups
    /// are serialized as one dictionary or an array. An entry giving both a
    /// destination and an action, and an invalid action, page, optional-content
    /// group or chain, are refused before the builder changes.
    pub fn set_outlines_with_action_steps(
        &mut self,
        entries: &[ActionStepOutlineEntry],
    ) -> Result<()> {
        self.write_outline_entries(entries)
    }

    fn write_outline_entries<T: OutlineEntryLike>(&mut self, entries: &[T]) -> Result<()> {
        if entries.is_empty() {
            self.catalog_dictionary_mut()?.remove(b"Outlines");
            self.remove_outline_objects();
            return Ok(());
        }
        let count = self.page_object_ids()?.len();
        let mut pages = Vec::with_capacity(count);
        for index in 0..count {
            let target = additional_actions::page_target(self, index)?;
            pages.push(OutlinePage {
                id: Some(target.id),
                media_box: target.media_box,
            });
        }
        let base = self.next_number;
        let tree = build_outline_tree(entries, &pages, &[], base, DEFAULT_PAGE_LIMIT, true)?;
        self.remove_outline_objects();
        let mut owned = Vec::with_capacity(tree.nodes.len() + 1);
        self.objects
            .insert(tree.root_id.number, Object::Dictionary(tree.root));
        owned.push(tree.root_id.number);
        for (id, dict) in tree.nodes {
            self.objects.insert(id.number, Object::Dictionary(dict));
            owned.push(id.number);
        }
        self.next_number = tree.root_id.number + 1 + owned.len() as u32;
        self.outline_objects = owned;
        self.catalog_dictionary_mut()?
            .insert("Outlines", Object::reference(tree.root_id));
        Ok(())
    }

    fn catalog_dictionary_mut(&mut self) -> Result<&mut Dictionary> {
        let catalog = self.catalog;
        match self.objects.get_mut(&catalog) {
            Some(Object::Dictionary(dict)) => Ok(dict),
            _ => Err(Error::malformed("the catalog object is not a dictionary")),
        }
    }

    fn page_dictionary_mut(&mut self, index: usize) -> Result<&mut Dictionary> {
        let id = self
            .page_object_ids()?
            .get(index)
            .copied()
            .ok_or_else(|| Error::malformed("page index is past the last page"))?;
        match self.objects.get_mut(&id.number) {
            Some(Object::Dictionary(dict)) => Ok(dict),
            _ => Err(Error::malformed("the page object is not a dictionary")),
        }
    }

    fn write_page_box(&mut self, index: usize, key: &str, rect: Rect) -> Result<()> {
        let rect = Rect::new(rect.x0, rect.y0, rect.x1, rect.y1);
        if !rect.x0.is_finite()
            || !rect.y0.is_finite()
            || !rect.x1.is_finite()
            || !rect.y1.is_finite()
            || !rect.width().is_finite()
            || !rect.height().is_finite()
        {
            return Err(Error::malformed(
                "a page box must have finite coordinates and extents",
            ));
        }
        let page = self.page_dictionary_mut(index)?;
        let values = [rect.x0, rect.y0, rect.x1, rect.y1]
            .into_iter()
            .map(Object::Real)
            .collect();
        page.insert(key, Object::Array(values));
        Ok(())
    }

    fn page_object_ids(&self) -> Result<Vec<ObjectId>> {
        let Some(Object::Dictionary(pages)) = self.objects.get(&self.pages) else {
            return Err(Error::malformed("the page tree root is not a dictionary"));
        };
        let Some(Object::Array(kids)) = pages.get(b"Kids") else {
            return Ok(Vec::new());
        };
        let mut ids = Vec::with_capacity(kids.len());
        for kid in kids {
            match kid {
                Object::Reference(id) => ids.push(*id),
                _ => {
                    return Err(Error::malformed(
                        "a page tree kid is not an indirect object",
                    ));
                }
            }
        }
        Ok(ids)
    }

    fn remove_outline_objects(&mut self) {
        for number in self.outline_objects.drain(..) {
            self.objects.remove(&number);
        }
    }
}
