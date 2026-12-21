//! New-document authoring on [`DocumentBuilder`]: the trailer `/Info`
//! dictionary, catalog viewer preferences, page labels and outlines
//! (§12.2, §12.3.3, §12.4.2, §14.3.3).

use alloc::vec::Vec;

use crate::OutlineEntry;
use crate::document::DEFAULT_PAGE_LIMIT;
use crate::error::{Error, Result};
use crate::info::DocumentInfo;
use crate::labels::PageLabelRange;
use crate::object::{Dictionary, Object, ObjectId};
use crate::outline_author::build_outline_tree;
use crate::viewer::ViewerPreferences;

use super::DocumentBuilder;

impl DocumentBuilder {
    /// Author the trailer's `/Info` dictionary (§14.3.3).
    ///
    /// Only present fields are written, encoded as text strings;
    /// `/CreationDate` and `/ModDate` are validated with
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
        if entries.is_empty() {
            self.catalog_dictionary_mut()?.remove(b"Outlines");
            self.remove_outline_objects();
            return Ok(());
        }
        let page_ids: Vec<Option<ObjectId>> =
            self.page_object_ids()?.into_iter().map(Some).collect();
        let base = self.next_number;
        let tree = build_outline_tree(entries, &page_ids, base, DEFAULT_PAGE_LIMIT, true)?;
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
