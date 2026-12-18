//! The document model: the page tree (§7.7.3) and XMP metadata (§14.3.2).
//!
//! The page tree is walked from the catalog's `/Pages` node. Attributes that
//! the standard marks as inheritable — `/MediaBox`, `/CropBox`, `/Rotate` and
//! `/Resources` — are carried down the walk and overridden where a node or page
//! states its own value, which is what makes "per-page boxes" correct for files
//! that state them once at the root.
//!
//! `/Count` is deliberately not trusted: it is a hint, and a wrong hint would
//! silently hide pages. Pages are counted by walking the tree (§7.7.3.2 says a
//! conforming reader shall not rely on `/Count`).

use crate::document::{Document, ObjectSource};
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId};
use alloc::collections::BTreeSet;
use alloc::vec;
use alloc::vec::Vec;

/// Deepest page tree accepted. Big documents nest a handful of levels; a
/// hostile file must produce an error rather than a stack overflow.
pub const MAX_PAGE_TREE_DEPTH: usize = 64;

/// A rectangle in PDF user space: `[x0 y0 x1 y1]`.
///
/// Coordinates are normalised so that `x0 <= x1` and `y0 <= y1`, because
/// writers disagree about the order of the corners.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    /// Left edge.
    pub x0: f64,
    /// Bottom edge.
    pub y0: f64,
    /// Right edge.
    pub x1: f64,
    /// Top edge.
    pub y1: f64,
}

impl Rect {
    /// A rectangle from its four coordinates.
    pub fn new(x0: f64, y0: f64, x1: f64, y1: f64) -> Self {
        Self {
            x0: if x0 <= x1 { x0 } else { x1 },
            y0: if y0 <= y1 { y0 } else { y1 },
            x1: if x1 >= x0 { x1 } else { x0 },
            y1: if y1 >= y0 { y1 } else { y0 },
        }
    }

    /// Width in user-space units.
    pub fn width(&self) -> f64 {
        self.x1 - self.x0
    }

    /// Height in user-space units.
    pub fn height(&self) -> f64 {
        self.y1 - self.y0
    }

    /// Read a box from a four-element array of numbers.
    pub fn from_array(items: &[Object]) -> Result<Self> {
        if items.len() != 4 {
            return Err(Error::Malformed {
                what: "a page box must be an array of four numbers",
                offset: None,
            });
        }
        let mut values = [0.0_f64; 4];
        for (slot, item) in values.iter_mut().zip(items) {
            *slot = match item {
                Object::Integer(value) => *value as f64,
                Object::Real(value) => *value,
                _ => {
                    return Err(Error::Malformed {
                        what: "a page box must be an array of four numbers",
                        offset: None,
                    });
                }
            };
        }
        Ok(Self::new(values[0], values[1], values[2], values[3]))
    }
}

/// The effective page boxes (§7.7.3.3) of one page.
///
/// `trim_box`, `bleed_box` and `art_box` default to the crop box when the page
/// and its ancestors state none, matching `media_box`/`crop_box` resolution.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PageBoxes {
    /// Effective `/MediaBox`.
    pub media_box: Option<Rect>,
    /// Effective `/CropBox` (defaults to the media box).
    pub crop_box: Option<Rect>,
    /// Effective `/TrimBox` (defaults to the crop box).
    pub trim_box: Option<Rect>,
    /// Effective `/BleedBox` (defaults to the crop box).
    pub bleed_box: Option<Rect>,
    /// Effective `/ArtBox` (defaults to the crop box).
    pub art_box: Option<Rect>,
}

/// One page, with every inheritable attribute already resolved.
#[derive(Debug, Clone, PartialEq)]
pub struct Page {
    /// The page object's id, absent when the page dictionary sits directly in
    /// its parent's `/Kids` array.
    pub id: Option<ObjectId>,
    /// Effective `/MediaBox`, required by the standard for every page.
    pub media_box: Option<Rect>,
    /// Effective `/CropBox`, which defaults to the media box.
    pub crop_box: Option<Rect>,
    /// Effective `/Rotate`, normalised to 0, 90, 180 or 270.
    pub rotate: i64,
    /// Effective `/Resources`.
    pub resources: Option<Dictionary>,
    /// Content stream ids, in the order they are painted.
    pub contents: Vec<ObjectId>,
}

impl Page {
    /// Whether this page's media box contains the point `(x, y)`.
    pub fn contains(&self, x: f64, y: f64) -> bool {
        match self.media_box {
            Some(rect) => x >= rect.x0 && x <= rect.x1 && y >= rect.y0 && y <= rect.y1,
            None => false,
        }
    }
}

/// Inheritable attributes carried down the page tree.
#[derive(Debug, Clone, Default)]
struct Inherited {
    media_box: Option<Rect>,
    crop_box: Option<Rect>,
    rotate: i64,
    resources: Option<Dictionary>,
}

impl Document {
    /// The page's effective media, crop, trim, bleed and art boxes
    /// (§7.7.3.3).
    ///
    /// `/TrimBox`, `/BleedBox` and `/ArtBox` are read from the page object and
    /// its `/Parent` chain (bounded to 64 levels); each defaults to the page's
    /// crop box when neither the page nor an ancestor states it.
    pub fn page_boxes(&self, page: &Page) -> Result<PageBoxes> {
        let (mut trim, mut bleed, mut art) = (None, None, None);
        if let Some(id) = page.id {
            let mut current = Some(id);
            for _ in 0..64 {
                let Some(object_id) = current else {
                    break;
                };
                let Object::Dictionary(dict) = self.get_object(object_id)? else {
                    break;
                };
                if trim.is_none() {
                    trim = box_of(self, &dict, b"TrimBox")?;
                }
                if bleed.is_none() {
                    bleed = box_of(self, &dict, b"BleedBox")?;
                }
                if art.is_none() {
                    art = box_of(self, &dict, b"ArtBox")?;
                }
                if trim.is_some() && bleed.is_some() && art.is_some() {
                    break;
                }
                current = dict.get(b"Parent").and_then(Object::as_reference);
            }
        }
        Ok(PageBoxes {
            media_box: page.media_box,
            crop_box: page.crop_box,
            trim_box: trim.or(page.crop_box),
            bleed_box: bleed.or(page.crop_box),
            art_box: art.or(page.crop_box),
        })
    }

    /// The catalog dictionary.
    pub fn catalog_dict(&self) -> Result<Dictionary> {
        match self.catalog()? {
            Object::Dictionary(dict) => Ok(dict),
            _ => Err(Error::Malformed {
                what: "catalog /Root is not a dictionary",
                offset: None,
            }),
        }
    }

    /// Walk the page tree and return every page in document order.
    ///
    /// The walk is cached on the document after the first call, so repeated
    /// lookups do not re-clone every page's resources.
    pub fn pages(&self) -> Result<Vec<Page>> {
        self.with_pages(|pages| pages.to_vec())
    }

    /// Number of pages, counted by walking the tree rather than trusting
    /// `/Count`.
    pub fn page_count(&self) -> Result<usize> {
        self.with_pages(|pages| pages.len())
    }

    /// The `/Count` the page tree declares at its root, as written.
    ///
    /// A hint, not a fact: [`page_count`](Self::page_count) counts the leaves
    /// by walking, and the two disagreeing is a structural violation (§7.7.3.2)
    /// that only a checker can name — the walker deliberately ignores the hint
    /// so a wrong one cannot hide pages from a reader.
    pub fn declared_page_count(&self) -> Result<i64> {
        let catalog = self.catalog_dict()?;
        let pages = catalog
            .get(b"Pages")
            .ok_or(Error::malformed("catalog without /Pages"))?;
        let pages = self.resolve(Some(pages))?;
        let dict = match pages {
            Some(Object::Dictionary(dict)) => dict,
            _ => return Err(Error::malformed("the catalog's /Pages is not a dictionary")),
        };
        let count = match dict.get(b"Count") {
            Some(value) => self.resolve(Some(value))?,
            None => None,
        };
        match count {
            Some(Object::Integer(count)) => Ok(count),
            _ => Err(Error::malformed("the page tree root has no /Count integer")),
        }
    }

    /// The page at `index`, counting from zero.
    pub fn page(&self, index: usize) -> Result<Page> {
        self.with_pages(|pages| pages.get(index).cloned())?
            .ok_or(Error::Malformed {
                what: "page index is past the last page",
                offset: None,
            })
    }

    /// The page's `/UserUnit`, defaulting to `1.0` (7.7.3.4).
    ///
    /// Unlike `/MediaBox` and `/CropBox`, `/UserUnit` is not inheritable: only
    /// the page dictionary itself is consulted. A missing entry or a
    /// non-positive value gives `1.0`.
    pub fn page_user_unit(&self, page: &Page) -> Result<f64> {
        let Some(id) = page.id else {
            return Ok(1.0);
        };
        let Object::Dictionary(dictionary) = self.get_object(id)? else {
            return Ok(1.0);
        };
        let Some(value) = dictionary.get(b"UserUnit") else {
            return Ok(1.0);
        };
        let value = self.resolve(Some(value))?.and_then(|value| match value {
            Object::Real(value) => Some(value),
            Object::Integer(value) => Some(value as f64),
            _ => None,
        });
        Ok(match value {
            Some(value) if value.is_finite() && value > 0.0 => value,
            _ => 1.0,
        })
    }

    /// The decoded content of a page, with its streams joined by a newline.
    ///
    /// This is the input the content-stream interpreter takes.
    pub fn page_content(&self, page: &Page) -> Result<Vec<u8>> {
        if page.contents.is_empty() {
            return Ok(Vec::new());
        }
        if let [id] = page.contents.as_slice() {
            return self.stream_data(*id);
        }
        let mut ids = page.contents.iter();
        let Some(first) = ids.next() else {
            return Ok(Vec::new());
        };
        let limit = self.decoded_limit();
        let mut out = self.stream_data(*first)?;
        for id in ids {
            let next = self.stream_data(*id)?;
            let total = out.len().saturating_add(1).saturating_add(next.len());
            if total > limit {
                return Err(Error::Limit {
                    what: "page content",
                    limit,
                });
            }
            out.push(b'\n');
            out.extend_from_slice(&next);
        }
        Ok(out)
    }

    /// Whether the catalog carries an XMP `/Metadata` stream.
    pub fn has_metadata(&self) -> Result<bool> {
        crate::indirect::catalog_has_stream(self, b"Metadata")
    }

    /// The structured metadata fields read from the catalog's XMP packet.
    ///
    /// `None` when the document has no `/Metadata` stream; a packet larger
    /// than the bounded reader limit is refused.
    pub fn metadata_fields(&self) -> Result<Option<crate::metadata::XmpMetadata>> {
        let catalog = self.catalog_dict()?;
        let Some(metadata) = catalog.get(b"Metadata") else {
            return Ok(None);
        };
        let Some(Object::Stream(stream)) = self.resolve(Some(metadata))? else {
            return Err(Error::Malformed {
                what: "/Metadata must be a stream",
                offset: None,
            });
        };
        let packet = self.decode_stream_with_limit(&stream, crate::metadata::MAX_XMP_BYTES)?;
        crate::metadata::parse(&packet).map(Some)
    }

    /// The decoded XMP metadata packet, if the document has one.
    pub fn metadata(&self) -> Result<Option<Vec<u8>>> {
        let catalog = self.catalog_dict()?;
        let Some(metadata) = catalog.get(b"Metadata") else {
            return Ok(None);
        };
        match self.resolve(Some(metadata))? {
            Some(Object::Stream(stream)) => Ok(Some(
                self.decode_stream_with_limit(&stream, crate::metadata::MAX_XMP_BYTES)?,
            )),
            _ => Err(Error::Malformed {
                what: "/Metadata must be a stream",
                offset: None,
            }),
        }
    }
}
/// Walk the page tree of any object source and return every page in order.
pub(crate) fn pages_of<S: ObjectSource + ?Sized>(source: &S) -> Result<Vec<Page>> {
    let catalog = match source.get_object(source.root_id()?)? {
        Object::Dictionary(dict) => dict,
        _ => {
            return Err(Error::Malformed {
                what: "catalog /Root is not a dictionary",
                offset: None,
            });
        }
    };
    let root = catalog.get(b"Pages").ok_or(Error::Malformed {
        what: "catalog without /Pages",
        offset: None,
    })?;
    let mut pages = Vec::new();
    let mut visited = BTreeSet::new();
    collect_pages(
        source,
        root,
        &Inherited::default(),
        0,
        &mut visited,
        &mut pages,
    )?;
    Ok(pages)
}

fn collect_pages<S: ObjectSource + ?Sized>(
    source: &S,
    node: &Object,
    inherited: &Inherited,
    depth: usize,
    visited: &mut BTreeSet<ObjectId>,
    pages: &mut Vec<Page>,
) -> Result<()> {
    if depth > MAX_PAGE_TREE_DEPTH {
        return Err(Error::Malformed {
            what: "page tree is nested too deeply",
            offset: None,
        });
    }
    if pages.len() >= source.page_limit() {
        return Err(Error::TooMany {
            what: "the page tree",
            limit: source.page_limit(),
        });
    }
    let (dict, id) = match node {
        Object::Reference(id) => {
            // A node already on the walk path is a cycle. Recovery skips it
            // rather than refusing the whole tree: the pages reachable through
            // the rest of the tree are still readable, which is more than an
            // error would give. The `visited` set is what bounds the walk, so
            // skipping here cannot loop.
            if !visited.insert(*id) {
                return Ok(());
            }
            match source.get_object(*id)? {
                Object::Dictionary(dict) => (dict, Some(*id)),
                _ => {
                    return Err(Error::Malformed {
                        what: "page tree node is not a dictionary",
                        offset: None,
                    });
                }
            }
        }
        Object::Dictionary(dict) => (dict.clone(), None),
        _ => {
            return Err(Error::Malformed {
                what: "page tree node is not a dictionary or reference",
                offset: None,
            });
        }
    };

    let inherited = Inherited {
        media_box: box_of(source, &dict, b"MediaBox")?.or(inherited.media_box),
        crop_box: box_of(source, &dict, b"CropBox")?.or(inherited.crop_box),
        rotate: match dict.get(b"Rotate") {
            Some(rotate) => normalise_rotate(source, rotate)?,
            None => inherited.rotate,
        },
        resources: match dict.get(b"Resources") {
            Some(resources) => Some(resources_of(source, resources)?),
            None => inherited.resources.clone(),
        },
    };

    if let Some(kids) = dict.get(b"Kids") {
        // Only the array itself may be indirect: the entries stay
        // references so that each page keeps its object id. A direct array
        // is iterated in place rather than cloned for every tree node.
        match kids {
            Object::Array(items) => {
                for kid in items {
                    collect_pages(source, kid, &inherited, depth + 1, visited, pages)?;
                }
            }
            Object::Reference(id) => match source.get_object(*id)? {
                Object::Array(items) => {
                    for kid in &items {
                        collect_pages(source, kid, &inherited, depth + 1, visited, pages)?;
                    }
                }
                _ => {
                    return Err(Error::Malformed {
                        what: "/Kids must be an array",
                        offset: None,
                    });
                }
            },
            _ => {
                return Err(Error::Malformed {
                    what: "/Kids must be an array",
                    offset: None,
                });
            }
        }
        return Ok(());
    }

    let type_value = match dict.get(b"Type") {
        Some(value) => source.resolve(Some(value))?,
        None => None,
    };
    let is_page = matches!(
        type_value.as_ref().and_then(Object::as_name),
        Some(name) if name == b"Page"
    ) || dict.contains_key(b"MediaBox")
        || inherited.media_box.is_some();
    if !is_page {
        return Err(Error::Malformed {
            what: "page tree node has neither /Kids nor /Type /Page",
            offset: None,
        });
    }
    let crop_box = inherited.crop_box.or(inherited.media_box);
    pages.push(Page {
        id,
        media_box: inherited.media_box,
        crop_box,
        rotate: inherited.rotate,
        resources: inherited.resources,
        contents: page_contents_of(source, &dict)?,
    });
    Ok(())
}

fn box_of<S: ObjectSource + ?Sized>(
    source: &S,
    dict: &Dictionary,
    key: &[u8],
) -> Result<Option<Rect>> {
    let Some(value) = dict.get(key) else {
        return Ok(None);
    };
    let resolved_array;
    let items: &[Object] = match value {
        Object::Array(items) => items.as_slice(),
        Object::Reference(_) => {
            resolved_array = match source.resolve(Some(value))? {
                Some(Object::Array(items)) => items,
                _ => {
                    return Err(Error::Malformed {
                        what: "a page box must be an array of four numbers",
                        offset: None,
                    });
                }
            };
            resolved_array.as_slice()
        }
        _ => {
            return Err(Error::Malformed {
                what: "a page box must be an array of four numbers",
                offset: None,
            });
        }
    };
    if items.len() != 4 {
        return Err(Error::Malformed {
            what: "a page box must be an array of four numbers",
            offset: None,
        });
    }
    let mut values = [0.0_f64; 4];
    for (slot, item) in values.iter_mut().zip(items) {
        *slot = match item {
            Object::Integer(value) => *value as f64,
            Object::Real(value) => *value,
            _ => match source.resolve(Some(item))?.unwrap_or(Object::Null) {
                Object::Integer(value) => value as f64,
                Object::Real(value) => value,
                _ => {
                    return Err(Error::Malformed {
                        what: "a page box must be an array of four numbers",
                        offset: None,
                    });
                }
            },
        };
    }
    Ok(Some(Rect::new(values[0], values[1], values[2], values[3])))
}

fn resources_of<S: ObjectSource + ?Sized>(source: &S, resources: &Object) -> Result<Dictionary> {
    if let Object::Dictionary(dict) = resources
        && dict.entries().len() > 4096
    {
        return Err(Error::TooMany {
            what: "/Resources entries",
            limit: 4096,
        });
    }
    match source.resolve(Some(resources))?.unwrap_or(Object::Null) {
        Object::Dictionary(dict) => {
            if dict.entries().len() > 4096 {
                return Err(Error::TooMany {
                    what: "/Resources entries",
                    limit: 4096,
                });
            }
            Ok(dict)
        }
        _ => Err(Error::Malformed {
            what: "/Resources must be a dictionary",
            offset: None,
        }),
    }
}

/// `/Rotate` is a multiple of 90; normalise it into 0, 90, 180 or 270.
/// The entry is resolved first because a page or page-tree node may store
/// the integer indirectly.
fn normalise_rotate<S: ObjectSource + ?Sized>(source: &S, value: &Object) -> Result<i64> {
    let Some(resolved) = source.resolve(Some(value))? else {
        return Err(Error::Malformed {
            what: "/Rotate must be an integer",
            offset: None,
        });
    };
    normalise_rotate_value(&resolved)
}

fn normalise_rotate_value(value: &Object) -> Result<i64> {
    let value = match value {
        Object::Integer(value) => *value,
        _ => {
            return Err(Error::Malformed {
                what: "/Rotate must be an integer",
                offset: None,
            });
        }
    };
    if value % 90 != 0 {
        return Err(Error::Malformed {
            what: "/Rotate must be a multiple of 90",
            offset: None,
        });
    }
    Ok(((value % 360) + 360) % 360)
}

/// Content stream ids of a page: one reference or an array of references.
fn page_contents(dict: &Dictionary) -> Result<Vec<ObjectId>> {
    match dict.get(b"Contents") {
        None | Some(Object::Null) => Ok(Vec::new()),
        Some(Object::Reference(id)) => Ok(vec![*id]),
        Some(Object::Array(items)) => content_refs(items),
        Some(_) => Err(Error::Malformed {
            what: "/Contents must be a stream reference or an array",
            offset: None,
        }),
    }
}

/// A `/Contents` reference may itself point to an array of stream references;
/// resolve that case while leaving a single stream reference intact.
fn page_contents_of<S: ObjectSource + ?Sized>(
    source: &S,
    dict: &Dictionary,
) -> Result<Vec<ObjectId>> {
    if let Some(Object::Reference(_)) = dict.get(b"Contents")
        && let Ok(Some(Object::Array(items))) = source.resolve(dict.get(b"Contents"))
    {
        return content_refs(&items);
    }
    page_contents(dict)
}

fn content_refs(items: &[Object]) -> Result<Vec<ObjectId>> {
    if items.len() > 4096 {
        return Err(Error::TooMany {
            what: "page content streams",
            limit: 4096,
        });
    }
    let mut contents = Vec::with_capacity(items.len());
    for item in items {
        match item {
            Object::Reference(id) => contents.push(*id),
            _ => {
                return Err(Error::Malformed {
                    what: "/Contents array entries must be stream references",
                    offset: None,
                });
            }
        }
    }
    Ok(contents)
}

#[cfg(test)]
mod tests {
    use super::{Rect, normalise_rotate_value, page_contents};
    use crate::object::{Dictionary, Object, ObjectId};

    #[test]
    fn rectangles_normalise_their_corners() {
        let rect = Rect::new(10.0, 20.0, 0.0, 0.0);
        assert_eq!(
            rect,
            Rect {
                x0: 0.0,
                y0: 0.0,
                x1: 10.0,
                y1: 20.0
            }
        );
        assert_eq!(rect.width(), 10.0);
        assert_eq!(rect.height(), 20.0);
    }

    #[test]
    fn rectangles_read_integer_and_real_arrays() {
        let rect = Rect::from_array(&[
            Object::Integer(0),
            Object::Integer(0),
            Object::Real(612.5),
            Object::Integer(792),
        ])
        .expect("rectangle");
        assert_eq!(rect.x1, 612.5);
        assert_eq!(rect.y1, 792.0);
    }

    #[test]
    fn malformed_rectangles_are_errors() {
        assert!(Rect::from_array(&[Object::Integer(0), Object::Integer(0)]).is_err());
        assert!(
            Rect::from_array(&[
                Object::Integer(0),
                Object::Integer(0),
                Object::Integer(1),
                Object::name("top"),
            ])
            .is_err()
        );
    }

    #[test]
    fn rotations_are_normalised() {
        assert_eq!(normalise_rotate_value(&Object::Integer(0)).expect("0"), 0);
        assert_eq!(
            normalise_rotate_value(&Object::Integer(90)).expect("90"),
            90
        );
        assert_eq!(
            normalise_rotate_value(&Object::Integer(450)).expect("450"),
            90
        );
        assert_eq!(
            normalise_rotate_value(&Object::Integer(-90)).expect("-90"),
            270
        );
        assert_eq!(
            normalise_rotate_value(&Object::Integer(360)).expect("360"),
            0
        );
        assert!(normalise_rotate_value(&Object::Integer(45)).is_err());
        assert!(normalise_rotate_value(&Object::Real(90.0)).is_err());
    }

    #[test]
    fn contents_accept_one_reference_or_an_array() {
        let mut dict = Dictionary::new();
        assert!(page_contents(&dict).expect("absent").is_empty());

        dict.insert("Contents", Object::reference(ObjectId::new(4, 0)));
        assert_eq!(
            page_contents(&dict).expect("single"),
            vec![ObjectId::new(4, 0)]
        );

        dict.insert(
            "Contents",
            Object::array([
                Object::reference(ObjectId::new(4, 0)),
                Object::reference(ObjectId::new(5, 0)),
            ]),
        );
        assert_eq!(
            page_contents(&dict).expect("array"),
            vec![ObjectId::new(4, 0), ObjectId::new(5, 0)]
        );

        dict.insert("Contents", Object::Integer(1));
        assert!(page_contents(&dict).is_err());
    }
}
