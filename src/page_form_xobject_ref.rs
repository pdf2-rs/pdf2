//! Page `/Resources /XObject` Form XObject reference dictionaries
//! (§8.10.4, Table 97).
//!
//! A reference XObject is a Form XObject whose dictionary carries a `/Ref`
//! entry naming a page in another file: `/F` is the file specification,
//! `/Page` the non-negative zero-based page number and `/ID` optionally the
//! target file's two-string file identifier. [`Document::page_form_xobject_references`]
//! reads the references of every Form XObject in a page's effective
//! `/Resources /XObject` dictionary, and [`FormXObjectReference`] is the
//! parallel value used by
//! [`set_page_form_xobject_reference`](crate::MutableDocument::set_page_form_xobject_reference)
//! and
//! [`clear_page_form_xobject_reference`](crate::MutableDocument::clear_page_form_xobject_reference).

use alloc::string::String;
use alloc::vec::Vec;

use crate::caps;
use crate::document::{Document, ObjectSource};
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId};

/// Most entries accepted in a page `/XObject` resource dictionary, a Form
/// XObject dictionary or a reference dictionary.
pub(crate) const MAX_FORM_XOBJECT_ENTRIES: usize = 4096;
/// Most Form XObject references returned for one page.
pub(crate) const MAX_FORM_XOBJECT_REFERENCES: usize = 4096;
/// Longest `/F` file specification text accepted.
pub(crate) const MAX_FORM_XOBJECT_FILE_BYTES: usize = caps::MAX_TEXT_BYTES;
/// Longest `/ID` byte string accepted.
pub(crate) const MAX_FORM_XOBJECT_ID_BYTES: usize = 64 * 1024;
/// Most copied file and identifier bytes retained across one page read.
const MAX_FORM_XOBJECT_BYTES: usize = 8 * 1024 * 1024;
/// Deepest indirect reference chain followed for one value.
const MAX_REFERENCE_DEPTH: usize = 32;

/// One reference dictionary carried by a Form XObject on a page (§8.10.4,
/// Table 97).
///
/// Read with [`Document::page_form_xobject_references`]. The `name` and
/// `object` fields describe where the reference was found and are ignored by
/// [`set_page_form_xobject_reference`](crate::MutableDocument::set_page_form_xobject_reference),
/// which takes the resource name separately and writes only `file`, `page`
/// and `id`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormXObjectReference {
    /// Resource name of the Form XObject in the page's `/Resources /XObject`.
    pub name: String,
    /// The Form XObject stream's indirect object id, when indirect.
    pub object: Option<ObjectId>,
    /// `/F` file specification name, preferring `/UF` when `/F` is a
    /// file-specification dictionary.
    pub file: String,
    /// `/Page` zero-based page number; must be non-negative.
    pub page: i64,
    /// `/ID` the target file's two identifier strings, when present.
    pub id: Option<[Vec<u8>; 2]>,
}

impl FormXObjectReference {
    /// Build an authoring reference for `file`, `page` and optional `id`.
    ///
    /// `name` and `object` are left empty until the document reader fills
    /// them; the authoring setter uses only `file`, `page` and `id`.
    pub fn new(file: impl Into<String>, page: i64, id: Option<[Vec<u8>; 2]>) -> Self {
        Self {
            name: String::new(),
            object: None,
            file: file.into(),
            page,
            id,
        }
    }
}

/// Running total of copied reference strings for one page read.
#[derive(Default)]
struct Budget {
    bytes: usize,
}

fn charge_bytes(budget: &mut Budget, bytes: usize) -> Result<()> {
    let limit = MAX_FORM_XOBJECT_BYTES;
    budget.bytes = budget.bytes.checked_add(bytes).ok_or(Error::TooMany {
        what: "the copied Form XObject reference bytes",
        limit,
    })?;
    if budget.bytes > limit {
        return Err(Error::TooMany {
            what: "the copied Form XObject reference bytes",
            limit,
        });
    }
    Ok(())
}

/// Follow indirect references to their final value, refusing cycles and deep
/// chains. Returns the terminal reference id, when the value was indirect.
pub(crate) fn resolve_value<S: ObjectSource + ?Sized>(
    source: &S,
    value: &Object,
) -> Result<(Option<ObjectId>, Object)> {
    let mut current = value.clone();
    let mut last = None;
    let mut seen: Vec<u32> = Vec::new();
    loop {
        let Object::Reference(raw_id) = current else {
            return Ok((last, current));
        };
        let id = source.canonical_id(raw_id);
        if seen.contains(&id.number) {
            return Err(Error::malformed(
                "a cyclic indirect reference in a Form XObject",
            ));
        }
        if seen.len() >= MAX_REFERENCE_DEPTH {
            return Err(Error::malformed(
                "a Form XObject indirect reference chain is too deep",
            ));
        }
        seen.push(id.number);
        last = Some(id);
        current = source.get_object(id)?;
    }
}

/// The parsed `/F`, `/Page` and `/ID` entries of one reference dictionary.
pub(crate) struct ReferenceFields {
    pub(crate) file: String,
    pub(crate) page: i64,
    pub(crate) id: Option<[Vec<u8>; 2]>,
}

fn bounded_text(string: &crate::object::PdfString, what: &'static str) -> Result<String> {
    caps::text_named(string, what)
}

fn parse_file<S: ObjectSource + ?Sized>(
    source: &S,
    value: &Object,
    budget: &mut Budget,
) -> Result<String> {
    let (_, resolved) = resolve_value(source, value)?;
    let file = match resolved {
        Object::String(string) => {
            bounded_text(&string, "a Form XObject reference /F file specification")?
        }
        Object::Dictionary(dict) => {
            if dict.entries().len() > MAX_FORM_XOBJECT_ENTRIES {
                return Err(Error::TooMany {
                    what: "a Form XObject reference file specification dictionary's entries",
                    limit: MAX_FORM_XOBJECT_ENTRIES,
                });
            }
            let Some(entry) = dict.get(b"UF").or_else(|| dict.get(b"F")) else {
                return Err(Error::malformed(
                    "a Form XObject reference /F file specification has no name",
                ));
            };
            match resolve_value(source, entry)?.1 {
                Object::String(string) => {
                    bounded_text(&string, "a Form XObject reference /F file specification")?
                }
                _ => {
                    return Err(Error::malformed(
                        "a Form XObject reference file specification name must be a string",
                    ));
                }
            }
        }
        _ => {
            return Err(Error::malformed(
                "a Form XObject reference /F must be a file specification string or dictionary",
            ));
        }
    };
    if file.is_empty() {
        return Err(Error::malformed(
            "a Form XObject reference /F file specification must not be empty",
        ));
    }
    charge_bytes(budget, file.len())?;
    Ok(file)
}

fn parse_page<S: ObjectSource + ?Sized>(source: &S, dict: &Dictionary) -> Result<i64> {
    let Some(value) = dict.get(b"Page") else {
        return Err(Error::malformed(
            "a Form XObject reference is missing /Page",
        ));
    };
    match resolve_value(source, value)?.1 {
        Object::Integer(page) if page >= 0 => Ok(page),
        Object::Integer(_) => Err(Error::malformed(
            "a Form XObject reference /Page must be non-negative",
        )),
        _ => Err(Error::malformed(
            "a Form XObject reference /Page must be an integer",
        )),
    }
}

fn parse_id<S: ObjectSource + ?Sized>(
    source: &S,
    dict: &Dictionary,
    budget: &mut Budget,
) -> Result<Option<[Vec<u8>; 2]>> {
    let Some(value) = dict.get(b"ID") else {
        return Ok(None);
    };
    let (_, resolved) = resolve_value(source, value)?;
    let items = match resolved {
        Object::Null => return Ok(None),
        Object::Array(items) => items,
        _ => {
            return Err(Error::malformed(
                "a Form XObject reference /ID must be an array of two strings",
            ));
        }
    };
    if items.len() != 2 {
        return Err(Error::malformed(
            "a Form XObject reference /ID must be an array of two strings",
        ));
    }
    let mut out: [Vec<u8>; 2] = [Vec::new(), Vec::new()];
    for (index, item) in items.iter().enumerate() {
        let string = match resolve_value(source, item)?.1 {
            Object::String(string) => string,
            _ => {
                return Err(Error::malformed(
                    "a Form XObject reference /ID entry must be a string",
                ));
            }
        };
        let bytes = string.as_bytes();
        if bytes.len() > MAX_FORM_XOBJECT_ID_BYTES {
            return Err(Error::TooMany {
                what: "a Form XObject reference /ID string",
                limit: MAX_FORM_XOBJECT_ID_BYTES,
            });
        }
        charge_bytes(budget, bytes.len())?;
        out[index] = bytes.to_vec();
    }
    Ok(Some(out))
}

/// Parse and validate the fields of one reference dictionary.
pub(crate) fn parse_reference_fields<S: ObjectSource + ?Sized>(
    source: &S,
    dict: &Dictionary,
) -> Result<ReferenceFields> {
    if dict.entries().len() > MAX_FORM_XOBJECT_ENTRIES {
        return Err(Error::TooMany {
            what: "a Form XObject reference dictionary's entries",
            limit: MAX_FORM_XOBJECT_ENTRIES,
        });
    }
    let mut budget = Budget::default();
    let file = match dict.get(b"F") {
        Some(value) => parse_file(source, value, &mut budget)?,
        None => {
            return Err(Error::malformed(
                "a Form XObject reference dictionary is missing /F",
            ));
        }
    };
    let page = parse_page(source, dict)?;
    let id = parse_id(source, dict, &mut budget)?;
    Ok(ReferenceFields { file, page, id })
}

fn is_form_xobject<S: ObjectSource + ?Sized>(source: &S, dict: &Dictionary) -> Result<bool> {
    let Some(subtype) = dict.get(b"Subtype") else {
        return Ok(false);
    };
    Ok(matches!(
        resolve_value(source, subtype)?.1,
        Object::Name(name) if name.as_slice() == b"Form"
    ))
}

impl Document {
    /// Read every reference dictionary attached to page `index`'s Form
    /// XObjects (§8.10.4, Table 97).
    ///
    /// Entries are returned in page `/Resources /XObject` dictionary order,
    /// one per Form XObject carrying a `/Ref` entry. The effective page
    /// resources are used, so inherited and indirect `/Resources` and
    /// `/XObject` dictionaries are followed. Image and non-Form XObjects and
    /// Form XObjects without `/Ref` are skipped; a null `/Ref` counts as
    /// absent.
    ///
    /// Each `/Ref` must be a reference dictionary with a non-empty `/F` file
    /// specification string (or a file-specification dictionary whose `/UF`
    /// or `/F` name is a string) of at most 4096 bytes, a non-negative
    /// integer `/Page`, and an optional `/ID` array of exactly two strings of
    /// at most 64 KiB each. More than 4096 resource or reference entries,
    /// a cyclic or over-deep indirect reference, and more than 8 MiB of
    /// copied reference strings across the page are refused.
    pub fn page_form_xobject_references(&self, index: usize) -> Result<Vec<FormXObjectReference>> {
        self.with_page(index, |page| {
            let Some(resources) = page.resources.as_ref() else {
                return Ok(Vec::new());
            };
            let Some(xobject_value) = resources.get(b"XObject") else {
                return Ok(Vec::new());
            };
            let xobjects = match resolve_value(self, xobject_value)?.1 {
                Object::Null => return Ok(Vec::new()),
                Object::Dictionary(dict) => dict,
                _ => {
                    return Err(Error::malformed("a page /Resources /XObject dictionary"));
                }
            };
            if xobjects.entries().len() > MAX_FORM_XOBJECT_ENTRIES {
                return Err(Error::TooMany {
                    what: "page /XObject resource entries",
                    limit: MAX_FORM_XOBJECT_ENTRIES,
                });
            }
            let mut out: Vec<FormXObjectReference> = Vec::new();
            for (raw_name, value) in xobjects.iter() {
                if raw_name.is_empty() {
                    return Err(Error::malformed(
                        "a Form XObject resource name must not be empty",
                    ));
                }
                let name = caps::bytes(raw_name)?;
                let (object, resolved) = resolve_value(self, value)?;
                let Object::Stream(stream) = resolved else {
                    continue;
                };
                let dict = stream.dict();
                if !is_form_xobject(self, dict)? {
                    continue;
                }
                if dict.entries().len() > MAX_FORM_XOBJECT_ENTRIES {
                    return Err(Error::TooMany {
                        what: "a Form XObject dictionary's entries",
                        limit: MAX_FORM_XOBJECT_ENTRIES,
                    });
                }
                let Some(ref_value) = dict.get(b"Ref") else {
                    continue;
                };
                let resolved = resolve_value(self, ref_value)?.1;
                let ref_dict = match resolved {
                    Object::Null => continue,
                    Object::Dictionary(dict) => dict,
                    _ => {
                        return Err(Error::malformed(
                            "a Form XObject /Ref must be a reference dictionary",
                        ));
                    }
                };
                if out.len() >= MAX_FORM_XOBJECT_REFERENCES {
                    return Err(Error::TooMany {
                        what: "Form XObject references",
                        limit: MAX_FORM_XOBJECT_REFERENCES,
                    });
                }
                let fields = parse_reference_fields(self, &ref_dict)?;
                out.push(FormXObjectReference {
                    name: name.clone(),
                    object,
                    file: fields.file,
                    page: fields.page,
                    id: fields.id,
                });
            }
            Ok(out)
        })
    }
}

/// Validate every field of a reference before the document changes.
pub(crate) fn validate_reference(reference: &FormXObjectReference) -> Result<()> {
    if reference.file.is_empty() {
        return Err(Error::malformed(
            "a Form XObject reference /F file specification must not be empty",
        ));
    }
    if reference.file.len() > MAX_FORM_XOBJECT_FILE_BYTES {
        return Err(Error::TooMany {
            what: "a Form XObject reference /F file specification",
            limit: MAX_FORM_XOBJECT_FILE_BYTES,
        });
    }
    caps::check_text(&reference.file)?;
    if reference.page < 0 {
        return Err(Error::malformed(
            "a Form XObject reference /Page must be non-negative",
        ));
    }
    if let Some(id) = &reference.id {
        for part in id {
            if part.len() > MAX_FORM_XOBJECT_ID_BYTES {
                return Err(Error::TooMany {
                    what: "a Form XObject reference /ID string",
                    limit: MAX_FORM_XOBJECT_ID_BYTES,
                });
            }
        }
    }
    Ok(())
}

/// Build a reference dictionary from validated fields.
pub(crate) fn reference_dictionary(reference: &FormXObjectReference) -> Result<Dictionary> {
    validate_reference(reference)?;
    let mut dict = Dictionary::new();
    let mut file = crate::object::PdfString::literal(Vec::new());
    file.set_text_value(&reference.file);
    dict.insert("F", Object::String(file));
    dict.insert("Page", Object::Integer(reference.page));
    if let Some(id) = &reference.id {
        dict.insert(
            "ID",
            Object::Array(
                id.iter()
                    .cloned()
                    .map(|bytes| Object::String(crate::object::PdfString::literal(bytes)))
                    .collect(),
            ),
        );
    }
    Ok(dict)
}
