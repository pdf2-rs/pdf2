//! AcroForm `/SV` seed-value dictionary read model (§12.7.3).
//!
//! A form field may carry an `/SV` entry naming a seed-value dictionary that
//! constrains how the field is filled or signed. The entries follow ISO
//! 32000-1 Table 234 (ISO 32000-2 Table 237): `/Ff` required-constraint bits,
//! the signature handler, sub-filter and digest-method lists, the minimum
//! parser capability, reasons, certification permission, timestamp server,
//! legal attestations, revocation and document-lock intent, named appearance,
//! and the nested certificate seed-value dictionary (ISO 32000-1 Table 235,
//! ISO 32000-2 Table 238).
//!
//! [`Document::field_seed_value`] reads one named field's dictionary. The
//! matching write methods live on [`crate::MutableDocument`]:
//! `set_field_seed_value` and `clear_field_seed_value`.

use alloc::string::String;
use alloc::vec::Vec;

use crate::document::Document;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object};

mod cert;
pub use cert::SeedValueCertificate;
pub(crate) use cert::hash_value_bytes;
pub(crate) use cert::validate_attribute_name;

/// Most entries accepted in one seed-value dictionary or seed-value array.
pub const MAX_SEED_VALUE_ENTRIES: usize = 4096;
/// Most bytes accepted for one text, name or byte string in a seed-value
/// dictionary.
pub const MAX_SEED_VALUE_BYTES: usize = 4096;
/// Defined `/Ff` bits of a seed-value dictionary: Filter (1), SubFilter (2),
/// V (3), Reasons (4), LegalAttestation (5), AddRevInfo (6), DigestMethod (7),
/// LockDocument (8) and AppearanceFilter (9).
pub const SEED_VALUE_FLAG_MASK: i64 = 0x1FF;
/// Defined, non-reserved `/Ff` bits of a certificate seed-value dictionary:
/// Subject (1), Issuer (2), OID (3), SubjectDN (4), KeyUsage (6) and URL (7).
/// Bit 5 is reserved.
pub const CERTIFICATE_SEED_VALUE_FLAG_MASK: i64 = 0x6F;

/// A form field's `/SV` seed-value dictionary (§12.7.3; Table 234/Table 237).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FieldSeedValue {
    /// `/Ff`: bit flags making the matching entries required constraints.
    pub flags: i64,
    /// `/Filter`: the signature handler name.
    pub filter: Option<String>,
    /// `/SubFilter`: acceptable signature encodings, in preference order.
    pub sub_filter: Vec<String>,
    /// `/DigestMethod`: acceptable digest algorithm names.
    pub digest_method: Vec<String>,
    /// `/V`: the minimum required seed-value parser capability (`1..=3`).
    pub version: Option<i64>,
    /// `/Cert`: the certificate seed-value dictionary (Table 235/Table 238).
    pub cert: Option<SeedValueCertificate>,
    /// `/Reasons`: acceptable reasons for signing.
    pub reasons: Vec<String>,
    /// `/MDP`: the `/P` permission value (`0..=3`) of the `/MDP` dictionary.
    pub mdp: Option<i64>,
    /// `/TimeStamp`: the timestamp-server dictionary.
    pub timestamp: Option<SeedValueTimestamp>,
    /// `/LegalAttestation`: acceptable legal attestation strings.
    pub legal_attestation: Vec<String>,
    /// `/AddRevInfo`: whether revocation information is required.
    pub add_rev_info: bool,
    /// `/LockDocument` (PDF 2.0): `true`, `false` or `auto`.
    pub lock_document: Option<String>,
    /// `/AppearanceFilter` (PDF 2.0): the named signature appearance.
    pub appearance_filter: Option<String>,
}

/// A seed-value dictionary's `/TimeStamp` dictionary (Table 234/Table 237).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SeedValueTimestamp {
    /// `/URL`: the ASCII URL of the RFC 3161 timestamping server.
    pub url: Option<String>,
    /// `/Ff`: whether signing requires a timestamp (`1`) or not (`0`).
    pub required: bool,
}

fn resolve_value(document: &Document, value: Option<&Object>) -> Result<Option<Object>> {
    match document.resolve_shallow(value)? {
        Some(Object::Null) | None => Ok(None),
        Some(other) => Ok(Some(other)),
    }
}

fn array_items(
    document: &Document,
    value: Option<&Object>,
    message: &'static str,
) -> Result<Option<Vec<Object>>> {
    let Some(value) = value else {
        return Ok(None);
    };
    crate::forms_lookup::check_array_entries(
        value,
        MAX_SEED_VALUE_ENTRIES,
        "a seed value array's entries",
    )?;
    match document.resolve_shallow(Some(value))? {
        Some(Object::Array(items)) => {
            if items.len() > MAX_SEED_VALUE_ENTRIES {
                return Err(Error::TooMany {
                    what: "a seed value array's entries",
                    limit: MAX_SEED_VALUE_ENTRIES,
                });
            }
            Ok(Some(items))
        }
        Some(Object::Null) | None => Ok(None),
        Some(_) => Err(Error::malformed(message)),
    }
}

fn read_dictionary(
    document: &Document,
    value: Option<&Object>,
    message: &'static str,
) -> Result<Option<Dictionary>> {
    match resolve_value(document, value)? {
        None => Ok(None),
        Some(Object::Dictionary(dict)) => {
            if dict.entries().len() > MAX_SEED_VALUE_ENTRIES {
                return Err(Error::TooMany {
                    what: "a seed value dictionary's entries",
                    limit: MAX_SEED_VALUE_ENTRIES,
                });
            }
            Ok(Some(dict))
        }
        Some(_) => Err(Error::malformed(message)),
    }
}

fn read_integer(
    document: &Document,
    value: Option<&Object>,
    message: &'static str,
) -> Result<Option<i64>> {
    match resolve_value(document, value)? {
        None => Ok(None),
        Some(Object::Integer(value)) => Ok(Some(value)),
        Some(_) => Err(Error::malformed(message)),
    }
}

fn read_boolean(
    document: &Document,
    value: Option<&Object>,
    message: &'static str,
) -> Result<Option<bool>> {
    match resolve_value(document, value)? {
        None => Ok(None),
        Some(Object::Boolean(value)) => Ok(Some(value)),
        Some(_) => Err(Error::malformed(message)),
    }
}

fn read_name(
    document: &Document,
    value: Option<&Object>,
    message: &'static str,
) -> Result<Option<String>> {
    match resolve_value(document, value)? {
        None => Ok(None),
        Some(Object::Name(name)) if !name.is_empty() => Ok(Some(crate::caps::bytes(&name)?)),
        Some(_) => Err(Error::malformed(message)),
    }
}

fn read_text(
    document: &Document,
    value: Option<&Object>,
    message: &'static str,
) -> Result<Option<String>> {
    match resolve_value(document, value)? {
        None => Ok(None),
        Some(Object::String(string)) => Ok(Some(crate::caps::text(&string)?)),
        Some(_) => Err(Error::malformed(message)),
    }
}

/// Validate one ASCII string entry: bounded text, no control characters, and
/// non-empty when the entry requires a value.
pub(crate) fn validate_ascii(text: &str, message: &'static str, allow_empty: bool) -> Result<()> {
    crate::caps::check_text(text)?;
    if !text.is_ascii() || (!allow_empty && text.is_empty()) || text.chars().any(char::is_control) {
        return Err(Error::malformed(message));
    }
    Ok(())
}

fn read_ascii(
    document: &Document,
    value: Option<&Object>,
    message: &'static str,
    allow_empty: bool,
) -> Result<Option<String>> {
    let Some(text) = read_text(document, value, message)? else {
        return Ok(None);
    };
    validate_ascii(&text, message, allow_empty)?;
    Ok(Some(text))
}

fn read_name_items(
    document: &Document,
    value: Option<&Object>,
    message: &'static str,
) -> Result<Vec<String>> {
    let Some(items) = array_items(document, value, message)? else {
        return Ok(Vec::new());
    };
    let mut out = Vec::with_capacity(items.len());
    for item in &items {
        match resolve_value(document, Some(item))? {
            None => {}
            Some(Object::Name(name)) if !name.is_empty() => {
                out.push(crate::caps::bytes(&name)?);
            }
            Some(_) => return Err(Error::malformed(message)),
        }
    }
    Ok(out)
}

fn read_text_items(
    document: &Document,
    value: Option<&Object>,
    message: &'static str,
) -> Result<Vec<String>> {
    let Some(items) = array_items(document, value, message)? else {
        return Ok(Vec::new());
    };
    let mut out = Vec::with_capacity(items.len());
    for item in &items {
        match resolve_value(document, Some(item))? {
            None => {}
            Some(Object::String(string)) => out.push(crate::caps::text(&string)?),
            Some(_) => return Err(Error::malformed(message)),
        }
    }
    Ok(out)
}

fn read_ascii_items(
    document: &Document,
    value: Option<&Object>,
    message: &'static str,
    allow_empty: bool,
) -> Result<Vec<String>> {
    let Some(items) = array_items(document, value, message)? else {
        return Ok(Vec::new());
    };
    let mut out = Vec::with_capacity(items.len());
    for item in &items {
        match resolve_value(document, Some(item))? {
            None => {}
            Some(Object::String(string)) => {
                let text = crate::caps::text(&string)?;
                validate_ascii(&text, message, allow_empty)?;
                out.push(text);
            }
            Some(_) => return Err(Error::malformed(message)),
        }
    }
    Ok(out)
}

fn read_byte_items(
    document: &Document,
    value: Option<&Object>,
    message: &'static str,
) -> Result<Vec<Vec<u8>>> {
    let Some(items) = array_items(document, value, message)? else {
        return Ok(Vec::new());
    };
    let mut out = Vec::with_capacity(items.len());
    for item in &items {
        match resolve_value(document, Some(item))? {
            None => {}
            Some(Object::String(string)) => {
                let bytes = string.as_bytes();
                if bytes.len() > MAX_SEED_VALUE_BYTES {
                    return Err(Error::TooMany {
                        what: "a seed value byte string",
                        limit: MAX_SEED_VALUE_BYTES,
                    });
                }
                out.push(bytes.to_vec());
            }
            Some(_) => return Err(Error::malformed(message)),
        }
    }
    Ok(out)
}

fn parse_timestamp(document: &Document, dict: &Dictionary) -> Result<SeedValueTimestamp> {
    let url = read_ascii(
        document,
        dict.get(b"URL"),
        "a timestamp dictionary /URL must be a non-empty ASCII URL",
        false,
    )?;
    let required = match read_integer(
        document,
        dict.get(b"Ff"),
        "a timestamp dictionary /Ff must be an integer",
    )? {
        None | Some(0) => false,
        Some(1) => true,
        Some(_) => {
            return Err(Error::malformed(
                "a timestamp dictionary /Ff must be 0 or 1",
            ));
        }
    };
    Ok(SeedValueTimestamp { url, required })
}

fn parse_seed_value(document: &Document, dict: &Dictionary) -> Result<FieldSeedValue> {
    match resolve_value(document, dict.get(b"Type"))? {
        None => {}
        Some(Object::Name(name)) if name.as_slice() == b"SV" => {}
        Some(_) => {
            return Err(Error::malformed("a field /SV /Type must be the name /SV"));
        }
    }
    const FLAGS: &str = "a seed value /Ff must be an integer";
    let flags = read_integer(document, dict.get(b"Ff"), FLAGS)?.unwrap_or(0);
    if flags < 0 || flags & !SEED_VALUE_FLAG_MASK != 0 {
        return Err(Error::malformed(
            "a seed value /Ff has reserved flag bits set",
        ));
    }
    let filter = read_name(
        document,
        dict.get(b"Filter"),
        "a seed value /Filter must be a name",
    )?;
    let sub_filter = read_name_items(
        document,
        dict.get(b"SubFilter"),
        "a seed value /SubFilter must be an array of names",
    )?;
    let digest_method = read_name_items(
        document,
        dict.get(b"DigestMethod"),
        "a seed value /DigestMethod must be an array of names",
    )?;
    let version = read_integer(
        document,
        dict.get(b"V"),
        "a seed value /V must be an integer",
    )?;
    if let Some(version) = version
        && !(1..=3).contains(&version)
    {
        return Err(Error::malformed("a seed value /V must be 1, 2 or 3"));
    }
    let cert = match read_dictionary(
        document,
        dict.get(b"Cert"),
        "a seed value /Cert must be a dictionary",
    )? {
        Some(cert) => Some(cert::parse_certificate(document, &cert)?),
        None => None,
    };
    let reasons = read_text_items(
        document,
        dict.get(b"Reasons"),
        "a seed value /Reasons must be an array of text strings",
    )?;
    let mdp = match read_dictionary(
        document,
        dict.get(b"MDP"),
        "a seed value /MDP must be a dictionary",
    )? {
        Some(mdp) => match read_integer(
            document,
            mdp.get(b"P"),
            "a seed value /MDP /P must be an integer",
        )? {
            None => None,
            Some(value) if (0..=3).contains(&value) => Some(value),
            Some(_) => {
                return Err(Error::malformed(
                    "a seed value /MDP /P must be 0, 1, 2 or 3",
                ));
            }
        },
        None => None,
    };
    let timestamp = match read_dictionary(
        document,
        dict.get(b"TimeStamp"),
        "a seed value /TimeStamp must be a dictionary",
    )? {
        Some(timestamp) => Some(parse_timestamp(document, &timestamp)?),
        None => None,
    };
    let legal_attestation = read_text_items(
        document,
        dict.get(b"LegalAttestation"),
        "a seed value /LegalAttestation must be an array of text strings",
    )?;
    let add_rev_info = read_boolean(
        document,
        dict.get(b"AddRevInfo"),
        "a seed value /AddRevInfo must be a boolean",
    )?
    .unwrap_or(false);
    let lock_document = read_name(
        document,
        dict.get(b"LockDocument"),
        "a seed value /LockDocument must be a name",
    )?;
    if let Some(lock) = &lock_document
        && !matches!(lock.as_str(), "true" | "false" | "auto")
    {
        return Err(Error::malformed(
            "a seed value /LockDocument must be /true, /false or /auto",
        ));
    }
    let appearance_filter = read_text(
        document,
        dict.get(b"AppearanceFilter"),
        "a seed value /AppearanceFilter must be a text string",
    )?;
    Ok(FieldSeedValue {
        flags,
        filter,
        sub_filter,
        digest_method,
        version,
        cert,
        reasons,
        mdp,
        timestamp,
        legal_attestation,
        add_rev_info,
        lock_document,
        appearance_filter,
    })
}

impl Document {
    /// Read the `/SV` seed-value dictionary of the form field `name`
    /// (§12.7.3; ISO 32000-1 Table 234, ISO 32000-2 Table 237).
    ///
    /// Returns `None` when the field has no `/SV` (or its value is `null`). A
    /// missing field is [`Error::Form`]; indirect entries are resolved, a
    /// `/Type` other than `/SV` or a mismatched entry type is refused as
    /// malformed, and arrays and dictionaries past
    /// [`MAX_SEED_VALUE_ENTRIES`] entries or strings past
    /// [`MAX_SEED_VALUE_BYTES`] bytes are refused with [`Error::TooMany`].
    pub fn field_seed_value(&self, name: &str) -> Result<Option<FieldSeedValue>> {
        let field = crate::forms::field(self, name)?
            .ok_or_else(|| Error::form(alloc::format!("no field named `{name}`")))?;
        let Some(id) = crate::forms::field_write_id(&field, None)? else {
            return Ok(None);
        };
        let object = self.get_object(id)?;
        let dict = object
            .as_dict()
            .ok_or_else(|| Error::malformed("the field's object is not a dictionary"))?;
        let Some(value) = dict.get(b"SV") else {
            return Ok(None);
        };
        let Some(seed) = read_dictionary(self, Some(value), "a field /SV must be a dictionary")?
        else {
            return Ok(None);
        };
        parse_seed_value(self, &seed).map(Some)
    }
}
