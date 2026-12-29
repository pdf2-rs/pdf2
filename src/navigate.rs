//! The reader's document model beyond the page list (12.3, 12.4, 7.11):
//! outlines, destinations, link annotations and embedded files.
//!
//! A page list is not a document. A reader also needs the bookmark tree the
//! catalog's `/Outlines` names, the links painted on a page and where they go,
//! and the files a document carries in its `/EmbeddedFiles` name tree. None of
//! these change what is *drawn*; they are the navigation and attachment layer
//! a viewer reads to answer "where can I go" and "what is attached".
//!
//! Destinations are resolved to a page index by walking the page tree once and
//! matching the destination's page reference against the pages in order, so a
//! `/Dest [13 0 R /XYZ 0 792 null]` and a `/D` name-tree entry both answer with
//! the page a reader would land on.
//!
//! ```
//! # fn main() -> pdf2::Result<()> {
//! let bytes = std::fs::read("corpus/tier-a/bug_jpx.pdf")?;
//! let document = pdf2::Document::open(bytes)?;
//! let outlines = document.outlines()?;
//! assert_eq!(outlines.len(), 1);
//! assert_eq!(outlines[0].title, "Blank Page");
//! assert_eq!(outlines[0].destination.as_ref().and_then(|d| d.page), Some(0));
//! # Ok(())
//! # }
//! ```

use crate::document::Document;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId};
use crate::page::Rect;

pub use crate::action::{Action, LinkAction, LinkDetail, RemoteDestination};
use alloc::collections::BTreeSet;
use alloc::string::String;
use alloc::vec::Vec;
/// Deepest outline tree accepted. A bookmark tree nests a handful of levels; a
/// hostile file must produce an error rather than a stack overflow, matching
/// the page tree's ceiling.
pub(crate) const MAX_OUTLINE_DEPTH: usize = 64;
/// How many outline items one document may produce before the walk is refused.
/// Depth alone does not bound a tree whose siblings share a `/First` subtree:
/// every level can double the expanded item count.
pub(crate) const MAX_OUTLINE_NODES: usize = 65_536;
/// How many nodes and entries one name tree may hold before a walk is refused.
/// Depth alone does not bound a tree whose `/Kids` repeat a shared child.
const MAX_NAME_TREE_NODES: usize = 65_536;
/// How many reference, string and name links one destination may follow.
const MAX_DESTINATION_DEPTH: usize = 32;
/// How many associated-file entries one document may declare across the
/// catalog and every page. The per-array cap alone lets a page tree multiply
/// it by the page count.
const MAX_ASSOCIATED_FILES: usize = 4096;
const MAX_EMBEDDED_FILES: usize = 4096;
/// Where a destination lands: a page, and the view into it.
#[derive(Debug, Clone, PartialEq)]
pub struct Destination {
    /// The page the destination names, by index into [`Document::pages`], or
    /// `None` when the reference does not resolve to a page in the tree.
    pub page: Option<usize>,
    /// The page reference the destination named, kept so a caller can tell a
    /// resolved page from an unresolved reference.
    pub page_ref: Option<ObjectId>,
    /// The destination's kind, from its array's third element or its name.
    pub kind: DestinationKind,
}
/// How a destination displays its page (§12.3.2, §12.3.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DestinationKind {
    /// `/Fit` — the page fits its bounds.
    Fit,
    /// `/FitH` or `/FitBH` — the page's width fits, at a top edge.
    FitHorizontally,
    /// `/FitV` or `/FitBV` — the page's height fits, at a left edge.
    FitVertically,
    /// `/FitR` — a rectangle is shown.
    FitRectangle,
    /// `/XYZ` — a position and scale.
    Xyz,
    /// A named destination whose kind the document did not state.
    Unknown,
}
/// One bookmark in the outline tree (§12.3.3).
#[derive(Debug, Clone, PartialEq)]
pub struct OutlineItem {
    /// The `/Title` string, decoded; empty when the item states none.
    pub title: String,
    /// Whether the item is open in a viewer's default state (positive `/Count`).
    pub open: bool,
    /// Whether the item is bold (`/F` bit 2, Table 154).
    pub bold: bool,
    /// Whether the item is italic (`/F` bit 1, Table 154).
    pub italic: bool,
    /// Where this bookmark goes, when it carries a destination or action.
    pub destination: Option<Destination>,
    /// This item's children, in document order.
    pub children: Vec<OutlineItem>,
}
/// A named destination (§12.3.2): a name and the destination it resolves to.
#[derive(Debug, Clone, PartialEq)]
pub struct NamedDestination {
    /// The destination's name from `/Dests` or the `/Names /Dests` tree.
    pub name: String,
    /// The resolved destination.
    pub destination: Destination,
}
/// One annotation on a page (§12.5), independent of its specific subtype.
#[derive(Debug, Clone, PartialEq)]
pub struct Annotation {
    /// The annotation's object id, `None` when it sits inline in `/Annots`.
    pub id: Option<ObjectId>,
    /// The `/Subtype` name, e.g. `Link`, `Text`, `Widget`, `FreeText`.
    pub subtype: String,
    /// The annotation rectangle in page user space.
    pub rect: Rect,
    /// The `/Contents` string, when the annotation carries one.
    pub contents: Option<String>,
    /// The `/F` annotation flags, defaulting to 0.
    pub flags: i64,
}
/// A link painted on a page and where it goes (§12.4, §12.6).
#[derive(Debug, Clone, PartialEq)]
pub struct Link {
    /// The annotation's object id, `None` when it sits inline in `/Annots`.
    pub id: Option<ObjectId>,
    /// The link rectangle in page user space.
    pub rect: Rect,
    /// Where the link goes.
    pub action: LinkAction,
    /// The `/Contents` string, when the annotation carries one.
    pub contents: Option<String>,
}
/// One associated file from a catalog or page `/AF` array (§14.13).
#[derive(Debug, Clone, PartialEq)]
pub struct AssociatedFile {
    /// The `/Filespec` object id when the entry is an indirect reference.
    pub id: Option<ObjectId>,
    /// The file name from `/UF` when present, else `/F`.
    pub filename: Option<String>,
    /// The description from `/Desc`.
    pub description: Option<String>,
    /// The `/AFRelationship` name, e.g. `Source`, `Data`, `Alternative`.
    pub relationship: Option<String>,
    /// The indirect `/EF` stream id (`/F`, else `/UF`) carrying the bytes.
    pub stream: Option<ObjectId>,
}
/// One file in the document's `/EmbeddedFiles` name tree (§7.11).
#[derive(Debug, Clone, PartialEq)]
pub struct EmbeddedFile {
    /// The file's name from the name tree key.
    pub name: String,
    /// The `/Filespec` dictionary's `/F` (the file name), when it states one.
    pub filename: Option<String>,
    /// The description from the `/Filespec` `/Desc` entry.
    pub description: Option<String>,
    /// The object id of the `/Filespec`, kept so a caller can read its `/EF`
    /// stream without re-walking the tree.
    pub id: ObjectId,
}
impl Document {
    /// Resolve a URI fragment identifier (Annex O) to a destination.
    ///
    /// Supports `#page=<1-based page number>`, `#nameddest=<name>`,
    /// `#dest=<name>` and a bare `#<name>` in the first `&`-separated
    /// parameter, percent-decoding the value afterwards. Returns `None` when
    /// the URI has no fragment, the page is out of range or no named
    /// destination matches.
    pub fn fragment_destination(&self, uri: &str) -> Result<Option<Destination>> {
        let Some((_, fragment)) = uri.split_once('#') else {
            return Ok(None);
        };
        if fragment.is_empty() {
            return Ok(None);
        }
        let fragment = fragment.split('&').next().unwrap_or_default();
        if let Some(rest) = fragment.strip_prefix("page=") {
            let Ok(page_number) = rest.parse::<usize>() else {
                return Ok(None);
            };
            if page_number == 0 || page_number > self.page_count()? {
                return Ok(None);
            }
            let index = page_number - 1;
            let Some(page_ref) = self.with_pages(|pages| pages.get(index).map(|page| page.id))?
            else {
                return Err(Error::Malformed {
                    what: "page index is past the last page",
                    offset: None,
                });
            };
            return Ok(Some(Destination {
                page: Some(index),
                page_ref,
                kind: DestinationKind::Unknown,
            }));
        }
        let raw = fragment
            .strip_prefix("nameddest=")
            .or_else(|| fragment.strip_prefix("dest="))
            .unwrap_or(fragment);
        let name = decode_percent(raw);
        match self.named_destination_object(name.as_bytes())? {
            Some(value) => Ok(Some(self.resolve_destination(&value)?)),
            None => Ok(None),
        }
    }
    /// All named destinations in the document's catalog (§12.3.2).
    ///
    /// Reads the plain `/Dests` dictionary (PDF 1.1 entries) and the `/Names`
    /// `/Dests` name tree, bounded in depth and total nodes, resolving each
    /// value through the same destination resolver as links and outlines and
    /// returning entries sorted by name.
    pub fn named_destinations(&self) -> Result<Vec<NamedDestination>> {
        let catalog = self.catalog_dict()?;
        let mut out: Vec<NamedDestination> = Vec::new();
        let mut nodes = 0;
        if let Some(dests) = catalog.get(b"Dests")
            && let Some(Object::Dictionary(dict)) = self.resolve_shallow(Some(dests))?
        {
            if dict.entries().len() > 4096 {
                return Err(Error::TooMany {
                    what: "/Dests entries",
                    limit: 4096,
                });
            }
            for (key, value) in dict.entries() {
                out.push(NamedDestination {
                    name: crate::caps::bytes(key)?,
                    destination: self.resolve_destination(value)?,
                });
            }
        }
        if let Some(names) = catalog.get(b"Names")
            && let Some(Object::Dictionary(names)) = self.resolve_shallow(Some(names))?
            && let Some(dests) = names.get(b"Dests")
            && let Some(Object::Dictionary(tree)) = self.resolve_shallow(Some(dests))?
        {
            self.name_tree_values(&tree, &mut out, &mut nodes, 0)?;
        }
        out.sort_by(|left, right| left.name.cmp(&right.name));
        Ok(out)
    }
    fn name_tree_values(
        &self,
        tree: &Dictionary,
        entries: &mut Vec<NamedDestination>,
        nodes: &mut usize,
        depth: usize,
    ) -> Result<()> {
        if depth > MAX_OUTLINE_DEPTH {
            return Err(Error::malformed("a name tree is nested too deeply"));
        }
        *nodes += 1;
        if *nodes > MAX_NAME_TREE_NODES {
            return Err(Error::TooMany {
                what: "name tree nodes",
                limit: MAX_NAME_TREE_NODES,
            });
        }
        let owned_names;
        let items: Option<&[Object]> = match tree.get(b"Names") {
            Some(Object::Array(items)) => Some(items.as_slice()),
            Some(value @ Object::Reference(_)) => {
                owned_names = match self.resolve_shallow(Some(value))? {
                    Some(Object::Array(items)) => Some(items),
                    _ => None,
                };
                owned_names.as_deref()
            }
            _ => None,
        };
        if let Some(items) = items {
            let pairs = items.len().div_ceil(2);
            if pairs > MAX_NAME_TREE_NODES.saturating_sub(*nodes) {
                return Err(Error::TooMany {
                    what: "name tree nodes",
                    limit: MAX_NAME_TREE_NODES,
                });
            }
            *nodes += pairs;
            for pair in items.chunks(2) {
                let Some(value) = pair.get(1) else {
                    return Err(Error::malformed("a name tree entry has no value"));
                };
                let name = match pair.first() {
                    Some(Object::String(key)) => crate::caps::text(key)?,
                    Some(key) => match self.resolve_shallow(Some(key))? {
                        Some(Object::String(key)) => crate::caps::text(&key)?,
                        _ => return Err(Error::malformed("a name tree key is not a string")),
                    },
                    None => return Err(Error::malformed("a name tree key is not a string")),
                };
                entries.push(NamedDestination {
                    name,
                    destination: self.resolve_destination(value)?,
                });
            }
        }
        let owned_kids;
        let kids: Option<&[Object]> = match tree.get(b"Kids") {
            Some(Object::Array(kids)) => Some(kids.as_slice()),
            Some(value @ Object::Reference(_)) => {
                owned_kids = match self.resolve_shallow(Some(value))? {
                    Some(Object::Array(kids)) => Some(kids),
                    _ => None,
                };
                owned_kids.as_deref()
            }
            _ => None,
        };
        if let Some(kids) = kids {
            if kids.len() > MAX_NAME_TREE_NODES.saturating_sub(*nodes) {
                return Err(Error::TooMany {
                    what: "name tree nodes",
                    limit: MAX_NAME_TREE_NODES,
                });
            }
            for kid in kids {
                if let Some(Object::Dictionary(child)) = self.resolve_shallow(Some(kid))? {
                    self.name_tree_values(&child, entries, nodes, depth + 1)?;
                }
            }
        }
        Ok(())
    }
    /// The catalog's `/OpenAction` (§12.3.2): where a viewer should go on open.
    ///
    /// A destination array or named destination (name or string) resolves to
    /// [`LinkAction::GoTo`]; an action dictionary is read through the same
    /// `/GoTo` and `/URI` rules as a link, with other action kinds reported as
    /// [`LinkAction::Other`]. `None` when the catalog states no `/OpenAction`
    /// or states `null`. For the full structured action, use
    /// [`Document::open_action_detail`].
    pub fn open_action(&self) -> Result<Option<LinkAction>> {
        Ok(self
            .open_action_detail()?
            .map(|action| action.to_link_action()))
    }
    /// The catalog's `/OpenAction` (§12.3.2), with every modelled action type.
    ///
    /// Like [`Document::open_action`], but returns the full [`Action`] with
    /// `/GoToR`, `/Launch`, `/Thread`, `/Hide` and `/Named` fields preserved.
    pub fn open_action_detail(&self) -> Result<Option<Action>> {
        let catalog = self.catalog_dict()?;
        let Some(open) = catalog.get(b"OpenAction") else {
            return Ok(None);
        };
        // Only follow an indirect top-level object: resolving the destination
        // array itself would replace its page reference with the page
        // dictionary and lose the id `resolve_destination` matches against.
        if matches!(open, Object::Reference(_)) {
            let Some(resolved) = self.resolve_shallow(Some(open))? else {
                return Ok(None);
            };
            return self.open_action_value(&resolved);
        }
        self.open_action_value(open)
    }
    fn open_action_value(&self, open: &Object) -> Result<Option<Action>> {
        match open {
            Object::Null => Ok(None),
            Object::Array(_) | Object::Name(_) => {
                Ok(Some(Action::GoTo(self.resolve_destination(open)?)))
            }
            Object::Dictionary(_) => Ok(Some(self.action_detail(Some(open))?)),
            Object::String(name) => {
                let destination = Object::Name(crate::caps::text(name)?.into_bytes());
                Ok(Some(Action::GoTo(self.resolve_destination(&destination)?)))
            }
            _ => Err(Error::malformed("/OpenAction is not a destination")),
        }
    }
    /// The bookmark tree the catalog's `/Outlines` names, in document order.
    ///
    /// An empty `Vec` when the document carries no outlines. The tree is read
    /// breadth-first through `/First`, `/Next` and `/Down`, with `/Count`
    /// negative marking a collapsed subtree that is still read.
    pub fn outlines(&self) -> Result<Vec<OutlineItem>> {
        let catalog = self.catalog_dict()?;
        let Some(outlines) = catalog.get(b"Outlines") else {
            return Ok(Vec::new());
        };
        let root = self
            .resolve_shallow(Some(outlines))?
            .unwrap_or(Object::Null);
        if matches!(root, Object::Null) {
            return Ok(Vec::new());
        }
        let Object::Dictionary(dict) = root else {
            return Err(Error::malformed("catalog /Outlines is not a dictionary"));
        };
        // The root's /First names the first top-level item; outline_children
        // walks /First and /Next from there.
        let mut nodes = 0;
        self.outline_children(&dict, 0, &mut nodes)
    }
    /// The links painted on every page, in document order, each carrying the
    /// page it sits on.
    pub fn links(&self) -> Result<Vec<(usize, Link)>> {
        Ok(self
            .link_actions()?
            .into_iter()
            .map(|(page, detail)| (page, detail.to_link()))
            .collect())
    }
    /// The links painted on every page, with their full structured actions.
    ///
    /// In the same page order as [`Document::links`], but with [`Action`]
    /// preserving `/GoToR`, `/Launch`, `/Thread`, `/Hide` and `/Named` fields.
    pub fn link_actions(&self) -> Result<Vec<(usize, LinkDetail)>> {
        self.with_pages(|pages| {
            let mut links = Vec::with_capacity(pages.len());
            for (index, page) in pages.iter().enumerate() {
                crate::annotation_cap::extend_indexed(
                    &mut links,
                    index,
                    self.link_actions_on(page)?,
                )?;
            }
            Ok(links)
        })?
    }
    /// Every annotation on every page, in document order, each carrying the
    /// page index it sits on.
    pub fn annotations(&self) -> Result<Vec<(usize, Annotation)>> {
        self.with_pages(|pages| {
            let mut out = Vec::with_capacity(pages.len());
            for (index, page) in pages.iter().enumerate() {
                crate::annotation_cap::extend_indexed(&mut out, index, self.annotations_on(page)?)?;
            }
            Ok(out)
        })?
    }
    /// The annotations on one page (§12.5), in `/Annots` order; malformed entries are skipped.
    pub fn annotations_on(&self, page: &crate::page::Page) -> Result<Vec<Annotation>> {
        let entries = self.annotation_entries(page)?;
        let mut annotations = Vec::with_capacity(entries.len());
        for entry in &entries {
            let id = entry.as_reference();
            let resolved = self.resolve_shallow(Some(entry))?;
            let Some(Object::Dictionary(dict)) = resolved else {
                continue;
            };
            let Some(subtype_value) = dict.get(b"Subtype") else {
                continue;
            };
            let Some(subtype) = self.resolve_shallow(Some(subtype_value))? else {
                continue;
            };
            let Some(subtype) = subtype.as_name() else {
                continue;
            };
            let subtype = crate::caps::bytes(subtype)?;
            let Some(rect_value) = dict.get(b"Rect") else {
                continue;
            };
            let rect = rect_from_array(self, rect_value)?;
            let contents = match dict.get(b"Contents") {
                Some(value) => match self.resolve_shallow(Some(value))? {
                    Some(Object::String(string)) => Some(crate::caps::text(&string)?),
                    _ => None,
                },
                None => None,
            };
            let flags = match dict.get(b"F") {
                Some(value) => self
                    .resolve_shallow(Some(value))?
                    .and_then(|value| value.as_integer())
                    .unwrap_or(0),
                None => 0,
            };
            annotations.push(Annotation {
                id,
                subtype,
                rect,
                contents,
                flags,
            });
        }
        Ok(annotations)
    }
    /// The raw `/Annots` entries of a page, in order.
    pub(crate) fn annotation_entries(&self, page: &crate::page::Page) -> Result<Vec<Object>> {
        let Some(id) = page.id else {
            return Ok(Vec::new());
        };
        let Some(annotations) = self.with_object(id, |object| {
            Ok(object
                .as_dict()
                .and_then(|dict| dict.get(b"Annots").cloned()))
        })?
        else {
            return Ok(Vec::new());
        };
        let entries = match annotations {
            Object::Array(items) => {
                if items.len() > 4096 {
                    return Err(Error::TooMany {
                        what: "page annotation entries",
                        limit: 4096,
                    });
                }
                items
            }
            Object::Null => return Ok(Vec::new()),
            Object::Reference(annots) => match self.get_object(annots)? {
                Object::Array(items) => {
                    if items.len() > 4096 {
                        return Err(Error::TooMany {
                            what: "page annotation entries",
                            limit: 4096,
                        });
                    }
                    items
                }
                Object::Null => return Ok(Vec::new()),
                _ => return Err(Error::malformed("/Annots must be an array")),
            },
            _ => return Err(Error::malformed("/Annots must be an array")),
        };
        Ok(entries)
    }
    /// The link annotations on one page (§12.4), in `/Annots` order.
    ///
    /// The `/Annots` array is read from the page object rather than carried on
    /// [`crate::page::Page`], so a caller that never asks for links pays nothing
    /// for them and the page struct stays exhaustively constructible. A page
    /// whose dictionary sits inline in its parent's `/Kids` (no object id)
    /// cannot be fetched, so its annotations are not read; the common case is
    /// an indirect page.
    pub fn links_on(&self, page: &crate::page::Page) -> Result<Vec<Link>> {
        Ok(self
            .link_actions_on(page)?
            .into_iter()
            .map(|detail| detail.to_link())
            .collect())
    }
    /// The link annotations on one page with their full structured actions.
    pub fn link_actions_on(&self, page: &crate::page::Page) -> Result<Vec<LinkDetail>> {
        let entries = self.annotation_entries(page)?;
        let mut links = Vec::with_capacity(entries.len());
        for entry in &entries {
            // Each /Annots entry is an indirect reference (the common case) or
            // an inline dictionary; link_detail_of resolves and filters to /Link.
            let entry_id = match entry {
                Object::Reference(id) => Some(*id),
                _ => None,
            };
            if let Some(link) = self.link_detail_of(entry, entry_id)? {
                links.push(link);
            }
        }
        Ok(links)
    }

    /// All catalog and page `/AF` associated files (§14.13), page-indexed.
    pub fn associated_files(&self) -> Result<Vec<(Option<usize>, AssociatedFile)>> {
        let mut files = Vec::new();
        let catalog = self.catalog_dict()?;
        self.read_af(&catalog, None, &mut files)?;
        self.with_pages(|pages| -> Result<()> {
            for (index, page) in pages.iter().enumerate() {
                if let Some(id) = page.id
                    && let Some(dict) = self.get_object(id)?.as_dict()
                {
                    self.read_af(dict, Some(index), &mut files)?;
                }
            }
            Ok(())
        })??;
        Ok(files)
    }

    /// Decode an associated file's `/EF` stream bytes; refuses a missing or non-stream reference.
    pub fn associated_file_data(&self, file: &AssociatedFile) -> Result<Vec<u8>> {
        let Some(id) = file.stream else {
            return Err(Error::malformed("an associated file has no /EF stream"));
        };
        let Some(Object::Stream(stream)) = self.resolve_shallow(Some(&Object::Reference(id)))?
        else {
            return Err(Error::malformed(
                "an associated file /EF entry is not a stream",
            ));
        };
        self.decode_stream(&stream)
    }

    fn read_af(
        &self,
        dict: &Dictionary,
        page: Option<usize>,
        files: &mut Vec<(Option<usize>, AssociatedFile)>,
    ) -> Result<()> {
        let Some(value) = dict.get(b"AF") else {
            return Ok(());
        };
        if let Object::Array(items) = value
            && items.len() > 4096
        {
            return Err(Error::TooMany {
                what: "/AF entries",
                limit: 4096,
            });
        }
        let Some(resolved) = self.resolve_shallow(Some(value))? else {
            return Ok(());
        };
        let Object::Array(items) = resolved else {
            if matches!(resolved, Object::Null) {
                return Ok(());
            }
            return Err(Error::malformed("/AF must be an array"));
        };
        if items.len() > 4096 {
            return Err(Error::TooMany {
                what: "/AF entries",
                limit: 4096,
            });
        }
        let text = |dict: &Dictionary, key: &[u8]| -> Result<Option<String>> {
            let Some(value) = dict.get(key) else {
                return Ok(None);
            };
            Ok(match self.resolve_shallow(Some(value))? {
                Some(Object::String(string)) => Some(crate::caps::text(&string)?),
                Some(Object::Name(name)) => Some(crate::caps::bytes(&name)?),
                _ => None,
            })
        };
        for item in items {
            let id = item.as_reference();
            let Some(Object::Dictionary(spec)) = self.resolve_shallow(Some(&item))? else {
                return Err(Error::malformed(
                    "an /AF entry must be a file specification dictionary",
                ));
            };
            let filename = match text(&spec, b"UF")? {
                Some(name) => Some(name),
                None => text(&spec, b"F")?,
            };
            let stream = match spec.get(b"EF") {
                Some(ef) => match self.resolve_shallow(Some(ef))? {
                    Some(Object::Dictionary(ef)) => ef
                        .get(b"F")
                        .or_else(|| ef.get(b"UF"))
                        .and_then(Object::as_reference),
                    _ => None,
                },
                None => None,
            };
            if files.len() >= MAX_ASSOCIATED_FILES {
                return Err(Error::TooMany {
                    what: "/AF entries",
                    limit: MAX_ASSOCIATED_FILES,
                });
            }
            files.push((
                page,
                AssociatedFile {
                    id,
                    filename,
                    description: text(&spec, b"Desc")?,
                    relationship: text(&spec, b"AFRelationship")?,
                    stream,
                },
            ));
        }
        Ok(())
    }

    /// The decoded bytes of an embedded file read by [`Document::embedded_files`].
    ///
    /// Follows the `/Filespec` object's `/EF /F` stream (or `/UF` when `/F`
    /// is absent) through the document's decryption and filter pipeline.
    /// Refuses a missing `/EF`, missing stream entry, non-dictionary
    /// `/Filespec`, or non-stream target.
    pub fn embedded_file_data(&self, file: &EmbeddedFile) -> Result<Vec<u8>> {
        let Object::Dictionary(spec) = self.get_object(file.id)? else {
            return Err(Error::malformed(
                "an embedded file /Filespec is not a dictionary",
            ));
        };
        let Some(ef) = spec.get(b"EF") else {
            return Err(Error::malformed("an embedded file /Filespec has no /EF"));
        };
        let Some(Object::Dictionary(ef)) = self.resolve_shallow(Some(ef))? else {
            return Err(Error::malformed("an embedded file /EF is not a dictionary"));
        };
        let Some(entry) = ef.get(b"F").or_else(|| ef.get(b"UF")) else {
            return Err(Error::malformed(
                "an embedded file /EF has no /F or /UF stream",
            ));
        };
        let Some(Object::Stream(stream)) = self.resolve_shallow(Some(entry))? else {
            return Err(Error::malformed(
                "an embedded file /EF entry is not a stream",
            ));
        };
        self.decode_stream(&stream)
    }

    /// The files in the catalog's `/Names` `/EmbeddedFiles` name tree (§7.11), empty when absent.
    pub fn embedded_files(&self) -> Result<Vec<EmbeddedFile>> {
        let catalog = self.catalog_dict()?;
        let Some(names) = catalog.get(b"Names") else {
            return Ok(Vec::new());
        };
        let names = self.resolve_shallow(Some(names))?;
        let Some(Object::Dictionary(dict)) = names else {
            if matches!(names, Some(Object::Null)) {
                return Ok(Vec::new());
            }
            return Err(Error::malformed("the catalog /Names is not a dictionary"));
        };
        let Some(embedded) = dict.get(b"EmbeddedFiles") else {
            return Ok(Vec::new());
        };
        let embedded = self.resolve_shallow(Some(embedded))?;
        let Some(Object::Dictionary(tree)) = embedded else {
            if matches!(embedded, Some(Object::Null)) {
                return Ok(Vec::new());
            }
            return Err(Error::malformed("/EmbeddedFiles is not a name tree"));
        };
        let mut files = Vec::new();
        let mut nodes = 0;
        self.name_tree_files(&tree, &mut files, 0, &mut nodes)?;
        Ok(files)
    }

    /// Read one outline item's children through `/First` and `/Next`.
    fn outline_children(
        &self,
        dict: &Dictionary,
        depth: usize,
        nodes: &mut usize,
    ) -> Result<Vec<OutlineItem>> {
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
            // Stop when /Next points back at an already-read item (a cycle).
            let next = item.get(b"Next");
            items.push(self.outline_item(&item, depth, nodes)?);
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

    /// Read one outline item: its title, flags, destination and children.
    fn outline_item(
        &self,
        dict: &Dictionary,
        depth: usize,
        nodes: &mut usize,
    ) -> Result<OutlineItem> {
        let title = match self.resolve_shallow(dict.get(b"Title"))? {
            Some(Object::String(string)) => crate::caps::text(&string)?,
            _ => String::new(),
        };
        let flags = self
            .resolve_shallow(dict.get(b"F"))?
            .and_then(|value| value.as_integer())
            .unwrap_or(0);
        let count = self.resolve_shallow(dict.get(b"Count"))?;
        let open = count.as_ref().and_then(Object::as_integer).unwrap_or(0) > 0;
        let destination = self.destination_of(dict)?;
        let children = match dict.get(b"First") {
            Some(_) => self.outline_children(dict, depth + 1, nodes)?,
            None => Vec::new(),
        };
        Ok(OutlineItem {
            title,
            open,
            bold: flags & 2 != 0,
            italic: flags & 1 != 0,
            destination,
            children,
        })
    }

    /// The destination an outline item or action names, resolved to a page.
    fn destination_of(&self, dict: &Dictionary) -> Result<Option<Destination>> {
        // An outline item carries /Dest directly, or /A with a /GoTo action.
        if let Some(dest) = dict.get(b"Dest") {
            return Ok(Some(self.resolve_destination(dest)?));
        }
        // /A is usually an indirect reference to the action dictionary.
        if let Some(action) = dict.get(b"A") {
            let resolved = self.resolve_shallow(Some(action))?;
            if let Some(Object::Dictionary(action)) = resolved
                && let Some(Object::Name(kind)) = self.resolve_shallow(action.get(b"S"))?
                && kind.as_slice() == b"GoTo"
                && let Some(dest) = action.get(b"D")
            {
                return Ok(Some(self.resolve_destination(dest)?));
            }
        }
        Ok(None)
    }

    /// Resolve a destination — an explicit array or a `/D` name — to a page.
    pub(crate) fn resolve_destination(&self, dest: &Object) -> Result<Destination> {
        self.resolve_destination_depth(dest, 0)
    }

    fn resolve_destination_depth(&self, dest: &Object, depth: usize) -> Result<Destination> {
        if depth > MAX_DESTINATION_DEPTH {
            return Err(Error::malformed("a destination chain is nested too deeply"));
        }
        match dest {
            // A destination may sit in its own indirect object: `/Dest 6 0 R`
            // or a `/GoTo` action's `/D 6 0 R`, and a named destination value
            // in `/Dests` may also be a reference. Follow only the top-level
            // reference so a page reference inside an array stays intact.
            Object::Reference(_) => {
                let resolved = self.resolve_shallow(Some(dest))?.unwrap_or(Object::Null);
                self.resolve_destination_depth(&resolved, depth + 1)
            }
            Object::Array(items) => {
                let page_ref = items.first().and_then(|item| match item {
                    Object::Reference(id) => Some(*id),
                    _ => None,
                });
                // The destination array is [page /Kind arg...]: the kind is the
                // second element (§12.3.2).
                let kind = match items.get(1) {
                    Some(value) => self
                        .resolve_shallow(Some(value))?
                        .and_then(|value| value.as_name().map(destination_kind))
                        .unwrap_or(DestinationKind::Unknown),
                    None => DestinationKind::Unknown,
                };
                Ok(Destination {
                    page: self.page_index_of(page_ref)?,
                    page_ref,
                    kind,
                })
            }
            Object::String(name) => {
                // A string destination names its destination in the string's
                // decoded text (7.9.2), the form `named_destinations` reports.
                let named = crate::caps::text(name)?.into_bytes();
                let dest_obj = self.named_destination_object(&named)?;
                self.resolve_named_destination_object(dest_obj, depth + 1)
            }
            Object::Name(name) => {
                // A named destination: look it up in /Dests or the catalog's
                // /Dests name tree, using the same decoded text the listing uses.
                let named = crate::caps::bytes(name)?;
                let dest_obj = self.named_destination_object(named.as_bytes())?;
                self.resolve_named_destination_object(dest_obj, depth + 1)
            }
            _ => Ok(Destination {
                page: None,
                page_ref: None,
                kind: DestinationKind::Unknown,
            }),
        }
    }

    fn resolve_named_destination_object(
        &self,
        dest_obj: Option<Object>,
        depth: usize,
    ) -> Result<Destination> {
        match dest_obj {
            Some(Object::Array(items)) => {
                // Reuse the explicit-array reader so an indirect view name
                // (the second element) is resolved the same way.
                self.resolve_destination_depth(&Object::Array(items), depth + 1)
            }
            Some(Object::Dictionary(dict)) => match dict.get(b"D") {
                Some(destination) => self.resolve_destination_depth(destination, depth + 1),
                None => Ok(Destination {
                    page: None,
                    page_ref: None,
                    kind: DestinationKind::Unknown,
                }),
            },
            Some(value @ (Object::Reference(_) | Object::String(_))) => {
                self.resolve_destination_depth(&value, depth + 1)
            }
            Some(_) | None => Ok(Destination {
                page: None,
                page_ref: None,
                kind: DestinationKind::Unknown,
            }),
        }
    }

    /// Look a named destination up in the document's `/Dests` tree.
    pub(crate) fn named_destination_object(&self, name: &[u8]) -> Result<Option<Object>> {
        let catalog = self.catalog_dict()?;
        let mut nodes = 0;
        if let Some(dests) = catalog.get(b"Dests")
            && let Some(Object::Dictionary(tree)) = self.resolve_shallow(Some(dests))?
        {
            if tree.entries().len() > 4096 {
                return Err(Error::TooMany {
                    what: "a /Dests dictionary's entries",
                    limit: 4096,
                });
            }
            for (key, value) in tree.entries() {
                if crate::caps::bytes(key)?.as_bytes() == name {
                    return Ok(Some(value.clone()));
                }
            }
            if let Some(value) = self.name_tree_lookup(&tree, name, 0, &mut nodes)? {
                return Ok(Some(value));
            }
        }
        if let Some(names) = catalog.get(b"Names")
            && let Some(Object::Dictionary(names)) = self.resolve_shallow(Some(names))?
            && let Some(dests) = names.get(b"Dests")
            && let Some(Object::Dictionary(tree)) = self.resolve_shallow(Some(dests))?
        {
            return self.name_tree_lookup(&tree, name, 0, &mut nodes);
        }
        Ok(None)
    }
    /// Read one annotation as a [`LinkDetail`], when it is a `/Link`.
    fn link_detail_of(&self, value: &Object, id: Option<ObjectId>) -> Result<Option<LinkDetail>> {
        let resolved = self.resolve_shallow(Some(value))?;
        let Some(Object::Dictionary(dict)) = resolved else {
            return Ok(None);
        };
        let subtype = match dict.get(b"Subtype") {
            Some(value) => self.resolve_shallow(Some(value))?.unwrap_or(Object::Null),
            None => return Ok(None),
        };
        if subtype.as_name() != Some(b"Link".as_slice()) {
            return Ok(None);
        }
        let rect = match dict.get(b"Rect") {
            Some(rect) => rect_from_array(self, rect)?,
            None => return Ok(None),
        };
        // A link carries `/A` (usually an indirect action dictionary) or the
        // older `/Dest` destination array; `/A` wins when both are present.
        let action = if let Some(object) = dict.get(b"A") {
            let resolved = if matches!(object, Object::Reference(_)) {
                Some(self.resolve_shallow(Some(object))?.unwrap_or(Object::Null))
            } else {
                None
            };
            self.action_detail(Some(resolved.as_ref().unwrap_or(object)))?
        } else if let Some(dest) = dict.get(b"Dest") {
            let resolved = if matches!(dest, Object::Reference(_)) {
                Some(self.resolve_shallow(Some(dest))?.unwrap_or(Object::Null))
            } else {
                None
            };
            Action::GoTo(self.resolve_destination(resolved.as_ref().unwrap_or(dest))?)
        } else {
            Action::Other("none")
        };
        let contents = match dict.get(b"Contents") {
            Some(value) => match self.resolve_shallow(Some(value))? {
                Some(Object::String(string)) => Some(crate::caps::text(&string)?),
                _ => None,
            },
            None => None,
        };
        Ok(Some(LinkDetail {
            id,
            rect,
            action,
            contents,
        }))
    }

    /// Walk a name tree, collecting leaf `/Filespec` dictionaries.
    fn name_tree_files(
        &self,
        tree: &Dictionary,
        files: &mut Vec<EmbeddedFile>,
        depth: usize,
        nodes: &mut usize,
    ) -> Result<()> {
        if depth > MAX_OUTLINE_DEPTH {
            return Err(Error::malformed("a name tree is nested too deeply"));
        }
        *nodes += 1;
        if *nodes > MAX_NAME_TREE_NODES {
            return Err(Error::TooMany {
                what: "name tree nodes",
                limit: MAX_NAME_TREE_NODES,
            });
        }
        // A flat /Names array of key/value pairs.
        let owned_names;
        let names: Option<&[Object]> = match tree.get(b"Names") {
            Some(Object::Array(entries)) => Some(entries.as_slice()),
            Some(value @ Object::Reference(_)) => {
                owned_names = match self.resolve_shallow(Some(value))? {
                    Some(Object::Array(entries)) => Some(entries),
                    _ => None,
                };
                owned_names.as_deref()
            }
            _ => None,
        };
        if let Some(entries) = names {
            let pairs = entries.len().div_ceil(2);
            if pairs > MAX_NAME_TREE_NODES.saturating_sub(*nodes) {
                return Err(Error::TooMany {
                    what: "name tree nodes",
                    limit: MAX_NAME_TREE_NODES,
                });
            }
            *nodes += pairs;
            for pair in entries.chunks(2) {
                let Some(key) = pair.first() else {
                    continue;
                };
                let Some(value) = pair.get(1) else {
                    continue;
                };
                let name = if let Object::String(string) = key {
                    crate::caps::text(string)?
                } else if let Some(Object::String(string)) = self.resolve_shallow(Some(key))? {
                    crate::caps::text(&string)?
                } else {
                    String::new()
                };
                if files.len() >= MAX_EMBEDDED_FILES {
                    return Err(Error::TooMany {
                        what: "embedded files",
                        limit: MAX_EMBEDDED_FILES,
                    });
                }
                if let Some(file) = self.filespec(value, &name)? {
                    files.push(file);
                }
            }
        }
        // Nested /Kids trees.
        let owned_kids;
        let kids: Option<&[Object]> = match tree.get(b"Kids") {
            Some(Object::Array(entries)) => Some(entries.as_slice()),
            Some(value @ Object::Reference(_)) => {
                owned_kids = match self.resolve_shallow(Some(value))? {
                    Some(Object::Array(entries)) => Some(entries),
                    _ => None,
                };
                owned_kids.as_deref()
            }
            _ => None,
        };
        if let Some(kids) = kids {
            if kids.len() > MAX_NAME_TREE_NODES.saturating_sub(*nodes) {
                return Err(Error::TooMany {
                    what: "name tree nodes",
                    limit: MAX_NAME_TREE_NODES,
                });
            }
            for kid in kids {
                let resolved = self.resolve_shallow(Some(kid))?;
                if let Some(Object::Dictionary(child)) = resolved {
                    self.name_tree_files(&child, files, depth + 1, nodes)?;
                }
            }
        }
        Ok(())
    }

    /// Read one `/Filespec` dictionary as an [`EmbeddedFile`].
    ///
    /// The name tree entry is an indirect reference to the `/Filespec`; its id
    /// is kept so a caller can read the `/EF` stream without re-walking.
    fn filespec(&self, value: &Object, name: &str) -> Result<Option<EmbeddedFile>> {
        let id = match value {
            Object::Reference(id) => *id,
            _ => {
                return Err(Error::malformed(
                    "an /EmbeddedFiles name-tree entry is not an indirect reference",
                ));
            }
        };
        let resolved = self.resolve_shallow(Some(value))?;
        let Some(Object::Dictionary(dict)) = resolved else {
            return Ok(None);
        };
        let text = |key: &[u8]| -> Result<Option<String>> {
            let Some(value) = dict.get(key) else {
                return Ok(None);
            };
            Ok(match self.resolve_shallow(Some(value))? {
                Some(Object::String(string)) => Some(crate::caps::text(&string)?),
                _ => None,
            })
        };
        let filename = text(b"UF")?.or(text(b"F")?);
        let description = text(b"Desc")?;
        Ok(Some(EmbeddedFile {
            name: String::from(name),
            filename,
            description,
            id,
        }))
    }

    /// Look a name up in a name tree's flat `/Names` array or `/Kids`.
    fn name_tree_lookup(
        &self,
        tree: &Dictionary,
        name: &[u8],
        depth: usize,
        nodes: &mut usize,
    ) -> Result<Option<Object>> {
        if depth > MAX_OUTLINE_DEPTH {
            return Err(Error::malformed("a name tree is nested too deeply"));
        }
        *nodes += 1;
        if *nodes > MAX_NAME_TREE_NODES {
            return Err(Error::TooMany {
                what: "name tree nodes",
                limit: MAX_NAME_TREE_NODES,
            });
        }
        let owned_names;
        let entries: Option<&[Object]> = match tree.get(b"Names") {
            Some(Object::Array(entries)) => Some(entries.as_slice()),
            Some(value @ Object::Reference(_)) => {
                owned_names = match self.resolve_shallow(Some(value))? {
                    Some(Object::Array(entries)) => Some(entries),
                    _ => None,
                };
                owned_names.as_deref()
            }
            _ => None,
        };
        if let Some(entries) = entries {
            let pairs = entries.len().div_ceil(2);
            if pairs > MAX_NAME_TREE_NODES.saturating_sub(*nodes) {
                return Err(Error::TooMany {
                    what: "name tree nodes",
                    limit: MAX_NAME_TREE_NODES,
                });
            }
            *nodes += pairs;
            for pair in entries.chunks(2) {
                let Some(value) = pair.get(1) else {
                    continue;
                };
                let Some(key) = pair.first() else {
                    continue;
                };
                let key = match key {
                    Object::String(key) => key.clone(),
                    _ => match self.resolve_shallow(Some(key))? {
                        Some(Object::String(key)) => key,
                        _ => continue,
                    },
                };
                if crate::caps::text(&key)?.as_bytes() == name {
                    return Ok(Some(value.clone()));
                }
            }
        }
        let owned_kids;
        let kids: Option<&[Object]> = match tree.get(b"Kids") {
            Some(Object::Array(kids)) => Some(kids.as_slice()),
            Some(value @ Object::Reference(_)) => {
                owned_kids = match self.resolve_shallow(Some(value))? {
                    Some(Object::Array(kids)) => Some(kids),
                    _ => None,
                };
                owned_kids.as_deref()
            }
            _ => None,
        };
        if let Some(kids) = kids {
            if kids.len() > MAX_NAME_TREE_NODES.saturating_sub(*nodes) {
                return Err(Error::TooMany {
                    what: "name tree nodes",
                    limit: MAX_NAME_TREE_NODES,
                });
            }
            for kid in kids {
                let resolved = self.resolve_shallow(Some(kid))?;
                if let Some(Object::Dictionary(child)) = resolved
                    && let Some(found) = self.name_tree_lookup(&child, name, depth + 1, nodes)?
                {
                    return Ok(Some(found));
                }
            }
        }
        Ok(None)
    }

    /// The index of the page whose object id is `page_ref`, or `None`.
    fn page_index_of(&self, page_ref: Option<ObjectId>) -> Result<Option<usize>> {
        let Some(page_ref) = page_ref else {
            return Ok(None);
        };
        self.with_pages(|pages| pages.iter().position(|page| page.id == Some(page_ref)))
    }
}

/// Map a destination's third array element to a [`DestinationKind`].
fn destination_kind(name: &[u8]) -> DestinationKind {
    match name {
        b"Fit" => DestinationKind::Fit,
        b"FitH" | b"FitBH" => DestinationKind::FitHorizontally,
        b"FitV" | b"FitBV" => DestinationKind::FitVertically,
        b"FitR" => DestinationKind::FitRectangle,
        b"XYZ" => DestinationKind::Xyz,
        _ => DestinationKind::Unknown,
    }
}

/// A four-number array as a [`Rect`], matching the forms module's reader.
pub(crate) fn rect_from_array(document: &Document, value: &Object) -> Result<Rect> {
    let resolved;
    let value = if matches!(value, Object::Reference(_)) {
        resolved = document.resolve(Some(value))?.unwrap_or(Object::Null);
        &resolved
    } else {
        value
    };
    let Some(items) = value.as_array() else {
        return Err(Error::malformed("/Rect is not an array"));
    };
    if items.len() != 4 {
        return Err(Error::malformed("/Rect does not hold four numbers"));
    }
    let mut coordinates = [0.0; 4];
    for (slot, item) in coordinates.iter_mut().zip(items) {
        let value = match item {
            Object::Reference(id) => document.with_object(*id, |object| Ok(object.as_real()))?,
            other => other.as_real(),
        };
        *slot = value.ok_or_else(|| Error::malformed("/Rect holds a number that is not"))?;
    }
    Ok(Rect::new(
        coordinates[0],
        coordinates[1],
        coordinates[2],
        coordinates[3],
    ))
}

/// Decode `%XX` escapes in a URI fragment component.
fn decode_percent(value: &str) -> String {
    let bytes = value.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%'
            && index + 2 < bytes.len()
            && let (Some(high), Some(low)) = (
                (bytes[index + 1] as char).to_digit(16),
                (bytes[index + 2] as char).to_digit(16),
            )
        {
            out.push((high * 16 + low) as u8);
            index += 3;
            continue;
        }
        out.push(bytes[index]);
        index += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}
