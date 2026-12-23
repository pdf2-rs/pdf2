//! Article thread authoring on [`MutableDocument`] (§12.4.3).

use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::vec::Vec;

use crate::article_threads::{ArticleThreadEntry, MAX_THREADS};
use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::named_destination_write::text_string;
use crate::object::{Dictionary, Object, ObjectId};
use crate::page::Rect;

fn validate_rect(rect: Rect) -> Result<Rect> {
    for value in [rect.x0, rect.y0, rect.x1, rect.y1] {
        if !value.is_finite() {
            return Err(Error::malformed("an article bead rectangle must be finite"));
        }
    }
    Ok(Rect::new(rect.x0, rect.y0, rect.x1, rect.y1))
}

fn info_entry(dict: &mut Dictionary, key: &[u8], value: Option<&String>) -> Result<()> {
    if let Some(text) = value
        && !text.is_empty()
    {
        dict.insert(key.to_vec(), text_string(text)?);
    }
    Ok(())
}

impl MutableDocument {
    /// Replace the catalog's article threads and every page's `/B` bead array
    /// (§12.4.3).
    ///
    /// Each thread writes a `/Type /Thread` dictionary with `/F` naming its
    /// first bead and an optional `/I` information dictionary, and each bead
    /// links to its neighbours through `/N` and `/V`. An empty slice removes
    /// `/Threads` and every page `/B`. Empty threads, a missing or direct
    /// bead page, non-finite rectangles, text past the 4096-byte cap and more
    /// than 4096 threads or beads are refused before anything changes.
    pub fn set_article_threads(&mut self, threads: &[ArticleThreadEntry]) -> Result<()> {
        if threads.len() > MAX_THREADS {
            return Err(Error::TooMany {
                what: "article threads",
                limit: MAX_THREADS,
            });
        }
        let mut bead_total = 0usize;
        for thread in threads {
            if thread.beads.is_empty() {
                return Err(Error::malformed(
                    "an article thread needs at least one bead",
                ));
            }
            bead_total += thread.beads.len();
            if bead_total > MAX_THREADS {
                return Err(Error::TooMany {
                    what: "article thread beads",
                    limit: MAX_THREADS,
                });
            }
            for text in [
                thread.title.as_ref(),
                thread.author.as_ref(),
                thread.subject.as_ref(),
                thread.keywords.as_ref(),
            ]
            .into_iter()
            .flatten()
            {
                crate::caps::check_text(text)?;
            }
            for bead in &thread.beads {
                validate_rect(bead.rect)?;
            }
        }
        let pages = self.pages()?;
        let mut page_ids: Vec<Option<ObjectId>> = Vec::with_capacity(pages.len());
        for page in &pages {
            page_ids.push(page.id);
        }
        for thread in threads {
            for bead in &thread.beads {
                let id = page_ids
                    .get(bead.page)
                    .ok_or_else(|| Error::malformed("an article bead is past the last page"))?;
                if id.is_none() {
                    return Err(Error::malformed("a direct page has no object to reference"));
                }
            }
        }
        let root_id = match self.base().trailer().get(b"Root") {
            Some(Object::Reference(id)) => *id,
            _ => return Err(Error::malformed("/Root must be an indirect object")),
        };
        self.atomic(|edit| {
            let mut catalog = edit
                .get_object(root_id)?
                .as_dict()
                .cloned()
                .ok_or_else(|| Error::malformed("the catalog is not a dictionary"))?;
            let mut page_beads: BTreeMap<usize, Vec<Object>> = BTreeMap::new();
            let mut thread_ids: Vec<(ObjectId, Vec<ObjectId>, &ArticleThreadEntry)> =
                Vec::with_capacity(threads.len());
            let mut thread_refs: Vec<Object> = Vec::with_capacity(threads.len());
            for thread in threads {
                let thread_id = edit.try_add_object(Object::Null)?;
                thread_refs.push(Object::Reference(thread_id));
                let mut bead_ids = Vec::with_capacity(thread.beads.len());
                for _ in &thread.beads {
                    bead_ids.push(edit.try_add_object(Object::Null)?);
                }
                for (index, bead) in thread.beads.iter().enumerate() {
                    let page_id = page_ids[bead.page].ok_or_else(|| {
                        Error::malformed("a direct page has no object to reference")
                    })?;
                    let rect = validate_rect(bead.rect)?;
                    let next = bead_ids[(index + 1) % bead_ids.len()];
                    let previous = bead_ids[(index + bead_ids.len() - 1) % bead_ids.len()];
                    let mut dict = Dictionary::new();
                    dict.insert("Type", Object::name("Bead"));
                    dict.insert("T", Object::Reference(thread_id));
                    dict.insert("P", Object::Reference(page_id));
                    dict.insert(
                        "R",
                        Object::Array(alloc::vec![
                            Object::Real(rect.x0),
                            Object::Real(rect.y0),
                            Object::Real(rect.x1),
                            Object::Real(rect.y1),
                        ]),
                    );
                    dict.insert("N", Object::Reference(next));
                    dict.insert("V", Object::Reference(previous));
                    edit.set_object(bead_ids[index], Object::Dictionary(dict));
                    page_beads
                        .entry(bead.page)
                        .or_default()
                        .push(Object::Reference(bead_ids[index]));
                }
                thread_ids.push((thread_id, bead_ids, thread));
            }
            for (thread_id, bead_ids, thread) in thread_ids {
                let mut dict = Dictionary::new();
                dict.insert("Type", Object::name("Thread"));
                dict.insert("F", Object::Reference(bead_ids[0]));
                let mut info = Dictionary::new();
                info_entry(&mut info, b"Title", thread.title.as_ref())?;
                info_entry(&mut info, b"Author", thread.author.as_ref())?;
                info_entry(&mut info, b"Subject", thread.subject.as_ref())?;
                info_entry(&mut info, b"Keywords", thread.keywords.as_ref())?;
                if !info.entries().is_empty() {
                    dict.insert("I", Object::Dictionary(info));
                }
                edit.set_object(thread_id, Object::Dictionary(dict));
            }
            for (index, page_id) in page_ids.iter().enumerate() {
                let Some(page_id) = page_id else {
                    continue;
                };
                let mut page = edit
                    .get_object(*page_id)?
                    .as_dict()
                    .cloned()
                    .ok_or_else(|| Error::malformed("the page object is not a dictionary"))?;
                let beads = page_beads.get(&index);
                if beads.is_none() && !page.contains_key(b"B") {
                    continue;
                }
                match beads {
                    Some(beads) => {
                        page.insert("B", Object::Array(beads.clone()));
                    }
                    None => {
                        page.remove(b"B");
                    }
                }
                edit.set_object(*page_id, Object::Dictionary(page));
            }
            if threads.is_empty() {
                catalog.remove(b"Threads");
            } else {
                catalog.insert("Threads", Object::Array(thread_refs));
            }
            edit.set_object(root_id, Object::Dictionary(catalog));
            Ok(())
        })
    }

    /// Remove the catalog's `/Threads` array and every page's `/B` bead array
    /// (§12.4.3).
    pub fn clear_article_threads(&mut self) -> Result<()> {
        self.set_article_threads(&[])
    }
}
