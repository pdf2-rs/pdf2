//! `/Crypt` stream filters (§7.4.10), resolved against `/Encrypt` `/CF`.
//! Splits the crypt entry off a stream chain, resolves `/DecodeParms /Name`,
//! and applies the existing handler's Identity, RC4, AES-128 and AES-256 paths.

use alloc::{collections::BTreeMap, vec, vec::Vec};

use crate::crypto::{
    Encryption, Kind, aes128_cbc_decrypt, aes128_cbc_encrypt, aes256_cbc_decrypt,
    aes256_cbc_encrypt, object_key, rc4,
};
use crate::document::Document;
use crate::error::{Error, Result};
use crate::filter::MAX_FILTER_CHAIN;
use crate::object::{Dictionary, Object, ObjectId, Stream};

/// The crypt filter method a `/CF` entry declares or `/StmF`/`/StrF` names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CryptFilter {
    /// No cipher at all (`/None` or `/Identity`).
    Identity,
    /// RC4 (`/V2`).
    Rc4,
    /// AES-128-CBC (`/AESV2`).
    Aes128,
    /// AES-256-CBC (`/AESV3`), only under `/V 5`.
    Aes256,
}

/// Parse every `/CF` entry's `/CFM` method.
pub(crate) fn parse_cf(dict: &Dictionary) -> Result<BTreeMap<Vec<u8>, CryptFilter>> {
    let Some(Object::Dictionary(filters)) = dict.get(b"CF") else {
        return Ok(BTreeMap::new());
    };
    let mut methods = BTreeMap::new();
    for (name, value) in filters.iter() {
        let Object::Dictionary(filter) = value else {
            return Err(Error::Malformed {
                what: "crypt filter entries must be dictionaries",
                offset: None,
            });
        };
        let method = match filter.get(b"CFM").and_then(Object::as_name) {
            Some(b"AESV2") => CryptFilter::Aes128,
            Some(b"AESV3") => CryptFilter::Aes256,
            Some(b"None") => CryptFilter::Identity,
            Some(b"V2") | None => CryptFilter::Rc4,
            Some(_) => {
                return Err(Error::Unsupported {
                    what: "a crypt filter method other than V2, AESV2 or None",
                });
            }
        };
        methods.insert(name.to_vec(), method);
    }
    Ok(methods)
}

/// Resolve `/StmF` or `/StrF` through the parsed `/CF` methods.
pub(crate) fn resolve_stmf(
    dict: &Dictionary,
    filters: &BTreeMap<Vec<u8>, CryptFilter>,
    key: &[u8],
) -> Result<CryptFilter> {
    let Some(value) = dict.get(key) else {
        return Ok(CryptFilter::Identity);
    };
    let Object::Name(name) = value else {
        return Err(Error::Malformed {
            what: "crypt filter entries must be names",
            offset: None,
        });
    };
    if name == b"Identity" {
        return Ok(CryptFilter::Identity);
    }
    if !matches!(dict.get(b"CF"), Some(Object::Dictionary(_))) {
        return Err(Error::Malformed {
            what: "a named crypt filter needs a /CF dictionary",
            offset: None,
        });
    }
    filters
        .get(name.as_slice())
        .copied()
        .ok_or(Error::Malformed {
            what: "a named crypt filter is not declared in /CF",
            offset: None,
        })
}

/// The `/DecodeParms /Name` of a `/Crypt` entry; absent means Identity.
fn crypt_name(parms: Option<&Dictionary>) -> Result<Vec<u8>> {
    match parms.and_then(|dict| dict.get(b"Name")) {
        None | Some(Object::Null) => Ok(b"Identity".to_vec()),
        Some(Object::Name(name)) => Ok(name.clone()),
        Some(_) => Err(Error::Malformed {
            what: "/Crypt /Name must be a name",
            offset: None,
        }),
    }
}

/// Split a resolved stream dictionary's leading `/Crypt` entry off its chain.
///
/// Returns the crypt filter name (absent when no `/Crypt` filter is present)
/// and the remaining dictionary with `/Filter` and `/DecodeParms` adjusted so
/// the ordinary filters decode the decrypted bytes. A `/Crypt` filter after
/// another filter, or more than one, is refused: §7.4.10 requires it first.
pub(crate) fn split_crypt(dict: &Dictionary) -> Result<(Option<Vec<u8>>, Dictionary)> {
    let names: Vec<Vec<u8>> = match dict.get(b"Filter") {
        None | Some(Object::Null) => return Ok((None, dict.clone())),
        Some(Object::Name(name)) => vec![name.clone()],
        Some(Object::Array(items)) => {
            if items.len() > MAX_FILTER_CHAIN {
                return Err(Error::TooMany {
                    what: "/Filter entries",
                    limit: MAX_FILTER_CHAIN,
                });
            }
            let mut names = Vec::with_capacity(items.len());
            for item in items {
                match item {
                    Object::Name(name) => names.push(name.clone()),
                    _ => {
                        return Err(Error::Malformed {
                            what: "/Filter array entries must be names",
                            offset: None,
                        });
                    }
                }
            }
            names
        }
        Some(_) => {
            return Err(Error::Malformed {
                what: "/Filter must be a name or an array of names",
                offset: None,
            });
        }
    };
    let Some(crypt_at) = names.iter().position(|name| name == b"Crypt") else {
        return Ok((None, dict.clone()));
    };
    if crypt_at != 0 || names.iter().filter(|name| *name == b"Crypt").count() > 1 {
        return Err(Error::Malformed {
            what: "the /Crypt filter must be the first filter in the chain",
            offset: None,
        });
    }
    let parms: Vec<Option<Dictionary>> = match dict.get(b"DecodeParms") {
        None | Some(Object::Null) => Vec::new(),
        Some(Object::Dictionary(parms)) => vec![Some(parms.clone())],
        Some(Object::Array(items)) => {
            if items.len() > MAX_FILTER_CHAIN {
                return Err(Error::TooMany {
                    what: "/DecodeParms entries",
                    limit: MAX_FILTER_CHAIN,
                });
            }
            let mut parms = Vec::with_capacity(items.len());
            for item in items {
                match item {
                    Object::Null => parms.push(None),
                    Object::Dictionary(entry) => parms.push(Some(entry.clone())),
                    _ => {
                        return Err(Error::Malformed {
                            what: "/DecodeParms array entries must be dictionaries or null",
                            offset: None,
                        });
                    }
                }
            }
            parms
        }
        Some(_) => {
            return Err(Error::Malformed {
                what: "/DecodeParms must be a dictionary or an array",
                offset: None,
            });
        }
    };
    let name = crypt_name(parms.first().and_then(Option::as_ref))?;
    let mut reduced = dict.clone();
    if names.len() == 1 {
        reduced.remove(b"Filter");
        reduced.remove(b"DecodeParms");
        return Ok((Some(name), reduced));
    }
    let rest = &names[1..];
    reduced.insert(
        "Filter",
        if rest.len() == 1 {
            Object::Name(rest[0].clone())
        } else {
            Object::Array(rest.iter().cloned().map(Object::Name).collect())
        },
    );
    let remaining: Vec<Option<Dictionary>> = (1..names.len())
        .map(|index| parms.get(index).cloned().flatten())
        .collect();
    if remaining.iter().all(Option::is_none) {
        reduced.remove(b"DecodeParms");
    } else if remaining.len() == 1 {
        if let Some(parms) = remaining.into_iter().next().flatten() {
            reduced.insert("DecodeParms", Object::Dictionary(parms));
        }
    } else {
        reduced.insert(
            "DecodeParms",
            Object::Array(
                remaining
                    .into_iter()
                    .map(|entry| entry.map_or(Object::Null, Object::Dictionary))
                    .collect(),
            ),
        );
    }
    Ok((Some(name), reduced))
}

/// Decrypt a stream's payload for the resolved chain: explicit `/Crypt`
/// names use that crypt filter and skip the document's `/StmF`; a chain with
/// no `/Crypt` uses the normal stream handler.
pub(crate) fn decrypt_stream_data(
    encryption: Option<&Encryption>,
    stream: &Stream,
    crypt: Option<&[u8]>,
) -> Result<Vec<u8>> {
    match (encryption, crypt) {
        (Some(encryption), Some(name)) => encryption.decrypt_named_stream_at(stream, None, name),
        (Some(encryption), None) => encryption.decrypt_stream(stream),
        (None, Some(name)) if name == b"Identity" => Ok(stream.data().to_vec()),
        (None, Some(_)) => Err(Error::Malformed {
            what: "a /Crypt filter requires an encrypted document",
            offset: None,
        }),
        (None, None) => Ok(stream.data().to_vec()),
    }
}

/// Decrypt a legacy stream eagerly when its object is read, consuming an
/// explicit `/Crypt` filter from the chain exactly as the lazy path does.
pub(crate) fn decrypt_eager_stream(
    document: &Document,
    stream: &Stream,
    id: ObjectId,
    encryption: &Encryption,
) -> Result<Object> {
    let resolved = document.resolve_stream_entries(stream.dict())?;
    let (crypt, reduced) = split_crypt(&resolved)?;
    let data = match crypt.as_deref() {
        Some(name) => encryption.decrypt_named_stream_at(stream, Some(id), name)?,
        None => encryption.decrypt_stream_at(stream, Some(id))?,
    };
    let mut dict = stream.dict().clone();
    if crypt.is_some() {
        for key in [b"Filter".as_slice(), b"DecodeParms".as_slice()] {
            match reduced.get(key) {
                Some(value) => {
                    dict.insert(key.to_vec(), value.clone());
                }
                None => {
                    dict.remove(key);
                }
            }
        }
    }
    let dict = encryption.decrypt_dictionary_at(&dict, Some(id))?;
    Ok(Object::Stream(Stream::new(dict, data)))
}

/// Extract a direct `/Crypt` filter name from a stream dictionary, for the
/// write side. Indirect filter arrays are left to the default stream cipher.
pub(crate) fn direct_crypt_name(dict: &Dictionary) -> Result<Option<Vec<u8>>> {
    let names = match dict.get(b"Filter") {
        Some(Object::Name(name)) => alloc::vec![name.clone()],
        Some(Object::Array(items)) => {
            let mut names = Vec::with_capacity(items.len());
            for item in items {
                match item {
                    Object::Name(name) => names.push(name.clone()),
                    _ => return Ok(None),
                }
            }
            names
        }
        _ => return Ok(None),
    };
    let Some(position) = names.iter().position(|name| name == b"Crypt") else {
        return Ok(None);
    };
    if position != 0 || names.iter().filter(|name| *name == b"Crypt").count() > 1 {
        return Err(Error::Malformed {
            what: "the /Crypt filter must be the first filter in the chain",
            offset: None,
        });
    }
    let parms = match dict.get(b"DecodeParms") {
        Some(Object::Dictionary(parms)) => Some(parms),
        Some(Object::Array(items)) => match items.first() {
            Some(Object::Dictionary(parms)) => Some(parms),
            Some(Object::Null) | None => None,
            _ => {
                return Err(Error::Malformed {
                    what: "/DecodeParms array entries must be dictionaries or null",
                    offset: None,
                });
            }
        },
        Some(Object::Null) | None => None,
        Some(_) => {
            return Err(Error::Malformed {
                what: "/DecodeParms must be a dictionary or an array",
                offset: None,
            });
        }
    };
    Ok(Some(crypt_name(parms)?))
}

impl Encryption {
    /// Resolve a per-stream crypt filter name against `/CF`, checking it is
    /// compatible with the security handler that opened the file.
    pub(crate) fn named_filter(&self, name: &[u8]) -> Result<CryptFilter> {
        if name == b"Identity" {
            return Ok(CryptFilter::Identity);
        }
        let filter = self
            .crypt_filters
            .get(name)
            .copied()
            .ok_or(Error::Malformed {
                what: "a named crypt filter is not declared in /CF",
                offset: None,
            })?;
        match (filter, &self.kind) {
            (CryptFilter::Identity, _) => Ok(CryptFilter::Identity),
            (CryptFilter::Aes256, Kind::Aes256 { .. }) => Ok(filter),
            (CryptFilter::Rc4 | CryptFilter::Aes128, Kind::Legacy { .. }) => Ok(filter),
            (CryptFilter::Aes256, _) => Err(Error::Malformed {
                what: "/V 4 cannot use an AESV3 crypt filter",
                offset: None,
            }),
            (CryptFilter::Rc4 | CryptFilter::Aes128, Kind::Aes256 { .. }) => {
                Err(Error::Malformed {
                    what: "crypt filter method does not match the AES-256 handler",
                    offset: None,
                })
            }
            (CryptFilter::Rc4 | CryptFilter::Aes128, Kind::Identity) => Err(Error::Malformed {
                what: "an /Identity security handler has no cipher",
                offset: None,
            }),
        }
    }

    /// Decrypt a stream payload selected by an explicit `/Crypt` filter.
    pub(crate) fn decrypt_named_stream_at(
        &self,
        stream: &Stream,
        id: Option<ObjectId>,
        name: &[u8],
    ) -> Result<Vec<u8>> {
        let filter = self.named_filter(name)?;
        match stream.dict().get(b"Type").and_then(Object::as_name) {
            Some(kind) if kind == b"XRef" => return Ok(stream.data().to_vec()),
            Some(kind) if kind == b"Metadata" && !self.encrypt_metadata => {
                return Ok(stream.data().to_vec());
            }
            _ => {}
        }
        if filter == CryptFilter::Identity {
            return Ok(stream.data().to_vec());
        }
        self.decrypt_payload(stream.data(), id, Some(filter))
    }

    /// Encrypt a payload selected by an explicit `/Crypt` filter.
    pub(crate) fn encrypt_named(
        &self,
        data: &[u8],
        id: Option<ObjectId>,
        name: &[u8],
    ) -> Result<Vec<u8>> {
        let filter = self.named_filter(name)?;
        if filter == CryptFilter::Identity {
            return Ok(data.to_vec());
        }
        self.encrypt_payload(data, id, Some(filter))
    }

    /// Decrypt every string in a stream dictionary while leaving its payload
    /// to the caller (the `/Crypt`-aware eager path).
    pub(crate) fn decrypt_dictionary_at(
        &self,
        dict: &Dictionary,
        id: Option<ObjectId>,
    ) -> Result<Dictionary> {
        let mut decrypted = Dictionary::new();
        for (name, value) in dict.iter() {
            decrypted.insert(name.to_vec(), self.decrypt_object_at(value, id)?);
        }
        Ok(decrypted)
    }

    fn decrypt_payload(
        &self,
        data: &[u8],
        id: Option<ObjectId>,
        filter: Option<CryptFilter>,
    ) -> Result<Vec<u8>> {
        let filter = filter.unwrap_or(match &self.kind {
            Kind::Identity => CryptFilter::Identity,
            Kind::Aes256 { .. } => CryptFilter::Aes256,
            Kind::Legacy { aes, .. } => {
                if *aes {
                    CryptFilter::Aes128
                } else {
                    CryptFilter::Rc4
                }
            }
        });
        match (&self.kind, filter) {
            (_, CryptFilter::Identity) => Ok(data.to_vec()),
            (Kind::Aes256 { file_key }, CryptFilter::Aes256) => aes256_cbc_decrypt(file_key, data),
            (Kind::Legacy { file_key, .. }, CryptFilter::Rc4) => {
                let Some(id) = id else {
                    return Err(Error::Malformed {
                        what: "revisions 2 to 4 need the object number to derive a key",
                        offset: None,
                    });
                };
                let key = object_key(file_key, id.number, id.generation, false);
                Ok(rc4(&key, data))
            }
            (Kind::Legacy { file_key, .. }, CryptFilter::Aes128) => {
                let Some(id) = id else {
                    return Err(Error::Malformed {
                        what: "revisions 2 to 4 need the object number to derive a key",
                        offset: None,
                    });
                };
                let key = object_key(file_key, id.number, id.generation, true);
                aes128_cbc_decrypt(&key, data)
            }
            _ => Err(Error::Malformed {
                what: "crypt filter method does not match the security handler",
                offset: None,
            }),
        }
    }

    fn encrypt_payload(
        &self,
        data: &[u8],
        id: Option<ObjectId>,
        filter: Option<CryptFilter>,
    ) -> Result<Vec<u8>> {
        let filter = filter.unwrap_or(match &self.kind {
            Kind::Identity => CryptFilter::Identity,
            Kind::Aes256 { .. } => CryptFilter::Aes256,
            Kind::Legacy { aes, .. } => {
                if *aes {
                    CryptFilter::Aes128
                } else {
                    CryptFilter::Rc4
                }
            }
        });
        match (&self.kind, filter) {
            (_, CryptFilter::Identity) => Ok(data.to_vec()),
            (Kind::Aes256 { file_key }, CryptFilter::Aes256) => aes256_cbc_encrypt(file_key, data),
            (Kind::Legacy { file_key, .. }, CryptFilter::Rc4) => {
                let Some(id) = id else {
                    return Err(Error::Malformed {
                        what: "revisions 2 to 4 need the object number to derive a key",
                        offset: None,
                    });
                };
                let key = object_key(file_key, id.number, id.generation, false);
                Ok(rc4(&key, data))
            }
            (Kind::Legacy { file_key, .. }, CryptFilter::Aes128) => {
                let Some(id) = id else {
                    return Err(Error::Malformed {
                        what: "revisions 2 to 4 need the object number to derive a key",
                        offset: None,
                    });
                };
                let key = object_key(file_key, id.number, id.generation, true);
                aes128_cbc_encrypt(&key, id, data)
            }
            _ => Err(Error::Malformed {
                what: "crypt filter method does not match the security handler",
                offset: None,
            }),
        }
    }
}
