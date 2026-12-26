//! Article threads (`/Threads`, §12.4.3).
//!
//! A thread dictionary names its first bead through `/F`; the beads form a
//! circular doubly linked list through `/N` and `/V`, and each bead names the
//! page (`/P`) and rectangle (`/R`) of one region of the article.

use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::vec::Vec;

use crate::document::Document;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId};
use crate::page::Rect;

/// Most threads or beads one document may declare, matching the tree caps.
pub(crate) const MAX_THREADS: usize = 4096;

/// One region of an article thread on a page (§12.4.3, Table 161).
#[derive(Debug, Clone, PartialEq)]
pub struct ArticleBead {
    /// Zero-based index of the page the bead lives on.
    pub page_index: usize,
    /// The bead's rectangle in page user space.
    pub rect: Rect,
}

/// One article thread read from the catalog's `/Threads` array (§12.4.3).
#[derive(Debug, Clone, PartialEq)]
pub struct ArticleThread {
    /// The thread dictionary's object id when it is an indirect object.
    pub id: Option<ObjectId>,
    /// `/I /Title`, when present.
    pub title: Option<String>,
    /// `/I /Author`, when present.
    pub author: Option<String>,
    /// `/I /Subject`, when present.
    pub subject: Option<String>,
    /// `/I /Keywords`, when present.
    pub keywords: Option<String>,
    /// The beads in `/F` → `/N` reading order.
    pub beads: Vec<ArticleBead>,
}

fn text_field(document: &Document, info: &Dictionary, key: &[u8]) -> Result<Option<String>> {
    let Some(value) = info.get(key) else {
        return Ok(None);
    };
    match document.resolve_shallow(Some(value))? {
        Some(Object::String(string)) => {
            let text = string.text_value();
            if text.len() > 4096 {
                return Err(Error::TooMany {
                    what: "an article thread text field",
                    limit: 4096,
                });
            }
            Ok(Some(text))
        }
        Some(Object::Null) | None => Ok(None),
        _ => Err(Error::malformed(
            "an article thread information field must be a string",
        )),
    }
}

impl Document {
    /// Read the catalog's article threads (§12.4.3).
    ///
    /// Returns an empty list when the catalog has no `/Threads` array. Each
    /// thread's `/F` first bead is followed through `/N` until the chain
    /// closes, refusing a cycle that does not return to the first bead, a
    /// bead whose `/P` names no page, a malformed `/R`, a malformed `/I`
    /// string, and more than 4096 threads or beads.
    pub fn article_threads(&self) -> Result<Vec<ArticleThread>> {
        let catalog = self.catalog_dict()?;
        let Some(value) = catalog.get(b"Threads") else {
            return Ok(Vec::new());
        };
        let resolved = self.resolve_shallow(Some(value))?;
        let Some(Object::Array(entries)) = resolved else {
            if matches!(resolved, None | Some(Object::Null)) {
                return Ok(Vec::new());
            }
            return Err(Error::malformed("/Threads must be an array"));
        };
        if entries.len() > MAX_THREADS {
            return Err(Error::TooMany {
                what: "article threads",
                limit: MAX_THREADS,
            });
        }
        let pages = self.pages()?;
        let mut page_indexes: BTreeMap<u32, usize> = BTreeMap::new();
        for (index, page) in pages.iter().enumerate() {
            if let Some(id) = page.id {
                page_indexes.insert(id.number, index);
            }
        }
        let mut threads = Vec::with_capacity(entries.len());
        // Cap the aggregate too: sharing one bead ring across many `/Threads`
        // entries otherwise multiplies the retained output quadratically while
        // each individual thread and bead walk stays under MAX_THREADS.
        let mut total_beads = 0_usize;
        for entry in &entries {
            let id = entry.as_reference();
            let Some(Object::Dictionary(dict)) = self.resolve_shallow(Some(entry))? else {
                return Err(Error::malformed("an article thread must be a dictionary"));
            };
            if dict.entries().len() > 4096 {
                return Err(Error::TooMany {
                    what: "an article thread dictionary",
                    limit: 4096,
                });
            }
            let info = match dict.get(b"I") {
                Some(value) => match self.resolve_shallow(Some(value))? {
                    Some(Object::Dictionary(info)) => Some(info),
                    Some(Object::Null) | None => None,
                    _ => {
                        return Err(Error::malformed(
                            "an article thread /I must be a dictionary",
                        ));
                    }
                },
                None => None,
            };
            let first = dict
                .get(b"F")
                .and_then(Object::as_reference)
                .ok_or_else(|| Error::malformed("an article thread needs an /F bead"))?;
            let mut beads = Vec::new();
            let mut seen = Vec::new();
            let mut current = first;
            loop {
                if beads.len() >= MAX_THREADS || total_beads >= MAX_THREADS {
                    return Err(Error::TooMany {
                        what: "article thread beads",
                        limit: MAX_THREADS,
                    });
                }
                if seen.contains(&current.number) {
                    if current == first {
                        break;
                    }
                    return Err(Error::malformed("an article bead chain cycles"));
                }
                seen.push(current.number);
                let Some(Object::Dictionary(bead)) =
                    self.resolve_shallow(Some(&Object::Reference(current)))?
                else {
                    return Err(Error::malformed("an article bead must be a dictionary"));
                };
                let page_id = bead
                    .get(b"P")
                    .and_then(Object::as_reference)
                    .ok_or_else(|| Error::malformed("an article bead needs a /P page reference"))?;
                let page_index = page_indexes
                    .get(&page_id.number)
                    .copied()
                    .ok_or_else(|| Error::malformed("an article bead names an unknown page"))?;
                let rect = match bead.get(b"R") {
                    Some(value) => match self.resolve_shallow(Some(value))? {
                        Some(Object::Array(items)) => Rect::from_array(&items)?,
                        _ => return Err(Error::malformed("an article bead /R must be an array")),
                    },
                    None => return Err(Error::malformed("an article bead needs an /R rectangle")),
                };
                beads.push(ArticleBead { page_index, rect });
                total_beads += 1;
                match bead.get(b"N") {
                    Some(Object::Reference(next)) => current = *next,
                    Some(Object::Null) | None => break,
                    _ => return Err(Error::malformed("an article bead /N must be a reference")),
                }
            }
            if beads.is_empty() {
                return Err(Error::malformed("an article thread has no beads"));
            }
            let info = info.as_ref();
            threads.push(ArticleThread {
                id,
                title: match info {
                    Some(info) => text_field(self, info, b"Title")?,
                    None => None,
                },
                author: match info {
                    Some(info) => text_field(self, info, b"Author")?,
                    None => None,
                },
                subject: match info {
                    Some(info) => text_field(self, info, b"Subject")?,
                    None => None,
                },
                keywords: match info {
                    Some(info) => text_field(self, info, b"Keywords")?,
                    None => None,
                },
                beads,
            });
        }
        Ok(threads)
    }
}

/// One bead to author in an article thread (§12.4.3).
#[derive(Debug, Clone, PartialEq)]
pub struct ArticleBeadEntry {
    /// Zero-based index of the page the bead covers.
    pub page: usize,
    /// The bead's rectangle in page user space; coordinates must be finite.
    pub rect: Rect,
}

/// One article thread written by
/// [`MutableDocument::set_article_threads`](crate::MutableDocument::set_article_threads).
///
/// Every bead is written as a `/Type /Bead` dictionary linked circularly
/// through `/N` and `/V`, referenced from the page's `/B` array, and the
/// thread is appended to the catalog's `/Threads` array in order.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ArticleThreadEntry {
    /// `/I /Title`, when non-empty.
    pub title: Option<String>,
    /// `/I /Author`, when non-empty.
    pub author: Option<String>,
    /// `/I /Subject`, when non-empty.
    pub subject: Option<String>,
    /// `/I /Keywords`, when non-empty.
    pub keywords: Option<String>,
    /// The beads in reading order; at least one is required.
    pub beads: Vec<ArticleBeadEntry>,
}
