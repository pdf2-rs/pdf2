//! `/DestOutputProfileRef` authoring entries and validation (§14.11.5,
//! Table 402).

use alloc::string::String;
use alloc::vec::Vec;

use crate::caps;
use crate::error::{Error, Result};
use crate::intents_ref::{
    CHECKSUM_BYTES, ICC_VERSION_BYTES, MAX_PROFILE_REF_ENTRIES, PROFILE_CS_BYTES, valid_url,
};
use crate::object::{Dictionary, Object, PdfString};

/// One `/DestOutputProfileRef` dictionary to author on an output intent
/// (§14.11.5, Table 402).
///
/// Every field is optional, matching Table 402; empty vectors omit
/// `/ColorantTable` and `/URLs`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct OutputIntentProfileRefEntry {
    /// `/CheckSum`: exactly 16 raw MD5 bytes.
    pub checksum: Option<Vec<u8>>,
    /// `/ColorantTable`: non-empty name objects, in order.
    pub colorant_table: Vec<String>,
    /// `/ICCVersion`: exactly four ICC header version bytes.
    pub icc_version: Option<Vec<u8>>,
    /// `/ProfileCS`: exactly four ASCII characters, including any spaces.
    pub profile_cs: Option<String>,
    /// `/ProfileName`: the profile description text.
    pub profile_name: Option<String>,
    /// `/URLs`: at least one RFC 3986 URL, each written as a URL file
    /// specification dictionary (`/FS /URL`, `/F` the URL).
    pub urls: Vec<String>,
}

fn fixed_bytes(value: &Option<Vec<u8>>, limit: usize, what: &'static str) -> Result<()> {
    if let Some(bytes) = value {
        if bytes.len() > limit {
            return Err(Error::TooMany { what, limit });
        }
        if bytes.len() != limit {
            return Err(Error::malformed(what));
        }
    }
    Ok(())
}

/// Validate a `/DestOutputProfileRef` entry before any document mutation.
pub(crate) fn validate_output_intent_profile_ref(
    entry: &OutputIntentProfileRefEntry,
) -> Result<()> {
    fixed_bytes(
        &entry.checksum,
        CHECKSUM_BYTES,
        "an output intent profile /CheckSum must be a 16-byte string",
    )?;
    fixed_bytes(
        &entry.icc_version,
        ICC_VERSION_BYTES,
        "an output intent profile /ICCVersion must be a four-byte string",
    )?;
    if let Some(cs) = &entry.profile_cs {
        if cs.len() > PROFILE_CS_BYTES {
            return Err(Error::TooMany {
                what: "an output intent profile /ProfileCS",
                limit: PROFILE_CS_BYTES,
            });
        }
        if cs.len() != PROFILE_CS_BYTES
            || !cs
                .bytes()
                .all(|byte| byte.is_ascii_graphic() || byte == b' ')
        {
            return Err(Error::malformed(
                "an output intent profile /ProfileCS must be a four-byte ASCII string",
            ));
        }
    }
    if let Some(name) = &entry.profile_name {
        caps::check_text(name)?;
    }
    if entry.colorant_table.len() > MAX_PROFILE_REF_ENTRIES {
        return Err(Error::TooMany {
            what: "/DestOutputProfileRef /ColorantTable entries",
            limit: MAX_PROFILE_REF_ENTRIES,
        });
    }
    for name in &entry.colorant_table {
        crate::intents::check_authoring_name(
            name,
            "a /DestOutputProfileRef /ColorantTable name must not be empty",
        )?;
    }
    if entry.urls.len() > MAX_PROFILE_REF_ENTRIES {
        return Err(Error::TooMany {
            what: "/DestOutputProfileRef /URLs entries",
            limit: MAX_PROFILE_REF_ENTRIES,
        });
    }
    for url in &entry.urls {
        if url.len() > caps::MAX_TEXT_BYTES {
            return Err(Error::TooMany {
                what: "a /DestOutputProfileRef /URLs entry",
                limit: caps::MAX_TEXT_BYTES,
            });
        }
        if !valid_url(url) {
            return Err(Error::malformed(
                "a /DestOutputProfileRef /URLs entry must be an RFC 3986 URL",
            ));
        }
    }
    Ok(())
}

/// Build one `/DestOutputProfileRef` dictionary from an authoring entry.
pub(crate) fn output_intent_profile_ref_dictionary(entry: &OutputIntentProfileRefEntry) -> Object {
    let mut dict = Dictionary::new();
    if let Some(checksum) = &entry.checksum {
        dict.insert("CheckSum", Object::String(PdfString::hex(checksum.clone())));
    }
    if !entry.colorant_table.is_empty() {
        dict.insert(
            "ColorantTable",
            Object::Array(
                entry
                    .colorant_table
                    .iter()
                    .map(|name| Object::name(name.as_str()))
                    .collect(),
            ),
        );
    }
    if let Some(version) = &entry.icc_version {
        dict.insert(
            "ICCVersion",
            Object::String(PdfString::hex(version.clone())),
        );
    }
    if let Some(cs) = &entry.profile_cs {
        dict.insert(
            "ProfileCS",
            Object::String(PdfString::literal(cs.as_bytes().to_vec())),
        );
    }
    if let Some(name) = &entry.profile_name {
        dict.insert("ProfileName", crate::intents::text_object(name));
    }
    if !entry.urls.is_empty() {
        let mut items = Vec::with_capacity(entry.urls.len());
        for url in &entry.urls {
            let mut spec = Dictionary::new();
            spec.insert("Type", Object::name("Filespec"));
            spec.insert("FS", Object::name("URL"));
            let mut string = PdfString::literal(Vec::new());
            string.set_text_value(url);
            spec.insert("F", Object::String(string));
            items.push(Object::Dictionary(spec));
        }
        dict.insert("URLs", Object::Array(items));
    }
    Object::Dictionary(dict)
}
