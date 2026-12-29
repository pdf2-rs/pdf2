//! Output-intent external profile references (§14.11.5, Table 402).

use alloc::string::String;
use alloc::vec::Vec;

use crate::caps;
use crate::document::Document;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object};

/// Most entries one `/DestOutputProfileRef` dictionary or one of its arrays
/// may hold.
pub(crate) const MAX_PROFILE_REF_ENTRIES: usize = 4096;
pub(crate) const CHECKSUM_BYTES: usize = 16;
pub(crate) const ICC_VERSION_BYTES: usize = 4;
pub(crate) const PROFILE_CS_BYTES: usize = 4;

/// A `/DestOutputProfileRef` dictionary read from an output intent
/// (§14.11.5, Table 402).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct OutputIntentProfileRef {
    /// `/CheckSum`: the 16-byte MD5 digest of the uncompressed ICC profile.
    pub checksum: Option<Vec<u8>>,
    /// `/ColorantTable`: colourant names in ICC `colorantTableTag` order.
    pub colorant_table: Vec<String>,
    /// `/ICCVersion`: the four ICC header version bytes (bytes 8 to 11).
    pub icc_version: Option<Vec<u8>>,
    /// `/ProfileCS`: the four-byte ICC colour space signature, spaces included.
    pub profile_cs: Option<String>,
    /// `/ProfileName`: the profile description text.
    pub profile_name: Option<String>,
    /// `/URLs`: RFC 3986 URLs of URL file specifications.
    pub urls: Vec<String>,
}

fn url_character(byte: u8) -> bool {
    byte.is_ascii_alphanumeric()
        || matches!(
            byte,
            b'-' | b'.'
                | b'_'
                | b'~'
                | b'!'
                | b'$'
                | b'&'
                | b'\''
                | b'('
                | b')'
                | b'*'
                | b'+'
                | b','
                | b';'
                | b'='
                | b':'
                | b'/'
                | b'?'
                | b'#'
                | b'['
                | b']'
                | b'@'
                | b'%'
        )
}

/// An RFC 3986 URL with an explicit scheme and valid percent escapes.
pub(crate) fn valid_url(value: &str) -> bool {
    let Some((scheme, rest)) = value.split_once(':') else {
        return false;
    };
    let mut scheme_bytes = scheme.bytes();
    if !scheme_bytes
        .next()
        .is_some_and(|byte| byte.is_ascii_alphabetic())
        || !scheme_bytes
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'+' | b'-' | b'.'))
        || value.bytes().any(|byte| !url_character(byte))
    {
        return false;
    }
    let bytes = value.as_bytes();
    let mut at = 0;
    while at < bytes.len() {
        if bytes[at] == b'%' {
            let triplet = bytes.get(at + 1..at + 3);
            if !triplet.is_some_and(|hex| hex.iter().all(u8::is_ascii_hexdigit)) {
                return false;
            }
            at += 3;
            continue;
        }
        at += 1;
    }
    if rest.contains(['[', ']']) {
        let Some(authority_and_path) = rest.strip_prefix("//") else {
            return false;
        };
        let end = authority_and_path
            .find(['/', '?', '#'])
            .unwrap_or(authority_and_path.len());
        let authority = &authority_and_path[..end];
        let host = authority
            .rsplit_once('@')
            .map_or(authority, |(_, host)| host);
        let Some(tail) = host.strip_prefix('[') else {
            return false;
        };
        let Some((literal, port)) = tail.split_once(']') else {
            return false;
        };
        if literal.is_empty()
            || !literal.bytes().all(|byte| {
                byte.is_ascii_alphanumeric()
                    || matches!(byte, b':' | b'.' | b'-' | b'_' | b'~' | b'%')
            })
        {
            return false;
        }
        if !port.is_empty()
            && (!port.starts_with(':') || !port[1..].bytes().all(|byte| byte.is_ascii_digit()))
        {
            return false;
        }
    }
    true
}

fn fixed_string_field(
    document: &Document,
    dict: &Dictionary,
    key: &[u8],
    limit: usize,
    malformed: &'static str,
    too_many: &'static str,
) -> Result<Option<Vec<u8>>> {
    let Some(value) = dict.get(key) else {
        return Ok(None);
    };
    match document.resolve_shallow(Some(value))? {
        None | Some(Object::Null) => Ok(None),
        Some(Object::String(text)) => {
            let bytes = text.as_bytes();
            if bytes.len() > limit {
                return Err(Error::TooMany {
                    what: too_many,
                    limit,
                });
            }
            if bytes.len() != limit {
                return Err(Error::malformed(malformed));
            }
            Ok(Some(bytes.to_vec()))
        }
        Some(_) => Err(Error::malformed(malformed)),
    }
}

impl Document {
    /// The catalog output intents' `/DestOutputProfileRef` dictionaries
    /// (§14.11.5, Table 402), in declaration order.
    ///
    /// The returned vector has one entry per `/OutputIntents` entry, with
    /// `None` where the output intent carries no reference. A missing or
    /// `null` `/OutputIntents` reads as an empty list; malformed arrays or
    /// dictionaries, wrong field types, strings of the wrong length,
    /// malformed URL file specifications and values past the 4096-entry caps
    /// are refused.
    pub fn output_intent_profile_refs(&self) -> Result<Vec<Option<OutputIntentProfileRef>>> {
        let catalog = self.catalog_dict()?;
        let Some(value) = catalog.get(b"OutputIntents") else {
            return Ok(Vec::new());
        };
        if let Object::Array(items) = value
            && items.len() > 4096
        {
            return Err(Error::TooMany {
                what: "/OutputIntents entries",
                limit: 4096,
            });
        }
        let Some(resolved) = self.resolve_shallow(Some(value))? else {
            return Ok(Vec::new());
        };
        let Object::Array(items) = resolved else {
            if matches!(resolved, Object::Null) {
                return Ok(Vec::new());
            }
            return Err(Error::malformed("/OutputIntents must be an array"));
        };
        if items.len() > 4096 {
            return Err(Error::TooMany {
                what: "/OutputIntents entries",
                limit: 4096,
            });
        }
        let mut refs = Vec::with_capacity(items.len());
        for item in &items {
            let Some(Object::Dictionary(dict)) = self.resolve_shallow(Some(item))? else {
                return Err(Error::malformed(
                    "an /OutputIntents entry must be a dictionary",
                ));
            };
            if dict.entries().len() > 4096 {
                return Err(Error::TooMany {
                    what: "/OutputIntents entry dictionary entries",
                    limit: 4096,
                });
            }
            refs.push(self.output_intent_profile_ref_from(&dict)?);
        }
        Ok(refs)
    }

    /// One output intent's `/DestOutputProfileRef` dictionary
    /// (§14.11.5, Table 402), by zero-based index.
    ///
    /// `None` when the index is past the last `/OutputIntents` entry or that
    /// entry carries no `/DestOutputProfileRef`; malformed values are refused
    /// as by [`Document::output_intent_profile_refs`].
    pub fn output_intent_profile_ref(
        &self,
        index: usize,
    ) -> Result<Option<OutputIntentProfileRef>> {
        Ok(self
            .output_intent_profile_refs()?
            .into_iter()
            .nth(index)
            .flatten())
    }

    fn output_intent_profile_ref_from(
        &self,
        dict: &Dictionary,
    ) -> Result<Option<OutputIntentProfileRef>> {
        let Some(value) = dict.get(b"DestOutputProfileRef") else {
            return Ok(None);
        };
        let ref_dict = match self.resolve_shallow(Some(value))? {
            None | Some(Object::Null) => return Ok(None),
            Some(Object::Dictionary(ref_dict)) => ref_dict,
            Some(_) => {
                return Err(Error::malformed(
                    "an output intent /DestOutputProfileRef must be a dictionary",
                ));
            }
        };
        if ref_dict.entries().len() > MAX_PROFILE_REF_ENTRIES {
            return Err(Error::TooMany {
                what: "/DestOutputProfileRef dictionary entries",
                limit: MAX_PROFILE_REF_ENTRIES,
            });
        }
        let checksum = fixed_string_field(
            self,
            &ref_dict,
            b"CheckSum",
            CHECKSUM_BYTES,
            "an output intent profile /CheckSum must be a 16-byte string",
            "an output intent profile /CheckSum",
        )?;
        let icc_version = fixed_string_field(
            self,
            &ref_dict,
            b"ICCVersion",
            ICC_VERSION_BYTES,
            "an output intent profile /ICCVersion must be a four-byte string",
            "an output intent profile /ICCVersion",
        )?;
        let profile_cs = match ref_dict.get(b"ProfileCS") {
            None => None,
            Some(value) => match self.resolve_shallow(Some(value))? {
                None | Some(Object::Null) => None,
                Some(Object::String(text)) => {
                    let bytes = text.as_bytes();
                    if bytes.len() > PROFILE_CS_BYTES {
                        return Err(Error::TooMany {
                            what: "an output intent profile /ProfileCS",
                            limit: PROFILE_CS_BYTES,
                        });
                    }
                    if bytes.len() != PROFILE_CS_BYTES
                        || !bytes
                            .iter()
                            .all(|byte| byte.is_ascii_graphic() || *byte == b' ')
                    {
                        return Err(Error::malformed(
                            "an output intent profile /ProfileCS must be a four-byte ASCII string",
                        ));
                    }
                    Some(String::from_utf8(bytes.to_vec()).map_err(|_| {
                        Error::malformed(
                            "an output intent profile /ProfileCS must be a four-byte ASCII string",
                        )
                    })?)
                }
                Some(_) => {
                    return Err(Error::malformed(
                        "an output intent profile /ProfileCS must be a string",
                    ));
                }
            },
        };
        let profile_name = match ref_dict.get(b"ProfileName") {
            None => None,
            Some(value) => match self.resolve_shallow(Some(value))? {
                None | Some(Object::Null) => None,
                Some(Object::String(text)) => Some(caps::text(&text)?),
                Some(_) => {
                    return Err(Error::malformed(
                        "an output intent profile /ProfileName must be a text string",
                    ));
                }
            },
        };
        let colorant_table = match ref_dict.get(b"ColorantTable") {
            None => Vec::new(),
            Some(value) => match self.resolve_shallow(Some(value))? {
                None | Some(Object::Null) => Vec::new(),
                Some(Object::Array(items)) => {
                    if items.len() > MAX_PROFILE_REF_ENTRIES {
                        return Err(Error::TooMany {
                            what: "/DestOutputProfileRef /ColorantTable entries",
                            limit: MAX_PROFILE_REF_ENTRIES,
                        });
                    }
                    let mut names = Vec::with_capacity(items.len());
                    for item in &items {
                        match self.resolve_shallow(Some(item))? {
                            Some(Object::Name(name)) if !name.is_empty() => {
                                names.push(caps::bytes(&name)?);
                            }
                            _ => {
                                return Err(Error::malformed(
                                    "an output intent profile /ColorantTable must hold non-empty name objects",
                                ));
                            }
                        }
                    }
                    names
                }
                Some(_) => {
                    return Err(Error::malformed(
                        "an output intent profile /ColorantTable must be an array",
                    ));
                }
            },
        };
        let mut urls = Vec::new();
        match ref_dict.get(b"URLs") {
            None => {}
            Some(value) => match self.resolve_shallow(Some(value))? {
                None | Some(Object::Null) => {}
                Some(Object::Array(items)) => {
                    if items.is_empty() {
                        return Err(Error::malformed(
                            "an output intent profile /URLs must not be empty",
                        ));
                    }
                    if items.len() > MAX_PROFILE_REF_ENTRIES {
                        return Err(Error::TooMany {
                            what: "/DestOutputProfileRef /URLs entries",
                            limit: MAX_PROFILE_REF_ENTRIES,
                        });
                    }
                    for item in &items {
                        let Some(Object::Dictionary(spec)) = self.resolve_shallow(Some(item))?
                        else {
                            return Err(Error::malformed(
                                "a /DestOutputProfileRef /URLs entry must be a dictionary",
                            ));
                        };
                        if spec.entries().len() > MAX_PROFILE_REF_ENTRIES {
                            return Err(Error::TooMany {
                                what: "/DestOutputProfileRef /URLs entry dictionary entries",
                                limit: MAX_PROFILE_REF_ENTRIES,
                            });
                        }
                        match self.resolve_shallow(spec.get(b"FS"))? {
                            Some(Object::Name(name)) if name == b"URL" => {}
                            _ => {
                                return Err(Error::malformed(
                                    "a /DestOutputProfileRef /URLs entry /FS must be URL",
                                ));
                            }
                        }
                        let url = match spec.get(b"F") {
                            Some(value) => match self.resolve_shallow(Some(value))? {
                                Some(Object::String(text)) => caps::text(&text)?,
                                _ => {
                                    return Err(Error::malformed(
                                        "a /DestOutputProfileRef /URLs entry /F must be a text string",
                                    ));
                                }
                            },
                            None => {
                                return Err(Error::malformed(
                                    "a /DestOutputProfileRef /URLs entry /F must be a text string",
                                ));
                            }
                        };
                        if !valid_url(&url) {
                            return Err(Error::malformed(
                                "a /DestOutputProfileRef /URLs entry /F must be an RFC 3986 URL",
                            ));
                        }
                        urls.push(url);
                    }
                }
                Some(_) => {
                    return Err(Error::malformed(
                        "an output intent profile /URLs must be an array",
                    ));
                }
            },
        }
        Ok(Some(OutputIntentProfileRef {
            checksum,
            colorant_table,
            icc_version,
            profile_cs,
            profile_name,
            urls,
        }))
    }
}
