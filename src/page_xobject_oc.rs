//! Page XObject optional-content membership (`/OC`, §8.11, Table 97).
//!
//! A page's effective `/Resources /XObject` dictionary may carry Image and
//! Form XObjects whose dictionaries have an `/OC` entry naming optional
//! content: an indirect reference to an optional content group (`/Type
//! /OCG`) or membership dictionary (`/Type /OCMD`), a direct OCG or OCMD
//! dictionary, or an array of those. [`Document::page_xobject_optional_content`]
//! reads the entry for every Image and Form XObject in dictionary order, and
//! [`crate::MutableDocument::set_page_xobject_optional_content`] and
//! [`crate::MutableDocument::clear_page_xobject_optional_content`] author the
//! entry on one named XObject resource.

use alloc::string::String;
use alloc::vec::Vec;

use crate::document::{Document, ObjectSource};
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId};
use crate::page_inventory::{
    MAX_RESOURCE_ENTRIES, check_entries, dict_name, name_text, resolve_subdict,
};

/// Most optional-content nodes (array containers, references and dictionaries)
/// one page's XObject `/OC` values may hold together.
pub const MAX_XOBJECT_OC_ENTRIES: usize = MAX_RESOURCE_ENTRIES;
/// Deepest nesting of `/OC` arrays accepted, counting the outermost array as
/// one level.
pub const MAX_XOBJECT_OC_DEPTH: usize = 16;
/// How many indirect references are followed while resolving one XObject
/// `/OC` value.
const MAX_XOBJECT_OC_REFERENCE_DEPTH: usize = 32;

/// One `/OC` optional-content value attached to a page XObject resource
/// (§8.11, Table 97).
#[derive(Debug, Clone, PartialEq)]
pub enum XObjectOptionalContent {
    /// An indirect reference to an optional content group dictionary
    /// (`/Type /OCG`). The id is the terminal object after following
    /// reference aliases.
    GroupReference(ObjectId),
    /// An indirect reference to an optional content membership dictionary
    /// (`/Type /OCMD`). The id is the terminal object after following
    /// reference aliases.
    MembershipReference(ObjectId),
    /// A direct optional content group dictionary, returned verbatim.
    Group(Dictionary),
    /// A direct optional content membership dictionary, returned verbatim.
    Membership(Dictionary),
    /// An array of optional-content entries, all of which must be visible for
    /// the XObject to be visible.
    Array(Vec<XObjectOptionalContent>),
}

/// One page XObject resource and its `/OC` optional-content value (§8.11,
/// Table 97).
#[derive(Debug, Clone, PartialEq)]
pub struct PageXObjectOptionalContent {
    /// Resource name in the page's effective `/Resources /XObject`.
    pub name: String,
    /// The XObject stream's indirect object id, when the resource entry is an
    /// indirect reference.
    pub object: Option<ObjectId>,
    /// The `/OC` value; `None` when the entry is absent or null.
    pub optional_content: Option<XObjectOptionalContent>,
}

/// Whether a dictionary is an OCG or an OCMD (§8.11.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum XObjectOcKind {
    Group,
    Membership,
}

/// Charge one parsed optional-content node against `budget`.
pub(crate) fn take_entry(budget: &mut usize) -> Result<()> {
    if *budget == 0 {
        return Err(Error::TooMany {
            what: "page XObject /OC entries",
            limit: MAX_XOBJECT_OC_ENTRIES,
        });
    }
    *budget -= 1;
    Ok(())
}

/// Follow indirect references with cycle and depth guards, also refusing an id
/// already being resolved on the enclosing path.
pub(crate) fn resolve_chain<S: ObjectSource + ?Sized>(
    source: &S,
    value: &Object,
    path: &[u32],
) -> Result<(Object, Vec<ObjectId>)> {
    let mut current = value.clone();
    let mut chain: Vec<ObjectId> = Vec::new();
    loop {
        match current {
            Object::Reference(raw_id) => {
                let id = source.canonical_id(raw_id);
                if path.contains(&id.number) || chain.iter().any(|seen| seen.number == id.number) {
                    return Err(Error::malformed(
                        "an XObject optional content reference cycle",
                    ));
                }
                if chain.len() >= MAX_XOBJECT_OC_REFERENCE_DEPTH {
                    return Err(Error::malformed(
                        "an XObject optional content reference chain is too deep",
                    ));
                }
                chain.push(id);
                current = source.get_object(id)?;
            }
            other => return Ok((other, chain)),
        }
    }
}

/// Classify an OCG or OCMD dictionary, or refuse a dictionary whose `/Type`
/// names anything else.
pub(crate) fn classify_dictionary<S: ObjectSource + ?Sized>(
    source: &S,
    dict: &Dictionary,
) -> Result<XObjectOcKind> {
    if dict.entries().len() > MAX_XOBJECT_OC_ENTRIES {
        return Err(Error::TooMany {
            what: "an XObject /OC dictionary's entries",
            limit: MAX_XOBJECT_OC_ENTRIES,
        });
    }
    if let Some(kind) = dict.get(b"Type") {
        let (resolved, _) = resolve_chain(source, kind, &[])?;
        return match resolved {
            Object::Name(name) if name.as_slice() == b"OCG" => Ok(XObjectOcKind::Group),
            Object::Name(name) if name.as_slice() == b"OCMD" => Ok(XObjectOcKind::Membership),
            _ => Err(Error::malformed(
                "an XObject /OC dictionary /Type must be OCG or OCMD",
            )),
        };
    }
    if dict.contains_key(b"OCGs") || dict.contains_key(b"VE") {
        Ok(XObjectOcKind::Membership)
    } else {
        Ok(XObjectOcKind::Group)
    }
}

impl Document {
    /// Read the `/OC` optional-content value of every Image and Form XObject
    /// in page `index`'s effective `/Resources /XObject` dictionary (§8.11,
    /// Table 97).
    ///
    /// Entries are returned in `/XObject` dictionary order, one per Image or
    /// Form XObject stream or dictionary, with `optional_content` `None` when
    /// `/OC` is absent or null. Other XObjects and non-dictionary entries are
    /// skipped. Inherited and indirect `/Resources` and `/XObject`
    /// dictionaries are followed.
    ///
    /// A reference `/OC` is followed through aliases to its terminal canonical
    /// id and must resolve to a dictionary whose `/Type`, when present, is
    /// `/OCG` (reported as [`XObjectOptionalContent::GroupReference`]) or
    /// `/OCMD` (reported as
    /// [`XObjectOptionalContent::MembershipReference`]); a dictionary without
    /// `/Type` counts as a membership when it carries `/OCGs` or `/VE` and as
    /// a group otherwise. A direct dictionary is validated the same way and
    /// returned verbatim as [`XObjectOptionalContent::Group`] or
    /// [`XObjectOptionalContent::Membership`]. Arrays may nest and contain
    /// references, direct dictionaries and nested arrays.
    ///
    /// Resource names must be non-empty and at most 4096 bytes, the `/XObject`
    /// map at most 4096 entries, one dictionary at most 4096 entries, and
    /// optional-content arrays may not nest deeper than
    /// [`MAX_XOBJECT_OC_DEPTH`] or hold more than [`MAX_XOBJECT_OC_ENTRIES`]
    /// nodes across the page's XObjects. Reference cycles and chains deeper
    /// than 32, missing referenced objects, a dictionary `/Type` other than OCG
    /// or OCMD, and other `/OC` values are refused, as are malformed resource
    /// dictionaries and an out-of-range page index.
    pub fn page_xobject_optional_content(
        &self,
        index: usize,
    ) -> Result<Vec<PageXObjectOptionalContent>> {
        self.with_page(index, |page| {
            let Some(xobjects) = resolve_subdict(
                self,
                page.resources.as_ref(),
                b"XObject",
                "a page /Resources /XObject dictionary",
            )?
            else {
                return Ok(Vec::new());
            };
            check_entries(xobjects.entries().len(), "page /XObject resource entries")?;
            let mut budget = MAX_XOBJECT_OC_ENTRIES;
            let mut out = Vec::new();
            for (raw_name, value) in xobjects.entries() {
                if raw_name.is_empty() {
                    return Err(Error::malformed(
                        "an XObject resource name must not be empty",
                    ));
                }
                let name = name_text(raw_name)?;
                let object = value.as_reference();
                let (resolved, _) = resolve_chain(self, value, &[])?;
                let dict = match &resolved {
                    Object::Stream(stream) => stream.dict(),
                    Object::Dictionary(dict) => dict,
                    _ => continue,
                };
                match dict_name(self, dict, b"Subtype")?.as_deref() {
                    Some("Image") | Some("Form") => {}
                    _ => continue,
                }
                let optional_content = match dict.get(b"OC") {
                    Some(value) => parse_oc_value(self, value, &mut budget)?,
                    None => None,
                };
                out.push(PageXObjectOptionalContent {
                    name,
                    object,
                    optional_content,
                });
            }
            Ok(out)
        })
    }
}

/// Parse one `/OC` value with the page-wide node budget, reporting null as
/// absent.
fn parse_oc_value<S: ObjectSource + ?Sized>(
    source: &S,
    value: &Object,
    budget: &mut usize,
) -> Result<Option<XObjectOptionalContent>> {
    let (resolved, chain) = resolve_chain(source, value, &[])?;
    if matches!(resolved, Object::Null) {
        return Ok(None);
    }
    let mut path = Vec::new();
    parse_resolved(source, resolved, chain, 1, budget, &mut path).map(Some)
}

fn parse_resolved<S: ObjectSource + ?Sized>(
    source: &S,
    resolved: Object,
    chain: Vec<ObjectId>,
    depth: usize,
    budget: &mut usize,
    path: &mut Vec<u32>,
) -> Result<XObjectOptionalContent> {
    let mark = path.len();
    path.extend(chain.iter().map(|id| id.number));
    let result = match resolved {
        Object::Array(items) => {
            if depth > MAX_XOBJECT_OC_DEPTH {
                Err(Error::malformed(
                    "an XObject /OC array is nested too deeply",
                ))
            } else {
                take_entry(budget)?;
                let mut parsed = Vec::with_capacity(items.len().min(MAX_XOBJECT_OC_ENTRIES));
                for item in &items {
                    let (resolved, item_chain) = resolve_chain(source, item, path)?;
                    parsed.push(parse_resolved(
                        source,
                        resolved,
                        item_chain,
                        depth + 1,
                        budget,
                        path,
                    )?);
                }
                Ok(XObjectOptionalContent::Array(parsed))
            }
        }
        Object::Dictionary(dict) => {
            take_entry(budget)?;
            classify_value(source, dict, &chain)
        }
        Object::Null => Err(Error::malformed(
            "an XObject /OC array entry must not be null",
        )),
        _ => Err(Error::malformed(
            "an XObject /OC must be an optional content reference, dictionary or array",
        )),
    };
    path.truncate(mark);
    result
}

fn classify_value<S: ObjectSource + ?Sized>(
    source: &S,
    dict: Dictionary,
    chain: &[ObjectId],
) -> Result<XObjectOptionalContent> {
    match classify_dictionary(source, &dict)? {
        XObjectOcKind::Group => match chain.last() {
            Some(id) => Ok(XObjectOptionalContent::GroupReference(*id)),
            None => Ok(XObjectOptionalContent::Group(dict)),
        },
        XObjectOcKind::Membership => match chain.last() {
            Some(id) => Ok(XObjectOptionalContent::MembershipReference(*id)),
            None => Ok(XObjectOptionalContent::Membership(dict)),
        },
    }
}
