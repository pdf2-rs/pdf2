//! Form field `/SV` seed-value dictionary authoring (§12.7.3; ISO 32000-1
//! Table 234, ISO 32000-2 Table 237).

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::form_seed_value::{
    CERTIFICATE_SEED_VALUE_FLAG_MASK, FieldSeedValue, MAX_SEED_VALUE_BYTES, MAX_SEED_VALUE_ENTRIES,
    SEED_VALUE_FLAG_MASK, SeedValueCertificate, SeedValueTimestamp, hash_value_bytes,
    validate_ascii, validate_attribute_name,
};
use crate::object::{Dictionary, Object, ObjectId, PdfString};

const KNOWN_KEYS: [&[u8]; 14] = [
    b"Type",
    b"Ff",
    b"Filter",
    b"SubFilter",
    b"DigestMethod",
    b"V",
    b"Cert",
    b"Reasons",
    b"MDP",
    b"TimeStamp",
    b"LegalAttestation",
    b"AddRevInfo",
    b"LockDocument",
    b"AppearanceFilter",
];

fn text_object(text: &str) -> Result<Object> {
    crate::caps::check_text(text)?;
    let mut string = PdfString::literal(Vec::new());
    string.set_text_value(text);
    Ok(Object::String(string))
}

fn hash_object(value: &str) -> Result<Object> {
    let bytes = hash_value_bytes(value);
    if bytes.len() > MAX_SEED_VALUE_BYTES {
        return Err(Error::TooMany {
            what: "a seed value byte string",
            limit: MAX_SEED_VALUE_BYTES,
        });
    }
    Ok(Object::String(PdfString::literal(bytes)))
}

fn ascii_object(text: &str, message: &'static str, allow_empty: bool) -> Result<Object> {
    validate_ascii(text, message, allow_empty)?;
    Ok(Object::String(PdfString::literal(text.as_bytes().to_vec())))
}

fn name_object(text: &str, message: &'static str) -> Result<Object> {
    if text.is_empty() {
        return Err(Error::malformed(message));
    }
    crate::caps::check_text(text)?;
    Ok(Object::Name(text.as_bytes().to_vec()))
}

fn names_array(items: &[String], message: &'static str) -> Result<Option<Object>> {
    if items.is_empty() {
        return Ok(None);
    }
    if items.len() > MAX_SEED_VALUE_ENTRIES {
        return Err(Error::TooMany {
            what: "a seed value array's entries",
            limit: MAX_SEED_VALUE_ENTRIES,
        });
    }
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        out.push(name_object(item, message)?);
    }
    Ok(Some(Object::Array(out)))
}

fn texts_array(items: &[String]) -> Result<Option<Object>> {
    if items.is_empty() {
        return Ok(None);
    }
    if items.len() > MAX_SEED_VALUE_ENTRIES {
        return Err(Error::TooMany {
            what: "a seed value array's entries",
            limit: MAX_SEED_VALUE_ENTRIES,
        });
    }
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        out.push(text_object(item)?);
    }
    Ok(Some(Object::Array(out)))
}

fn ascii_array(
    items: &[String],
    message: &'static str,
    allow_empty: bool,
) -> Result<Option<Object>> {
    if items.is_empty() {
        return Ok(None);
    }
    if items.len() > MAX_SEED_VALUE_ENTRIES {
        return Err(Error::TooMany {
            what: "a seed value array's entries",
            limit: MAX_SEED_VALUE_ENTRIES,
        });
    }
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        out.push(ascii_object(item, message, allow_empty)?);
    }
    Ok(Some(Object::Array(out)))
}

fn bytes_array(items: &[Vec<u8>]) -> Result<Option<Object>> {
    if items.is_empty() {
        return Ok(None);
    }
    if items.len() > MAX_SEED_VALUE_ENTRIES {
        return Err(Error::TooMany {
            what: "a seed value array's entries",
            limit: MAX_SEED_VALUE_ENTRIES,
        });
    }
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        if item.len() > MAX_SEED_VALUE_BYTES {
            return Err(Error::TooMany {
                what: "a seed value byte string",
                limit: MAX_SEED_VALUE_BYTES,
            });
        }
        out.push(Object::String(PdfString::literal(item.clone())));
    }
    Ok(Some(Object::Array(out)))
}

fn certificate_object(cert: &SeedValueCertificate) -> Result<Object> {
    if cert.flags < 0 || cert.flags & !CERTIFICATE_SEED_VALUE_FLAG_MASK != 0 {
        return Err(Error::malformed(
            "a certificate seed value /Ff has reserved flag bits set",
        ));
    }
    let mut dict = Dictionary::new();
    dict.insert("Type", Object::name("SVCert"));
    if cert.flags != 0 {
        dict.insert("Ff", Object::Integer(cert.flags));
    }
    if let Some(value) = bytes_array(&cert.subject)? {
        dict.insert("Subject", value);
    }
    if let Some(value) = bytes_array(&cert.issuer)? {
        dict.insert("Issuer", value);
    }
    if let Some(value) = bytes_array(&cert.oid)? {
        dict.insert("OID", value);
    }
    if !cert.subject_dn.is_empty() {
        if cert.subject_dn.len() > MAX_SEED_VALUE_ENTRIES {
            return Err(Error::TooMany {
                what: "a certificate /SubjectDN array's entries",
                limit: MAX_SEED_VALUE_ENTRIES,
            });
        }
        let mut dn_items = Vec::with_capacity(cert.subject_dn.len());
        for attributes in &cert.subject_dn {
            if attributes.len() > MAX_SEED_VALUE_ENTRIES {
                return Err(Error::TooMany {
                    what: "a certificate /SubjectDN dictionary's entries",
                    limit: MAX_SEED_VALUE_ENTRIES,
                });
            }
            let mut dn = Dictionary::new();
            for (key, value) in attributes {
                validate_attribute_name(key.as_bytes())?;
                dn.insert(key.as_bytes().to_vec(), text_object(value)?);
            }
            dn_items.push(Object::Dictionary(dn));
        }
        dict.insert("SubjectDN", Object::Array(dn_items));
    }
    if let Some(value) = ascii_array(
        &cert.key_usage,
        "a certificate seed value /KeyUsage entry must be an ASCII string",
        true,
    )? {
        dict.insert("KeyUsage", value);
    }
    if let Some(url) = &cert.url {
        dict.insert(
            "URL",
            ascii_object(
                url,
                "a certificate seed value /URL must be a non-empty ASCII URL",
                false,
            )?,
        );
    }
    if let Some(url_type) = &cert.url_type {
        dict.insert(
            "URLType",
            name_object(
                url_type,
                "a certificate seed value /URLType must be a non-empty name",
            )?,
        );
    }
    if let Some(oid) = &cert.signature_policy_oid {
        dict.insert(
            "SignaturePolicyOID",
            ascii_object(
                oid,
                "a certificate seed value /SignaturePolicyOID must be an ASCII string",
                true,
            )?,
        );
    }
    if let Some(value) = &cert.signature_policy_hash_value {
        dict.insert("SignaturePolicyHashValue", hash_object(value)?);
    }
    if let Some(algorithm) = &cert.signature_policy_hash_algorithm {
        dict.insert(
            "SignaturePolicyHashAlgorithm",
            name_object(
                algorithm,
                "a certificate seed value /SignaturePolicyHashAlgorithm must be a non-empty name",
            )?,
        );
    }
    if let Some(value) = ascii_array(
        &cert.signature_policy_commitment_type,
        "a certificate seed value /SignaturePolicyCommitmentType entry must be an ASCII string",
        true,
    )? {
        dict.insert("SignaturePolicyCommitmentType", value);
    }
    Ok(Object::Dictionary(dict))
}

fn timestamp_object(timestamp: &SeedValueTimestamp) -> Result<Object> {
    let mut dict = Dictionary::new();
    if let Some(url) = &timestamp.url {
        dict.insert(
            "URL",
            ascii_object(
                url,
                "a timestamp dictionary /URL must be a non-empty ASCII URL",
                false,
            )?,
        );
    }
    dict.insert("Ff", Object::Integer(i64::from(timestamp.required)));
    Ok(Object::Dictionary(dict))
}

fn seed_value_entries(seed: &FieldSeedValue) -> Result<Dictionary> {
    if seed.flags < 0 || seed.flags & !SEED_VALUE_FLAG_MASK != 0 {
        return Err(Error::malformed(
            "a seed value /Ff has reserved flag bits set",
        ));
    }
    let mut dict = Dictionary::new();
    if seed.flags != 0 {
        dict.insert("Ff", Object::Integer(seed.flags));
    }
    if let Some(filter) = &seed.filter {
        dict.insert(
            "Filter",
            name_object(filter, "a seed value /Filter must be a non-empty name")?,
        );
    }
    if let Some(value) = names_array(
        &seed.sub_filter,
        "a seed value /SubFilter entry must be a non-empty name",
    )? {
        dict.insert("SubFilter", value);
    }
    if let Some(value) = names_array(
        &seed.digest_method,
        "a seed value /DigestMethod entry must be a non-empty name",
    )? {
        dict.insert("DigestMethod", value);
    }
    if let Some(version) = seed.version {
        if !(1..=3).contains(&version) {
            return Err(Error::malformed("a seed value /V must be 1, 2 or 3"));
        }
        dict.insert("V", Object::Integer(version));
    }
    if let Some(cert) = &seed.cert {
        dict.insert("Cert", certificate_object(cert)?);
    }
    if let Some(value) = texts_array(&seed.reasons)? {
        dict.insert("Reasons", value);
    }
    if let Some(mdp) = seed.mdp {
        if !(0..=3).contains(&mdp) {
            return Err(Error::malformed(
                "a seed value /MDP /P must be 0, 1, 2 or 3",
            ));
        }
        let mut mdp_dict = Dictionary::new();
        mdp_dict.insert("P", Object::Integer(mdp));
        dict.insert("MDP", Object::Dictionary(mdp_dict));
    }
    if let Some(timestamp) = &seed.timestamp {
        dict.insert("TimeStamp", timestamp_object(timestamp)?);
    }
    if let Some(value) = texts_array(&seed.legal_attestation)? {
        dict.insert("LegalAttestation", value);
    }
    if seed.add_rev_info {
        dict.insert("AddRevInfo", Object::Boolean(true));
    }
    if let Some(lock) = &seed.lock_document {
        if !matches!(lock.as_str(), "true" | "false" | "auto") {
            return Err(Error::malformed(
                "a seed value /LockDocument must be true, false or auto",
            ));
        }
        dict.insert("LockDocument", Object::name(lock.as_bytes().to_vec()));
    }
    if let Some(value) = &seed.appearance_filter {
        dict.insert("AppearanceFilter", text_object(value)?);
    }
    if dict.is_empty() {
        return Ok(dict);
    }
    let mut out = Dictionary::new();
    out.insert("Type", Object::name("SV"));
    for (key, value) in dict.entries() {
        out.insert(key.clone(), value.clone());
    }
    Ok(out)
}

fn field_write_id(edit: &MutableDocument, name: &str) -> Result<ObjectId> {
    let field = crate::forms::field(edit.base(), name)?
        .ok_or_else(|| Error::form(format!("no field named `{name}`")))?;
    crate::forms::field_write_id(&field, None)?
        .ok_or_else(|| Error::form(format!("field `{name}` has no object to write")))
}

impl MutableDocument {
    /// Replace a field's `/SV` seed-value dictionary entries (§12.7.3).
    ///
    /// Modeled entries are validated first: `/Ff` must carry only defined
    /// bits, `/V` must be `1..=3`, `/MDP /P` must be `0..=3`, `/LockDocument`
    /// must be `true`, `false` or `auto`, every text/name/byte string must be
    /// within [`MAX_SEED_VALUE_BYTES`] and ASCII entries valid, and arrays and
    /// dictionaries must stay within [`MAX_SEED_VALUE_ENTRIES`]. Absent or
    /// empty entries are removed; an existing `/SV` dictionary keeps entries
    /// this model does not cover, and other field keys are preserved. If no
    /// entry remains the `/SV` key is removed. Validation happens before the
    /// field changes.
    pub fn set_field_seed_value(&mut self, name: &str, seed: &FieldSeedValue) -> Result<()> {
        let entries = seed_value_entries(seed)?;
        let id = field_write_id(self, name)?;
        let mut field =
            self.get_object(id)?.as_dict().cloned().ok_or_else(|| {
                Error::form(format!("field `{name}`'s object is not a dictionary"))
            })?;
        let mut sv = match field.get(b"SV").cloned() {
            None | Some(Object::Null) => Dictionary::new(),
            Some(Object::Dictionary(dict)) => dict,
            Some(Object::Reference(sv_id)) => self
                .get_object(sv_id)?
                .as_dict()
                .cloned()
                .ok_or_else(|| Error::malformed("a field /SV must be a dictionary"))?,
            Some(_) => return Err(Error::malformed("a field /SV must be a dictionary")),
        };
        if sv.entries().len() > MAX_SEED_VALUE_ENTRIES {
            return Err(Error::TooMany {
                what: "a seed value dictionary's entries",
                limit: MAX_SEED_VALUE_ENTRIES,
            });
        }
        for key in KNOWN_KEYS {
            sv.remove(key);
        }
        for (key, value) in entries.entries() {
            sv.insert(key.clone(), value.clone());
        }
        if sv.entries().len() > MAX_SEED_VALUE_ENTRIES {
            return Err(Error::TooMany {
                what: "a seed value dictionary's entries",
                limit: MAX_SEED_VALUE_ENTRIES,
            });
        }
        if sv.is_empty() {
            field.remove(b"SV");
        } else {
            field.insert("SV", Object::Dictionary(sv));
        }
        self.set_object(id, Object::Dictionary(field));
        Ok(())
    }

    /// Remove a field's `/SV` seed-value dictionary, preserving every other
    /// field key (§12.7.3).
    pub fn clear_field_seed_value(&mut self, name: &str) -> Result<()> {
        let id = field_write_id(self, name)?;
        let mut field =
            self.get_object(id)?.as_dict().cloned().ok_or_else(|| {
                Error::form(format!("field `{name}`'s object is not a dictionary"))
            })?;
        field.remove(b"SV");
        self.set_object(id, Object::Dictionary(field));
        Ok(())
    }
}
