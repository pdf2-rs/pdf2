//! The trailer's `/Info` dictionary (§14.3.3).

use alloc::collections::BTreeMap;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use crate::date::PdfDate;
use crate::document::{Document, ObjectSource};
use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, PdfString};

/// The largest number of entries read from or written to `/Info`.
const MAX_INFO_ENTRIES: usize = 4096;

/// The keys this crate models explicitly; anything else is a custom entry.
const STANDARD_KEYS: &[&[u8]] = &[
    b"Title",
    b"Author",
    b"Subject",
    b"Keywords",
    b"Creator",
    b"Producer",
    b"CreationDate",
    b"ModDate",
    b"Trapped",
];

/// The standard fields of a document's `/Info` dictionary.
///
/// Every field is optional: writers include what they choose, and an absent
/// key stays `None` rather than an empty string.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DocumentInfo {
    /// `/Title`
    pub title: Option<String>,
    /// `/Author`
    pub author: Option<String>,
    /// `/Subject`
    pub subject: Option<String>,
    /// `/Keywords`
    pub keywords: Option<String>,
    /// `/Creator`
    pub creator: Option<String>,
    /// `/Producer`
    pub producer: Option<String>,
    /// `/CreationDate` as written, usually a `D:...` PDF date string.
    pub creation_date: Option<String>,
    /// `/ModDate` as written.
    pub modification_date: Option<String>,
}

/// The `/Trapped` value of a document's `/Info` dictionary (§14.3.3).
///
/// The PDF keyword is closed to the three names below; any other name or a
/// non-name value is refused by the readers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InfoTrapped {
    /// `/True` — the document has been trapped.
    True,
    /// `/False` — the document has not been trapped.
    False,
    /// `/Unknown` — the trapping status is unknown.
    Unknown,
}

impl InfoTrapped {
    /// The PDF name without the leading `/`: `True`, `False` or `Unknown`.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::True => "True",
            Self::False => "False",
            Self::Unknown => "Unknown",
        }
    }

    /// Parse one of the closed `/Trapped` names.
    ///
    /// Returns `None` for any other spelling, including a leading slash.
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "True" => Some(Self::True),
            "False" => Some(Self::False),
            "Unknown" => Some(Self::Unknown),
            _ => None,
        }
    }
}

/// Entries of the `/Info` dictionary beyond [`DocumentInfo`] (§14.3.3):
/// `/Trapped` and custom string entries.
///
/// Custom entries are keyed by their PDF name without the leading `/`; only
/// entries whose values are PDF text strings are exposed, matching
/// [`Document::info_fields`], which skips non-string entries. Names and values
/// are capped at 4096 bytes and the dictionary at 4096 entries on both read
/// and write.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct InfoExtras {
    /// `/Trapped`, when present.
    pub trapped: Option<InfoTrapped>,
    /// Non-standard keys whose values are text strings.
    pub entries: BTreeMap<String, String>,
}

fn check_info_entries(dict: &Dictionary) -> Result<()> {
    if dict.entries().len() > MAX_INFO_ENTRIES {
        return Err(Error::TooMany {
            what: "/Info entries",
            limit: MAX_INFO_ENTRIES,
        });
    }
    Ok(())
}

/// Resolve the trailer `/Info` entry to its dictionary, refusing a non-dict
/// and more than 4096 entries.
fn resolve_info_dict<S: ObjectSource + ?Sized>(
    source: &S,
    info: Option<&Object>,
) -> Result<Option<Dictionary>> {
    let Some(info) = info else {
        return Ok(None);
    };
    if let Object::Dictionary(dict) = info {
        check_info_entries(dict)?;
    }
    match source.resolve_shallow(Some(info))? {
        Some(Object::Dictionary(dict)) => {
            check_info_entries(&dict)?;
            Ok(Some(dict))
        }
        Some(Object::Null) | None => Ok(None),
        _ => Err(Error::malformed("/Info must be a dictionary")),
    }
}

fn read_fields(
    dict: &Dictionary,
    resolve: &mut impl FnMut(Option<&Object>) -> Result<Option<Object>>,
) -> Result<DocumentInfo> {
    let mut get = |key: &[u8]| -> Result<Option<String>> {
        let Some(value) = dict.get(key) else {
            return Ok(None);
        };
        match resolve(Some(value))? {
            Some(Object::String(string)) => Ok(Some(crate::caps::text(&string)?)),
            _ => Ok(None),
        }
    };
    Ok(DocumentInfo {
        title: get(b"Title")?,
        author: get(b"Author")?,
        subject: get(b"Subject")?,
        keywords: get(b"Keywords")?,
        creator: get(b"Creator")?,
        producer: get(b"Producer")?,
        creation_date: get(b"CreationDate")?,
        modification_date: get(b"ModDate")?,
    })
}

fn read_trapped(
    dict: &Dictionary,
    resolve: &mut impl FnMut(Option<&Object>) -> Result<Option<Object>>,
) -> Result<Option<InfoTrapped>> {
    let Some(value) = dict.get(b"Trapped") else {
        return Ok(None);
    };
    match resolve(Some(value))? {
        None | Some(Object::Null) => Ok(None),
        Some(Object::Name(name)) => match name.as_slice() {
            b"True" => Ok(Some(InfoTrapped::True)),
            b"False" => Ok(Some(InfoTrapped::False)),
            b"Unknown" => Ok(Some(InfoTrapped::Unknown)),
            _ => Err(Error::malformed(
                "/Trapped must be /True, /False or /Unknown",
            )),
        },
        Some(_) => Err(Error::malformed("/Trapped must be a name")),
    }
}

fn is_standard_key(key: &[u8]) -> bool {
    STANDARD_KEYS.contains(&key)
}

fn read_extras(
    dict: &Dictionary,
    resolve: &mut impl FnMut(Option<&Object>) -> Result<Option<Object>>,
) -> Result<InfoExtras> {
    let trapped = read_trapped(dict, resolve)?;
    let mut entries = BTreeMap::new();
    for (key, value) in dict.iter() {
        if is_standard_key(key) {
            continue;
        }
        let Some(Object::String(string)) = resolve(Some(value))? else {
            continue;
        };
        let name = crate::caps::bytes(key)?;
        let text = crate::caps::text(&string)?;
        entries.insert(name, text);
    }
    if entries.len() > MAX_INFO_ENTRIES {
        return Err(Error::TooMany {
            what: "/Info entries",
            limit: MAX_INFO_ENTRIES,
        });
    }
    Ok(InfoExtras { trapped, entries })
}

/// Read the standard `/Info` fields from a direct dictionary (the builder's
/// in-memory `/Info` object).
pub(crate) fn fields_from_dictionary(dict: &Dictionary) -> Result<DocumentInfo> {
    check_info_entries(dict)?;
    read_fields(dict, &mut |object| Ok(object.cloned()))
}

/// Read `/Trapped` and custom string entries from a direct dictionary.
pub(crate) fn extras_from_dictionary(dict: &Dictionary) -> Result<InfoExtras> {
    check_info_entries(dict)?;
    read_extras(dict, &mut |object| Ok(object.cloned()))
}

fn info_text_object(text: &str) -> Object {
    let mut string = PdfString::literal(Vec::new());
    string.set_text_value(text);
    Object::String(string)
}

/// Build the `/Info` dictionary the incremental editor and the new-document
/// writer both emit; only present fields are written, inputs are validated
/// and the entry ceiling is checked before the dictionary is constructed.
pub(crate) fn dictionary_with_extras(
    info: &DocumentInfo,
    extras: &InfoExtras,
) -> Result<Dictionary> {
    if extras.entries.len() > MAX_INFO_ENTRIES {
        return Err(Error::TooMany {
            what: "/Info entries",
            limit: MAX_INFO_ENTRIES,
        });
    }
    let text_fields = [
        (b"Title".as_slice(), &info.title),
        (b"Author".as_slice(), &info.author),
        (b"Subject".as_slice(), &info.subject),
        (b"Keywords".as_slice(), &info.keywords),
        (b"Creator".as_slice(), &info.creator),
        (b"Producer".as_slice(), &info.producer),
    ];
    let date_fields = [
        (b"CreationDate".as_slice(), &info.creation_date),
        (b"ModDate".as_slice(), &info.modification_date),
    ];
    let mut entry_count = extras.entries.len() + usize::from(extras.trapped.is_some());
    for (_, value) in text_fields {
        if let Some(text) = value {
            crate::caps::check_text(text)?;
            entry_count += 1;
        }
    }
    for (_, value) in date_fields {
        if let Some(text) = value {
            PdfDate::parse(text)?;
            entry_count += 1;
        }
    }
    for (key, value) in &extras.entries {
        validate_custom_key(key)?;
        crate::caps::check_text(value)?;
    }
    if entry_count > MAX_INFO_ENTRIES {
        return Err(Error::TooMany {
            what: "/Info entries",
            limit: MAX_INFO_ENTRIES,
        });
    }
    let mut dict = Dictionary::new();
    for (key, value) in text_fields {
        if let Some(text) = value {
            dict.insert(key.to_vec(), info_text_object(text));
        }
    }
    for (key, value) in date_fields {
        if let Some(text) = value {
            dict.insert(key.to_vec(), info_text_object(text));
        }
    }
    if let Some(trapped) = extras.trapped {
        dict.insert(
            "Trapped",
            Object::name(trapped.as_str().as_bytes().to_vec()),
        );
    }
    for (key, value) in &extras.entries {
        dict.insert(key.as_bytes().to_vec(), info_text_object(value));
    }
    Ok(dict)
}

fn validate_custom_key(key: &str) -> Result<()> {
    if key.is_empty() {
        return Err(Error::malformed("a custom /Info key must not be empty"));
    }
    if key.as_bytes().contains(&0) {
        return Err(Error::malformed("a custom /Info key must not contain NUL"));
    }
    let bytes = crate::caps::bytes(key.as_bytes())?;
    if is_standard_key(bytes.as_bytes()) {
        return Err(Error::malformed(
            "a custom /Info key must not be a standard key",
        ));
    }
    Ok(())
}

pub(crate) fn validate_entry(name: &str, value: Option<&str>) -> Result<()> {
    validate_custom_key(name)?;
    if let Some(value) = value {
        crate::caps::check_text(value)?;
    }
    Ok(())
}

impl Document {
    /// Read the trailer's `/Info` dictionary (§14.3.3).
    ///
    /// Returns `None` when the trailer has no `/Info` entry or it is `null`. A
    /// `/Info` object that is not a dictionary or has more than 4096 entries
    /// is refused as malformed; non-string entries are skipped and text fields
    /// are capped at 4096 bytes.
    pub fn info_fields(&self) -> Result<Option<DocumentInfo>> {
        let Some(dict) = resolve_info_dict(self, self.trailer().get(b"Info"))? else {
            return Ok(None);
        };
        read_fields(&dict, &mut |object| self.resolve_shallow(object)).map(Some)
    }

    /// Read `/Trapped` and custom string entries from the trailer's `/Info`
    /// dictionary (§14.3.3).
    ///
    /// Returns `None` when the trailer has no `/Info` entry or it is `null`.
    /// A non-dictionary `/Info`, more than 4096 entries, a non-name or unknown
    /// `/Trapped` name, a custom name over 4096 bytes or a text value over
    /// 4096 bytes is refused; non-string values of custom entries are skipped
    /// like [`Document::info_fields`].
    pub fn info_extras(&self) -> Result<Option<InfoExtras>> {
        let Some(dict) = resolve_info_dict(self, self.trailer().get(b"Info"))? else {
            return Ok(None);
        };
        read_extras(&dict, &mut |object| self.resolve_shallow(object)).map(Some)
    }

    /// Read the `/Trapped` entry of the trailer's `/Info` dictionary
    /// (§14.3.3).
    ///
    /// Returns `None` when `/Info` or `/Trapped` is absent or `null`; an
    /// unknown or non-name value is refused.
    pub fn info_trapped(&self) -> Result<Option<InfoTrapped>> {
        let Some(dict) = resolve_info_dict(self, self.trailer().get(b"Info"))? else {
            return Ok(None);
        };
        read_trapped(&dict, &mut |object| self.resolve_shallow(object))
    }
}

impl MutableDocument {
    fn current_info_dict(&self) -> Result<Option<Dictionary>> {
        let entry = self.current_info_entry();
        resolve_info_dict(self, entry.as_ref())
    }

    fn current_info_fields(&self) -> Result<DocumentInfo> {
        let Some(dict) = self.current_info_dict()? else {
            return Ok(DocumentInfo::default());
        };
        read_fields(&dict, &mut |object| {
            ObjectSource::resolve_shallow(self, object)
        })
    }

    fn current_info_extras(&self) -> Result<InfoExtras> {
        let Some(dict) = self.current_info_dict()? else {
            return Ok(InfoExtras::default());
        };
        read_extras(&dict, &mut |object| {
            ObjectSource::resolve_shallow(self, object)
        })
    }

    fn write_info(&mut self, fields: &DocumentInfo, extras: &InfoExtras) -> Result<()> {
        let dict = dictionary_with_extras(fields, extras)?;
        let id = self.try_add_object(Object::Dictionary(dict))?;
        self.set_current_info(id);
        Ok(())
    }

    /// Write the trailer's `/Info` dictionary (§14.3.3) through the overlay.
    ///
    /// Only present fields are written; `/CreationDate` and `/ModDate` are
    /// validated with [`crate::PdfDate::parse`] before being stored. Existing
    /// `/Trapped` and custom string entries are preserved when the standard
    /// fields are replaced. The new `/Info` reference is carried by the
    /// incremental trailer and replaces any base `/Info` on reopen. A refusal
    /// leaves the overlay unchanged.
    pub fn set_info_fields(&mut self, info: &DocumentInfo) -> Result<()> {
        let extras = self.current_info_extras()?;
        self.write_info(info, &extras)
    }

    /// Set or clear the `/Info` `/Trapped` entry (§14.3.3) through the
    /// overlay.
    ///
    /// Standard fields and custom entries are preserved; `None` removes
    /// `/Trapped`. Inputs are validated before the overlay changes.
    pub fn set_info_trapped(&mut self, trapped: Option<InfoTrapped>) -> Result<()> {
        let fields = self.current_info_fields()?;
        let mut extras = self.current_info_extras()?;
        extras.trapped = trapped;
        self.write_info(&fields, &extras)
    }

    /// Set or remove one custom string entry in the `/Info` dictionary
    /// (§14.3.3) through the overlay.
    ///
    /// `name` is the PDF name without the leading `/`; it must be non-empty,
    /// contain no NUL and not be a standard [`DocumentInfo`] or `/Trapped`
    /// key. `Some(value)` writes a text string capped at 4096 bytes and `None`
    /// removes the entry. Standard fields and other extras are preserved; a
    /// refusal leaves the overlay unchanged.
    pub fn set_info_entry(&mut self, name: &str, value: Option<&str>) -> Result<()> {
        validate_entry(name, value)?;
        let fields = self.current_info_fields()?;
        let mut extras = self.current_info_extras()?;
        match value {
            Some(value) => {
                extras.entries.insert(name.to_string(), value.to_string());
            }
            None => {
                extras.entries.remove(name);
            }
        }
        self.write_info(&fields, &extras)
    }

    /// Remove one custom string entry from the `/Info` dictionary.
    ///
    /// Equivalent to [`set_info_entry`](Self::set_info_entry) with `None`.
    pub fn remove_info_entry(&mut self, name: &str) -> Result<()> {
        self.set_info_entry(name, None)
    }

    /// Replace `/Trapped` and all custom string entries in the `/Info`
    /// dictionary, preserving the standard [`DocumentInfo`] fields.
    ///
    /// Validation matches [`set_info_entry`](Self::set_info_entry) plus the
    /// 4096-entry `/Info` ceiling; `InfoExtras::default()` clears them all. A
    /// refusal leaves the overlay unchanged.
    pub fn set_info_extras(&mut self, extras: &InfoExtras) -> Result<()> {
        let fields = self.current_info_fields()?;
        self.write_info(&fields, extras)
    }
}
