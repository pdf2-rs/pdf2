//! Complete file-specification dictionary details (§7.11.2.2, Table 44).
//!
//! [`EmbeddedFile`] and [`AssociatedFile`] keep their existing compact layout;
//! this module adds the parallel [`FileSpecDetails`] reader for the platform
//! entries (`/FS`, `/F`, `/UF`, `/DOS`, `/Mac`, `/Unix`), the `/ID` two-string
//! array, the `/V` volatile flag and the `/RF` related-files dictionary.

use alloc::borrow::Cow;
use alloc::string::String;
use alloc::vec::Vec;

use crate::caps;
use crate::document::{Document, ObjectSource};
use crate::error::{Error, Result};
use crate::navigate::{AssociatedFile, EmbeddedFile};
use crate::object::{Dictionary, Object, ObjectId};

/// Maximum text length of one file-specification string, matching the text cap.
const MAX_FILESPEC_TEXT_BYTES: usize = caps::MAX_TEXT_BYTES;
/// Maximum byte length of one `/ID` string.
const MAX_FILESPEC_ID_BYTES: usize = 64 * 1024;
/// Maximum related file-specification entries read across one `/RF` tree.
const MAX_FILESPEC_ENTRIES: usize = 4096;
/// Maximum `/RF` nesting depth accepted.
const MAX_FILESPEC_DEPTH: usize = 16;
/// Maximum copied `/ID` and text bytes retained across one file-specification
/// read, including all `/RF` related entries.
const MAX_FILESPEC_BYTES: usize = 8 * 1024 * 1024;

/// Per-call ceilings on related entries and copied bytes.
#[derive(Default)]
struct Budget {
    entries: usize,
    bytes: usize,
}

fn charge_bytes(budget: &mut Budget, bytes: usize) -> Result<()> {
    let what = "the copied file specification bytes";
    let limit = MAX_FILESPEC_BYTES;
    budget.bytes = budget
        .bytes
        .checked_add(bytes)
        .ok_or(Error::TooMany { what, limit })?;
    if budget.bytes > limit {
        return Err(Error::TooMany { what, limit });
    }
    Ok(())
}

/// Resolve an indirect reference without cloning a direct object, so direct
/// strings and arrays can be size-checked before they are copied.
fn shallow<'a, S: ObjectSource>(source: &S, value: &'a Object) -> Result<Cow<'a, Object>> {
    match value {
        Object::Reference(id) => Ok(Cow::Owned(source.get_object(*id)?)),
        other => Ok(Cow::Borrowed(other)),
    }
}

/// The typed entries of a file specification dictionary (§7.11.2.2, Table 44).
///
/// Read with [`Document::file_spec_detail`],
/// [`Document::embedded_file_details`] or [`Document::associated_file_details`].
/// Unknown entries, `/EF`, `/Desc` and `/AFRelationship` are left on the
/// dictionary and untouched by the authoring setters.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FileSpecDetails {
    /// The indirect object id of this file specification dictionary, when it
    /// was reached through a reference. Related entries keep their own target
    /// id here, so a caller can tell a reference from an inline dictionary.
    pub object: Option<ObjectId>,
    /// The `/FS` file-system name (`URL`, `DOS`, `Mac` or `Unix`).
    pub fs: Option<String>,
    /// The `/F` file specification string.
    pub f: Option<String>,
    /// The `/UF` Unicode file specification string.
    pub uf: Option<String>,
    /// The `/DOS` file specification string.
    pub dos: Option<String>,
    /// The `/Mac` file specification string.
    pub mac: Option<String>,
    /// The `/Unix` file specification string.
    pub unix: Option<String>,
    /// The `/ID` array's two byte strings.
    pub id: Option<[Vec<u8>; 2]>,
    /// The `/V` flag: `true` when the file is volatile, `false` when not,
    /// `None` when the entry is absent.
    pub volatile: Option<bool>,
    /// The `/RF` related file specifications, keyed by the `/EF` key they
    /// relate to (for example `F` or `UF`).
    pub related: Vec<RelatedFileSpec>,
}

/// One `/RF` related-files entry (§7.11.2.2, Table 44; §7.11.4.2).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RelatedFileSpec {
    /// The key under `/RF` (the corresponding `/EF` key, such as `F` or `UF`).
    pub key: String,
    /// The related file specifications in the array, in document order.
    pub files: Vec<FileSpecDetails>,
}

fn spec_text<S: ObjectSource>(
    source: &S,
    dict: &Dictionary,
    key: &[u8],
    budget: &mut Budget,
) -> Result<Option<String>> {
    let Some(value) = dict.get(key) else {
        return Ok(None);
    };
    let value = shallow(source, value)?;
    match value.as_ref() {
        Object::Null => Ok(None),
        Object::String(string) => {
            if string.as_bytes().len() > MAX_FILESPEC_TEXT_BYTES * 2 + 2 {
                return Err(Error::TooMany {
                    what: "a file specification string",
                    limit: MAX_FILESPEC_TEXT_BYTES,
                });
            }
            let text = caps::text(string)?;
            charge_bytes(budget, text.len())?;
            Ok(Some(text))
        }
        Object::Name(name) => {
            let text = caps::bytes(name)?;
            charge_bytes(budget, text.len())?;
            Ok(Some(text))
        }
        _ => Err(Error::malformed(
            "a file specification text entry must be a string",
        )),
    }
}

fn spec_fs<S: ObjectSource>(
    source: &S,
    dict: &Dictionary,
    budget: &mut Budget,
) -> Result<Option<String>> {
    let Some(value) = dict.get(b"FS") else {
        return Ok(None);
    };
    let value = shallow(source, value)?;
    match value.as_ref() {
        Object::Null => Ok(None),
        Object::Name(name) => {
            let text = caps::bytes(name)?;
            charge_bytes(budget, text.len())?;
            Ok(Some(text))
        }
        _ => Err(Error::malformed("a file specification /FS must be a name")),
    }
}

fn spec_id<S: ObjectSource>(
    source: &S,
    dict: &Dictionary,
    budget: &mut Budget,
) -> Result<Option<[Vec<u8>; 2]>> {
    let Some(value) = dict.get(b"ID") else {
        return Ok(None);
    };
    let value = shallow(source, value)?;
    let items = match value.as_ref() {
        Object::Null => return Ok(None),
        Object::Array(items) => items,
        _ => {
            return Err(Error::malformed(
                "a file specification /ID must be an array of two strings",
            ));
        }
    };
    if items.len() != 2 {
        return Err(Error::malformed(
            "a file specification /ID must be an array of two strings",
        ));
    }
    let mut out: [Vec<u8>; 2] = [Vec::new(), Vec::new()];
    for (index, item) in items.iter().enumerate() {
        let item = shallow(source, item)?;
        let Object::String(string) = item.as_ref() else {
            return Err(Error::malformed(
                "a file specification /ID entry must be a string",
            ));
        };
        let bytes = string.as_bytes();
        if bytes.len() > MAX_FILESPEC_ID_BYTES {
            return Err(Error::TooMany {
                what: "a file specification /ID string",
                limit: MAX_FILESPEC_ID_BYTES,
            });
        }
        charge_bytes(budget, bytes.len())?;
        out[index] = bytes.to_vec();
    }
    Ok(Some(out))
}

fn spec_volatile<S: ObjectSource>(source: &S, dict: &Dictionary) -> Result<Option<bool>> {
    let Some(value) = dict.get(b"V") else {
        return Ok(None);
    };
    match source.resolve_shallow(Some(value))? {
        None | Some(Object::Null) => Ok(None),
        Some(Object::Boolean(flag)) => Ok(Some(flag)),
        Some(_) => Err(Error::malformed(
            "a file specification /V must be a boolean",
        )),
    }
}

fn spec_related<S: ObjectSource>(
    source: &S,
    dict: &Dictionary,
    depth: usize,
    budget: &mut Budget,
) -> Result<Vec<RelatedFileSpec>> {
    let Some(value) = dict.get(b"RF") else {
        return Ok(Vec::new());
    };
    let value = shallow(source, value)?;
    let rf = match value.as_ref() {
        Object::Null => return Ok(Vec::new()),
        Object::Dictionary(rf) => rf,
        _ => {
            return Err(Error::malformed(
                "a file specification /RF must be a dictionary",
            ));
        }
    };
    if rf.len() > MAX_FILESPEC_ENTRIES {
        return Err(Error::TooMany {
            what: "a file specification /RF dictionary",
            limit: MAX_FILESPEC_ENTRIES,
        });
    }
    let mut related = Vec::with_capacity(rf.len());
    for (key, value) in rf.entries() {
        let key = caps::bytes(key)?;
        charge_bytes(budget, key.len())?;
        let entry = shallow(source, value)?;
        let items: &[Object] = match entry.as_ref() {
            Object::Null => &[],
            Object::Array(items) => items,
            _ => {
                return Err(Error::malformed(
                    "a file specification /RF entry must be a related files array",
                ));
            }
        };
        if items.len() > MAX_FILESPEC_ENTRIES {
            return Err(Error::TooMany {
                what: "a related files array",
                limit: MAX_FILESPEC_ENTRIES,
            });
        }
        let mut files = Vec::with_capacity(items.len());
        for item in items {
            let object = item.as_reference();
            let resolved = shallow(source, item)?;
            let Object::Dictionary(spec) = resolved.as_ref() else {
                return Err(Error::malformed(
                    "a related file specification must be a dictionary",
                ));
            };
            files.push(parse_file_spec(source, spec, object, depth + 1, budget)?);
        }
        related.push(RelatedFileSpec { key, files });
    }
    Ok(related)
}

fn parse_file_spec<S: ObjectSource>(
    source: &S,
    dict: &Dictionary,
    object: Option<ObjectId>,
    depth: usize,
    budget: &mut Budget,
) -> Result<FileSpecDetails> {
    if depth > MAX_FILESPEC_DEPTH {
        return Err(Error::malformed(
            "a file specification /RF chain is nested too deeply",
        ));
    }
    budget.entries = budget.entries.checked_add(1).ok_or(Error::TooMany {
        what: "related file specifications",
        limit: MAX_FILESPEC_ENTRIES,
    })?;
    if budget.entries > MAX_FILESPEC_ENTRIES {
        return Err(Error::TooMany {
            what: "related file specifications",
            limit: MAX_FILESPEC_ENTRIES,
        });
    }
    Ok(FileSpecDetails {
        object,
        fs: spec_fs(source, dict, budget)?,
        f: spec_text(source, dict, b"F", budget)?,
        uf: spec_text(source, dict, b"UF", budget)?,
        dos: spec_text(source, dict, b"DOS", budget)?,
        mac: spec_text(source, dict, b"Mac", budget)?,
        unix: spec_text(source, dict, b"Unix", budget)?,
        id: spec_id(source, dict, budget)?,
        volatile: spec_volatile(source, dict)?,
        related: spec_related(source, dict, depth, budget)?,
    })
}

impl Document {
    /// Read one `/Filespec` object's complete dictionary details (§7.11.2.2).
    ///
    /// A missing, deleted or non-dictionary object is refused, as are a
    /// malformed `/FS`, text entry, `/ID` length/type and `/V` type. `/RF`
    /// related specifications are followed to `MAX_FILESPEC_DEPTH` and capped
    /// at 4096 entries; each related entry keeps its object id when indirect.
    pub fn file_spec_detail(&self, id: ObjectId) -> Result<FileSpecDetails> {
        let Object::Dictionary(dict) = self.get_object(id)? else {
            return Err(Error::malformed("a file specification is not a dictionary"));
        };
        let mut budget = Budget::default();
        parse_file_spec(self, &dict, Some(id), 0, &mut budget)
    }

    /// The complete file-specification details of an embedded file read by
    /// [`Document::embedded_files`].
    ///
    /// Reads the `/Filespec` object named by the file's id through
    /// [`Document::file_spec_detail`].
    pub fn embedded_file_details(&self, file: &EmbeddedFile) -> Result<FileSpecDetails> {
        self.file_spec_detail(file.id)
    }

    /// The complete file-specification details of an associated file read by
    /// [`Document::associated_files`].
    ///
    /// Refuses an inline associated file whose `/Filespec` has no object id.
    pub fn associated_file_details(&self, file: &AssociatedFile) -> Result<FileSpecDetails> {
        let id = file.id.ok_or_else(|| {
            Error::malformed("an associated file /Filespec is not an indirect reference")
        })?;
        self.file_spec_detail(id)
    }
}
