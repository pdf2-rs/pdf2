//! Certificate seed-value dictionary read model (Table 235/Table 238).

use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::vec::Vec;

use super::{
    CERTIFICATE_SEED_VALUE_FLAG_MASK, MAX_SEED_VALUE_BYTES, MAX_SEED_VALUE_ENTRIES, array_items,
    read_ascii, read_ascii_items, read_byte_items, read_integer, read_name, read_text,
    resolve_value,
};
use crate::document::Document;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object};

/// A seed-value dictionary's `/Cert` certificate seed-value dictionary
/// (§12.7.5.5; ISO 32000-1 Table 235, ISO 32000-2 Table 238).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SeedValueCertificate {
    /// `/Ff`: bit flags making the matching entries required constraints.
    pub flags: i64,
    /// `/Subject`: acceptable DER-encoded X.509v3 certificate byte strings.
    pub subject: Vec<Vec<u8>>,
    /// `/Issuer`: acceptable DER-encoded issuer certificate byte strings.
    pub issuer: Vec<Vec<u8>>,
    /// `/OID`: DER-encoded certificate policy object identifiers.
    pub oid: Vec<Vec<u8>>,
    /// `/SubjectDN`: acceptable subject distinguished names; each map's keys
    /// are attribute identifiers and its values are text strings.
    pub subject_dn: Vec<BTreeMap<String, String>>,
    /// `/KeyUsage`: acceptable key-usage extension strings.
    pub key_usage: Vec<String>,
    /// `/URL`: an ASCII URL, whose use is named by `/URLType`.
    pub url: Option<String>,
    /// `/URLType`: the usage name for `/URL` (standard value `Browser`).
    pub url_type: Option<String>,
    /// `/SignaturePolicyOID` (PDF 2.0): the signature policy object identifier.
    pub signature_policy_oid: Option<String>,
    /// `/SignaturePolicyHashValue` (PDF 2.0): the signature policy hash value.
    ///
    /// This is a byte string, not text: each PDF byte maps to the Unicode
    /// code point with the same value (U+0000..=U+00FF), so arbitrary hash
    /// bytes survive without text decoding. Use
    /// [`signature_policy_hash_value_bytes`](Self::signature_policy_hash_value_bytes)
    /// to recover the raw bytes.
    pub signature_policy_hash_value: Option<String>,
    /// `/SignaturePolicyHashAlgorithm` (PDF 2.0): the hash algorithm name.
    pub signature_policy_hash_algorithm: Option<String>,
    /// `/SignaturePolicyCommitmentType` (PDF 2.0): acceptable commitment
    /// types; an empty string means every defined commitment.
    pub signature_policy_commitment_type: Vec<String>,
}

impl SeedValueCertificate {
    /// The raw PDF string bytes of `/SignaturePolicyHashValue`, preserving
    /// every byte.
    ///
    /// The [`signature_policy_hash_value`](Self::signature_policy_hash_value)
    /// field holds a byte-preserving string whose characters U+0000..=U+00FF
    /// stand for bytes `0x00..=0xFF`; a wider authored string falls back to
    /// PDF text encoding.
    pub fn signature_policy_hash_value_bytes(&self) -> Option<Vec<u8>> {
        self.signature_policy_hash_value
            .as_deref()
            .map(hash_value_bytes)
    }
}

/// Decode `/SignaturePolicyHashValue` bytes into the byte-preserving string
/// stored in [`SeedValueCertificate::signature_policy_hash_value`].
fn hash_value_string(bytes: &[u8]) -> String {
    bytes.iter().map(|&byte| char::from(byte)).collect()
}

/// Encode a `/SignaturePolicyHashValue` string back to PDF string bytes.
///
/// A byte-preserving string (every character at most U+00FF) maps back byte
/// for byte; a wider text string uses PDF's text encoding as before.
pub(crate) fn hash_value_bytes(value: &str) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(value.len());
    for character in value.chars() {
        match u8::try_from(u32::from(character)) {
            Ok(byte) => bytes.push(byte),
            Err(_) => return crate::encoding::pdfdoc_encode(value),
        }
    }
    bytes
}

fn read_hash_value(document: &Document, value: Option<&Object>) -> Result<Option<String>> {
    match resolve_value(document, value)? {
        None => Ok(None),
        Some(Object::String(string)) => {
            let bytes = string.as_bytes();
            if bytes.len() > MAX_SEED_VALUE_BYTES {
                return Err(Error::TooMany {
                    what: "a seed value byte string",
                    limit: MAX_SEED_VALUE_BYTES,
                });
            }
            Ok(Some(hash_value_string(bytes)))
        }
        Some(_) => Err(Error::malformed(
            "a certificate seed value /SignaturePolicyHashValue must be a string",
        )),
    }
}

/// Validate one `/SubjectDN` attribute name: non-empty ASCII letters, digits
/// or PERIOD, within the string cap.
pub(crate) fn validate_attribute_name(name: &[u8]) -> Result<()> {
    if name.is_empty()
        || name.len() > MAX_SEED_VALUE_BYTES
        || !name
            .iter()
            .all(|byte| byte.is_ascii_alphanumeric() || *byte == b'.')
    {
        return Err(Error::malformed(
            "a certificate /SubjectDN attribute name is invalid",
        ));
    }
    Ok(())
}

fn read_subject_dn(
    document: &Document,
    value: Option<&Object>,
) -> Result<Vec<BTreeMap<String, String>>> {
    const MESSAGE: &str = "a certificate seed value /SubjectDN must be an array of dictionaries";
    let Some(items) = array_items(document, value, MESSAGE)? else {
        return Ok(Vec::new());
    };
    let mut out = Vec::with_capacity(items.len());
    for item in &items {
        let Some(Object::Dictionary(dict)) = resolve_value(document, Some(item))? else {
            return Err(Error::malformed(MESSAGE));
        };
        if dict.entries().len() > MAX_SEED_VALUE_ENTRIES {
            return Err(Error::TooMany {
                what: "a certificate /SubjectDN dictionary's entries",
                limit: MAX_SEED_VALUE_ENTRIES,
            });
        }
        let mut attributes = BTreeMap::new();
        for (key, raw) in dict.entries() {
            validate_attribute_name(key)?;
            let text = read_text(
                document,
                Some(raw),
                "a certificate /SubjectDN attribute value must be a text string",
            )?
            .ok_or_else(|| Error::malformed("a certificate /SubjectDN attribute value is null"))?;
            let name = core::str::from_utf8(key).map_err(|_| {
                Error::malformed("a certificate /SubjectDN attribute name is invalid")
            })?;
            attributes.insert(String::from(name), text);
        }
        out.push(attributes);
    }
    Ok(out)
}

pub(super) fn parse_certificate(
    document: &Document,
    dict: &Dictionary,
) -> Result<SeedValueCertificate> {
    match super::resolve_value(document, dict.get(b"Type"))? {
        None => {}
        Some(Object::Name(name)) if name.as_slice() == b"SVCert" => {}
        Some(_) => {
            return Err(Error::malformed(
                "a certificate seed value /Type must be the name /SVCert",
            ));
        }
    }
    const FLAGS: &str = "a certificate seed value /Ff must be an integer";
    let flags = read_integer(document, dict.get(b"Ff"), FLAGS)?.unwrap_or(0);
    if flags < 0 || flags & !CERTIFICATE_SEED_VALUE_FLAG_MASK != 0 {
        return Err(Error::malformed(
            "a certificate seed value /Ff has reserved flag bits set",
        ));
    }
    let subject = read_byte_items(
        document,
        dict.get(b"Subject"),
        "a certificate seed value /Subject must be an array of byte strings",
    )?;
    let issuer = read_byte_items(
        document,
        dict.get(b"Issuer"),
        "a certificate seed value /Issuer must be an array of byte strings",
    )?;
    let oid = read_byte_items(
        document,
        dict.get(b"OID"),
        "a certificate seed value /OID must be an array of byte strings",
    )?;
    let subject_dn = read_subject_dn(document, dict.get(b"SubjectDN"))?;
    let key_usage = read_ascii_items(
        document,
        dict.get(b"KeyUsage"),
        "a certificate seed value /KeyUsage must be an array of ASCII strings",
        true,
    )?;
    let url = read_ascii(
        document,
        dict.get(b"URL"),
        "a certificate seed value /URL must be a non-empty ASCII URL",
        false,
    )?;
    let url_type = read_name(
        document,
        dict.get(b"URLType"),
        "a certificate seed value /URLType must be a name",
    )?;
    let signature_policy_oid = read_ascii(
        document,
        dict.get(b"SignaturePolicyOID"),
        "a certificate seed value /SignaturePolicyOID must be an ASCII string",
        true,
    )?;
    let signature_policy_hash_value =
        read_hash_value(document, dict.get(b"SignaturePolicyHashValue"))?;
    let signature_policy_hash_algorithm = read_name(
        document,
        dict.get(b"SignaturePolicyHashAlgorithm"),
        "a certificate seed value /SignaturePolicyHashAlgorithm must be a name",
    )?;
    let signature_policy_commitment_type = read_ascii_items(
        document,
        dict.get(b"SignaturePolicyCommitmentType"),
        "a certificate seed value /SignaturePolicyCommitmentType must be an array of ASCII strings",
        true,
    )?;
    Ok(SeedValueCertificate {
        flags,
        subject,
        issuer,
        oid,
        subject_dn,
        key_usage,
        url,
        url_type,
        signature_policy_oid,
        signature_policy_hash_value,
        signature_policy_hash_algorithm,
        signature_policy_commitment_type,
    })
}
