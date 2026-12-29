//! Complete file-specification dictionary authoring (§7.11.2.2, Table 44).
//!
//! The setters replace `/FS`, `/ID`, `/V` and `/RF` while preserving `/F`,
//! `/UF`, `/DOS`, `/Mac`, `/Unix`, `/EF`, `/Desc`, `/AFRelationship` and every
//! unmodelled entry.

use alloc::vec::Vec;

use super::attachment_edit::{catalog_state, embedded_entries};
use crate::caps;
use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::file_spec_details::{FileSpecDetails, RelatedFileSpec};
use crate::navigate::AssociatedFile;
use crate::object::{Dictionary, Object, ObjectId, PdfString};

/// Maximum text length of one file-specification string.
const MAX_FILESPEC_TEXT_BYTES: usize = caps::MAX_TEXT_BYTES;
/// Maximum byte length of one `/ID` string.
const MAX_FILESPEC_ID_BYTES: usize = 64 * 1024;
/// Maximum related file-specification entries validated across one `/RF` tree.
const MAX_FILESPEC_ENTRIES: usize = 4096;
/// Maximum `/RF` nesting depth accepted.
const MAX_FILESPEC_DEPTH: usize = 16;

fn pdf_text(text: &str) -> Object {
    let mut string = PdfString::literal(Vec::new());
    string.set_text_value(text);
    Object::String(string)
}

fn validate_fs(fs: Option<&str>) -> Result<()> {
    let Some(name) = fs else {
        return Ok(());
    };
    if name.is_empty() {
        return Err(Error::malformed(
            "a file specification /FS must not be empty",
        ));
    }
    if name.len() > MAX_FILESPEC_TEXT_BYTES {
        return Err(Error::TooMany {
            what: "a file specification /FS",
            limit: MAX_FILESPEC_TEXT_BYTES,
        });
    }
    caps::check_text(name)?;
    if !matches!(name, "URL" | "DOS" | "Mac" | "Unix") {
        return Err(Error::malformed(
            "a file specification /FS must be URL, DOS, Mac or Unix",
        ));
    }
    Ok(())
}

fn validate_fields(details: &FileSpecDetails) -> Result<()> {
    validate_fs(details.fs.as_deref())?;
    for text in [
        details.f.as_deref(),
        details.uf.as_deref(),
        details.dos.as_deref(),
        details.mac.as_deref(),
        details.unix.as_deref(),
    ]
    .into_iter()
    .flatten()
    {
        caps::check_text(text)?;
    }
    if let Some(id) = &details.id {
        for part in id {
            if part.len() > MAX_FILESPEC_ID_BYTES {
                return Err(Error::TooMany {
                    what: "a file specification /ID string",
                    limit: MAX_FILESPEC_ID_BYTES,
                });
            }
        }
    }
    Ok(())
}

fn validate_related(
    edit: &MutableDocument,
    related: &[RelatedFileSpec],
    depth: usize,
    budget: &mut usize,
) -> Result<()> {
    if depth > MAX_FILESPEC_DEPTH {
        return Err(Error::malformed(
            "a file specification /RF chain is nested too deeply",
        ));
    }
    if related.len() > MAX_FILESPEC_ENTRIES {
        return Err(Error::TooMany {
            what: "a file specification /RF dictionary",
            limit: MAX_FILESPEC_ENTRIES,
        });
    }
    for (index, entry) in related.iter().enumerate() {
        if entry.key.is_empty() {
            return Err(Error::malformed(
                "a file specification /RF key must not be empty",
            ));
        }
        caps::check_text(&entry.key)?;
        if related[..index]
            .iter()
            .any(|previous| previous.key == entry.key)
        {
            return Err(Error::malformed("a file specification /RF key is repeated"));
        }
        if entry.files.len() > MAX_FILESPEC_ENTRIES {
            return Err(Error::TooMany {
                what: "a related files array",
                limit: MAX_FILESPEC_ENTRIES,
            });
        }
        for file in &entry.files {
            *budget += 1;
            if *budget > MAX_FILESPEC_ENTRIES {
                return Err(Error::TooMany {
                    what: "related file specifications",
                    limit: MAX_FILESPEC_ENTRIES,
                });
            }
            validate_fields(file)?;
            if let Some(id) = file.object {
                let Object::Dictionary(_) = edit.get_object(id)? else {
                    return Err(Error::malformed(
                        "a related file specification reference is not a dictionary",
                    ));
                };
            } else {
                validate_related(edit, &file.related, depth + 1, budget)?;
            }
        }
    }
    Ok(())
}

fn write_id(id: &[Vec<u8>; 2]) -> Object {
    Object::Array(
        id.iter()
            .map(|part| Object::hex_string(part.clone()))
            .collect(),
    )
}

fn write_related(related: &[RelatedFileSpec]) -> Object {
    let mut rf = Dictionary::new();
    for entry in related {
        let items = entry
            .files
            .iter()
            .map(|file| match file.object {
                Some(id) => Object::Reference(id),
                None => inline_spec(file),
            })
            .collect();
        rf.insert(entry.key.as_bytes().to_vec(), Object::Array(items));
    }
    Object::Dictionary(rf)
}

fn inline_spec(details: &FileSpecDetails) -> Object {
    let mut spec = Dictionary::new();
    spec.insert("Type", Object::name("Filespec"));
    if let Some(fs) = details.fs.as_deref() {
        spec.insert("FS", Object::name(fs));
    }
    for (key, value) in [
        (b"F".as_slice(), details.f.as_deref()),
        (b"UF", details.uf.as_deref()),
        (b"DOS", details.dos.as_deref()),
        (b"Mac", details.mac.as_deref()),
        (b"Unix", details.unix.as_deref()),
    ] {
        if let Some(text) = value {
            spec.insert(key.to_vec(), pdf_text(text));
        }
    }
    if let Some(id) = &details.id {
        spec.insert("ID", write_id(id));
    }
    if let Some(flag) = details.volatile {
        spec.insert("V", Object::Boolean(flag));
    }
    if !details.related.is_empty() {
        spec.insert("RF", write_related(&details.related));
    }
    Object::Dictionary(spec)
}

fn apply_details(spec: &mut Dictionary, details: &FileSpecDetails) {
    match details.fs.as_deref() {
        Some(fs) => {
            spec.insert("FS", Object::name(fs));
        }
        None => {
            spec.remove(b"FS");
        }
    }
    match &details.id {
        Some(id) => {
            spec.insert("ID", write_id(id));
        }
        None => {
            spec.remove(b"ID");
        }
    }
    match details.volatile {
        Some(flag) => {
            spec.insert("V", Object::Boolean(flag));
        }
        None => {
            spec.remove(b"V");
        }
    }
    if details.related.is_empty() {
        spec.remove(b"RF");
    } else {
        spec.insert("RF", write_related(&details.related));
    }
}

impl MutableDocument {
    /// Replace the `/FS`, `/ID`, `/V` and `/RF` entries of the `/Filespec`
    /// object `id` (§7.11.2.2, Table 44).
    ///
    /// The `/Filespec` must already be a dictionary. `/F`, `/UF`, `/DOS`,
    /// `/Mac`, `/Unix`, `/EF`, `/Desc`, `/AFRelationship` and unmodelled
    /// entries are preserved. `/FS` must be `URL`, `DOS`, `Mac` or `Unix`;
    /// strings are bounded by the text cap, `/ID` is an array of two bounded
    /// byte strings, and every `/RF` entry is a related files array whose
    /// indirect references must name existing file-specification dictionaries.
    /// Validation completes before the overlay changes; a refusal leaves the
    /// document unchanged.
    pub fn set_file_spec_details(&mut self, id: ObjectId, details: &FileSpecDetails) -> Result<()> {
        validate_fields(details)?;
        let mut budget = 0;
        validate_related(self, &details.related, 0, &mut budget)?;
        let mut spec = self
            .get_object(id)?
            .as_dict()
            .cloned()
            .ok_or_else(|| Error::malformed("a file specification is not a dictionary"))?;
        apply_details(&mut spec, details);
        self.set_object(id, Object::Dictionary(spec));
        Ok(())
    }

    /// Replace the `/FS`, `/ID`, `/V` and `/RF` entries of the embedded file
    /// named `name` (§7.11.2.2), keeping its `/EF` stream, `/Desc`,
    /// `/AFRelationship` and filename entries.
    ///
    /// Refuses an unknown attachment name, a malformed `/EmbeddedFiles` tree
    /// and every validation error of [`MutableDocument::set_file_spec_details`]
    /// without changing the overlay.
    pub fn set_embedded_file_details(
        &mut self,
        name: &str,
        details: &FileSpecDetails,
    ) -> Result<()> {
        let (_, _, names) = catalog_state(self)?;
        let entries = embedded_entries(self, &names)?;
        let spec_id = entries
            .iter()
            .find(|(existing, _)| existing == name)
            .map(|(_, id)| *id)
            .ok_or_else(|| Error::malformed("no attachment with that name"))?;
        self.set_file_spec_details(spec_id, details)
    }

    /// Replace the `/FS`, `/ID`, `/V` and `/RF` entries of an associated file's
    /// `/Filespec` (§7.11.2.2, §14.13), keeping its `/EF`, `/Desc`,
    /// `/AFRelationship` and filename entries.
    ///
    /// Refuses an inline associated file whose `/Filespec` has no object id and
    /// every validation error of [`MutableDocument::set_file_spec_details`]
    /// without changing the overlay.
    pub fn set_associated_file_details(
        &mut self,
        file: &AssociatedFile,
        details: &FileSpecDetails,
    ) -> Result<()> {
        let id = file.id.ok_or_else(|| {
            Error::malformed("an associated file /Filespec is not an indirect reference")
        })?;
        self.set_file_spec_details(id, details)
    }
}
