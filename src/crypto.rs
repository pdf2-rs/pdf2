//! The standard security handler, revisions 2–6 (§7.6).
//!
//! What is read, and which algorithms carry it:
//!
//! | `/V` | `/R` | Cipher | Key derivation | Password check |
//! | --- | --- | --- | --- | --- |
//! | 1 | 2 | RC4, 40 bit | Algorithm 2 (MD5) | Algorithm 4 |
//! | 2 | 3 | RC4, 40–128 bit | Algorithm 2, 50 rounds | Algorithm 5 |
//! | 4 | 4 | RC4 (`/V2`) or AES-128 (`/AESV2`) | as `/R 3` | Algorithm 5 |
//! | 5 | 6 | AES-256 (`/AESV3`) | Algorithm 2.B | Algorithm 2.A |
//!
//! Two structures differ between the generations and are worth stating:
//!
//! - Revisions 2–4 derive a **per-object key** from the file key, the object
//!   number and its generation (Algorithm 1), which is why a string or stream
//!   from those revisions cannot be decrypted without knowing which object it
//!   came from. Revisions 5 and 6 use the file key directly.
//! - Revision 6 verification is Algorithm 2.B — a 64-round minimum key stretch
//!   over SHA-256/384/512 and AES-128-CBC — implemented in [`hash_r6`], while
//!   revisions 2–4 use MD5, implemented here rather than pulled in as a
//!   dependency: it is 100 lines, needs no `std`, and its only use is key
//!   derivation for files that predate PDF 2.0.
//!
//! `/R 5` is refused: it is the deprecated draft of revision 6 and no file in
//! the corpus uses it.

use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::vec::Vec;

use aes::cipher::{
    BlockDecrypt, BlockDecryptMut, BlockEncryptMut, KeyInit, KeyIvInit,
    block_padding::{NoPadding, Pkcs7},
};
use aes::{Aes128, Aes256};
use sha2::{Digest, Sha256, Sha384, Sha512};

use crate::crypt_filter::{CryptFilter, parse_cf, resolve_stmf};
use crate::error::{Error, Result};
use crate::md5::md5;
use crate::object::{Dictionary, Object, ObjectId, Stream};

/// Length of the file key, and of the AES key, for `/V 5`.
pub const KEY_LENGTH: usize = 32;

/// Revision 6 uses the UTF-8 password truncated to this many bytes (§7.6.4.3.3).
pub(crate) const R6_PASSWORD_MAX: usize = 127;

/// The bytes of a revision 6 password that enter Algorithms 2.A and 2.B.
pub(crate) fn r6_password(password: &[u8]) -> &[u8] {
    &password[..password.len().min(R6_PASSWORD_MAX)]
}

/// The standard security handler for one document.
#[derive(Debug, Clone)]
pub struct Encryption {
    /// Key material and cipher compatibility for named `/Crypt` filters.
    pub(crate) kind: Kind,
    /// The cipher and key selected by `/StrF`.
    pub(crate) string_kind: Kind,
    /// The cipher and key selected by `/StmF`.
    pub(crate) stream_kind: Kind,
    /// The cipher and key selected by `/EFF` for embedded files.
    pub(crate) embedded_kind: Kind,
    /// Whether the XMP `/Metadata` stream is encrypted too.
    pub(crate) encrypt_metadata: bool,
    /// The `/P` permission flags as read from the `/Encrypt` dictionary.
    permissions: i64,
    /// Named `/CF` entries, for per-stream `/Crypt` filters.
    pub(crate) crypt_filters: BTreeMap<Vec<u8>, CryptFilter>,
    /// The `/V` security handler version from the encryption dictionary.
    version: i64,
    /// The `/R` standard security handler revision.
    revision: i64,
    /// The declared file-key length in bits.
    key_length: u32,
}

/// Non-secret details of a document's standard security handler.
///
/// Returned by [`crate::Document::encryption_info`] for encrypted documents.
/// The cipher names are `"Identity"`, `"RC4"`, `"AES-128"` or `"AES-256"` and
/// the crypt-filter map holds each `/CF` entry's name and declared cipher; no
/// key material or password-derived bytes are exposed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EncryptionInfo {
    /// The security handler version (`/V`), for example `5`.
    pub version: i64,
    /// The standard security handler revision (`/R`), for example `6`.
    pub revision: i64,
    /// The declared file-key length in bits, for example `256`.
    pub key_length: u32,
    /// Whether the XMP `/Metadata` stream is encrypted (`/EncryptMetadata`).
    pub encrypt_metadata: bool,
    /// The cipher selected for strings (`/StrF`).
    pub string_cipher: String,
    /// The cipher selected for streams (`/StmF`).
    pub stream_cipher: String,
    /// The cipher selected for embedded files (`/EFF`).
    pub embedded_cipher: String,
    /// The `/CF` crypt filters by name, with the cipher each declares.
    pub crypt_filters: BTreeMap<String, String>,
}

/// The cipher a document's strings and streams use.
#[derive(Debug, Clone)]
pub(crate) enum Kind {
    /// `/V 5 /R 6`: AES-256-CBC with the file key, no per-object derivation.
    Aes256 {
        /// The 32-byte file key.
        file_key: [u8; KEY_LENGTH],
    },
    /// Revisions 2–4: a file key of 5 to 16 bytes and a per-object key.
    Legacy {
        /// The file key.
        file_key: Vec<u8>,
        /// AES-128-CBC when the crypt filter is `/AESV2`, RC4 otherwise.
        aes: bool,
    },
    /// `/StmF` and `/StrF` both `/Identity`: the file holds no ciphertext.
    Identity,
}

impl Encryption {
    /// Build the handler from an `/Encrypt` dictionary and a password.
    ///
    /// Reads revisions 2–6. Revisions 2–4 derive their key from the trailer's
    /// `/ID`, so callers that have a file must use [`Encryption::new_with_id`];
    /// this entry point is enough for `/V 5`, whose key needs no `/ID`.
    pub fn new(dict: &Dictionary, password: &[u8]) -> Result<Self> {
        Self::new_with_id(dict, password, &[])
    }

    /// Build the handler with the trailer's first `/ID` element.
    ///
    /// Revisions 2–4 mix the `/ID` into the file key (Algorithm 2, step b) and
    /// into the user-password check (Algorithm 5), so an empty `id` can only
    /// produce a wrong key for them — which is reported rather than guessed at.
    pub fn new_with_id(dict: &Dictionary, password: &[u8], id: &[u8]) -> Result<Self> {
        match dict.get(b"Filter") {
            Some(Object::Name(name)) if name == b"Standard" => {}
            _ => {
                return Err(Error::Malformed {
                    what: "only the /Standard security handler is supported",
                    offset: None,
                });
            }
        }
        let version = integer(dict, b"V")?;
        let encrypt_metadata = match dict.get(b"EncryptMetadata") {
            Some(Object::Boolean(value)) => *value,
            Some(_) => {
                return Err(Error::Malformed {
                    what: "/EncryptMetadata must be a boolean",
                    offset: None,
                });
            }
            None => true,
        };
        let crypt_filters = parse_cf(dict)?;
        let mut encryption = match version {
            1 | 2 => Self::new_legacy(dict, password, id, encrypt_metadata, false, version),
            4 => Self::new_version_4(dict, password, id, encrypt_metadata, &crypt_filters),
            5 => Self::new_aes256(dict, password, encrypt_metadata, &crypt_filters),
            _ => {
                return Err(Error::Malformed {
                    what: "encryption dictionary must be /V 1, 2, 4 or 5",
                    offset: None,
                });
            }
        }?;
        encryption.crypt_filters = crypt_filters;
        encryption.permissions =
            dict.get(b"P")
                .and_then(Object::as_integer)
                .ok_or(Error::Malformed {
                    what: "encryption dictionary without /P",
                    offset: None,
                })?;
        Ok(encryption)
    }

    /// `/V 4`: either cipher, chosen by the `/CF` entry `/StmF` names.
    fn new_version_4(
        dict: &Dictionary,
        password: &[u8],
        id: &[u8],
        encrypt_metadata: bool,
        crypt_filters: &BTreeMap<Vec<u8>, CryptFilter>,
    ) -> Result<Self> {
        let (streams, strings, embedded) = resolve_classes(dict, crypt_filters)?;
        if streams == CryptFilter::Identity
            && strings == CryptFilter::Identity
            && embedded == CryptFilter::Identity
        {
            return Ok(Self {
                kind: Kind::Identity,
                string_kind: Kind::Identity,
                stream_kind: Kind::Identity,
                embedded_kind: Kind::Identity,
                encrypt_metadata,
                permissions: 0,
                crypt_filters: BTreeMap::new(),
                version: 4,
                revision: dict.get(b"R").and_then(Object::as_integer).unwrap_or(4),
                key_length: legacy_key_bits(dict),
            });
        }
        if streams == CryptFilter::Aes256
            || strings == CryptFilter::Aes256
            || embedded == CryptFilter::Aes256
        {
            return Err(Error::Malformed {
                what: "/V 4 cannot use an AESV3 crypt filter",
                offset: None,
            });
        }
        let mut encryption = Self::new_legacy(
            dict,
            password,
            id,
            encrypt_metadata,
            streams == CryptFilter::Aes128,
            4,
        )?;
        encryption.set_classes(streams, strings, embedded)?;
        Ok(encryption)
    }

    /// Revisions 2–4: an RC4 file key, or AES-128 when `aes` is set.
    fn new_legacy(
        dict: &Dictionary,
        password: &[u8],
        id: &[u8],
        encrypt_metadata: bool,
        aes: bool,
        version: i64,
    ) -> Result<Self> {
        let revision = integer(dict, b"R")?;
        if !matches!(revision, 2..=4) {
            return Err(Error::Malformed {
                what: "revisions 1, 5 and 7 are not supported (2, 3, 4 and 6 are)",
                offset: None,
            });
        }
        if id.is_empty() {
            return Err(Error::Malformed {
                what: "revisions 2 to 4 need the trailer /ID to derive their key",
                offset: None,
            });
        }
        let bits = match dict.get(b"Length") {
            None => 40,
            Some(value) => value.as_integer().ok_or(Error::Malformed {
                what: "/Length must be an integer",
                offset: None,
            })?,
        };
        let (length, key_length) = match bits {
            40 => (5, 40),
            48..=128 if bits % 8 == 0 => (
                usize::try_from(bits / 8).unwrap_or(16),
                u32::try_from(bits).unwrap_or(16),
            ),
            _ => {
                return Err(Error::Malformed {
                    what: "revision 2 to 4 keys are 40 to 128 bits, in whole bytes",
                    offset: None,
                });
            }
        };
        let owner = bytes(dict, b"O", 32)?;
        let user = bytes(dict, b"U", 32)?;
        let permissions = dict
            .get(b"P")
            .and_then(Object::as_integer)
            .ok_or(Error::Malformed {
                what: "encryption dictionary without /P",
                offset: None,
            })?;

        // Algorithm 2: the file key from the user password. The owner password
        // path (Algorithm 7) recovers the user password from `/O` first.
        let key = file_key(
            password,
            &owner,
            permissions,
            id,
            length,
            revision,
            encrypt_metadata,
        );
        if !check_user_password(&key, &user, id, revision) {
            let recovered = user_password_from_owner(password, &owner, length, revision);
            let owner_key = file_key(
                &recovered,
                &owner,
                permissions,
                id,
                length,
                revision,
                encrypt_metadata,
            );
            if !check_user_password(&owner_key, &user, id, revision) {
                return Err(Error::Malformed {
                    what: "wrong password for an encrypted document",
                    offset: None,
                });
            }
            let kind = Kind::Legacy {
                file_key: owner_key,
                aes,
            };
            return Ok(Self {
                kind: kind.clone(),
                string_kind: kind.clone(),
                stream_kind: kind.clone(),
                embedded_kind: kind,
                encrypt_metadata,
                permissions: 0,
                crypt_filters: BTreeMap::new(),
                version,
                revision,
                key_length,
            });
        }
        let kind = Kind::Legacy { file_key: key, aes };
        Ok(Self {
            kind: kind.clone(),
            string_kind: kind.clone(),
            stream_kind: kind.clone(),
            embedded_kind: kind,
            encrypt_metadata,
            permissions: 0,
            crypt_filters: BTreeMap::new(),
            version,
            revision,
            key_length,
        })
    }

    /// `/V 5 /R 6`: AES-256 with the file key directly.
    fn new_aes256(
        dict: &Dictionary,
        password: &[u8],
        encrypt_metadata: bool,
        crypt_filters: &BTreeMap<Vec<u8>, CryptFilter>,
    ) -> Result<Self> {
        let revision = integer(dict, b"R")?;
        if revision != 6 {
            return Err(Error::Malformed {
                what: "only revision 6 is supported (revision 5 is deprecated)",
                offset: None,
            });
        }
        if let Some(length) = dict.get(b"Length") {
            let length = length.as_integer().ok_or(Error::Malformed {
                what: "/Length must be an integer",
                offset: None,
            })?;
            if length != 256 {
                return Err(Error::Malformed {
                    what: "/V 5 requires a 256-bit key",
                    offset: None,
                });
            }
        }
        let (streams, strings, embedded) = resolve_classes(dict, crypt_filters)?;
        if streams == CryptFilter::Identity
            && strings == CryptFilter::Identity
            && embedded == CryptFilter::Identity
        {
            return Ok(Self {
                kind: Kind::Identity,
                string_kind: Kind::Identity,
                stream_kind: Kind::Identity,
                embedded_kind: Kind::Identity,
                encrypt_metadata,
                permissions: 0,
                crypt_filters: BTreeMap::new(),
                version: 5,
                revision,
                key_length: 256,
            });
        }
        if matches!(streams, CryptFilter::Rc4 | CryptFilter::Aes128)
            || matches!(strings, CryptFilter::Rc4 | CryptFilter::Aes128)
            || matches!(embedded, CryptFilter::Rc4 | CryptFilter::Aes128)
        {
            return Err(Error::Malformed {
                what: "crypt filter method does not match the AES-256 handler",
                offset: None,
            });
        }

        let password = r6_password(password);
        let owner = bytes(dict, b"O", 48)?;
        let user = bytes(dict, b"U", 48)?;

        // Algorithm 2.A: both passwords yield an intermediate key that unwraps
        // the file key from `/UE` or `/OE`. The user password path must decrypt
        // `/UE` too; using the hash itself as the file key only worked on files
        // that repeated the same mistake in their producer.
        let user_hash = hash_r6(password, &user[32..40], &[])?;
        let file_key = if user_hash == user[..32] {
            let intermediate = hash_r6(password, &user[40..48], &[])?;
            decrypt_file_key(dict, b"UE", &intermediate)?
        } else {
            let owner_hash = hash_r6(password, &owner[32..40], &user[..48])?;
            if owner_hash != owner[..32] {
                return Err(Error::Malformed {
                    what: "wrong password for an encrypted document",
                    offset: None,
                });
            }
            // The intermediate owner key uses the *key* salt, not the
            // validation salt the check above used.
            let owner_key = hash_r6(password, &owner[40..48], &user[..48])?;
            decrypt_file_key(dict, b"OE", &owner_key)?
        };

        let kind = Kind::Aes256 { file_key };
        let mut encryption = Self {
            kind: kind.clone(),
            string_kind: kind.clone(),
            stream_kind: kind.clone(),
            embedded_kind: kind,
            encrypt_metadata,
            permissions: 0,
            crypt_filters: BTreeMap::new(),
            version: 5,
            revision,
            key_length: 256,
        };
        encryption.set_classes(streams, strings, embedded)?;
        if let Some(perms) = dict.get(b"Perms") {
            let perms = perms.as_string().ok_or(Error::Malformed {
                what: "/Perms must be a string",
                offset: None,
            })?;
            encryption.check_perms(perms.as_bytes())?;
        }
        Ok(encryption)
    }

    /// Whether the metadata stream is encrypted.
    pub fn encrypt_metadata(&self) -> bool {
        self.encrypt_metadata
    }

    /// The `/P` permission bits from the encryption dictionary.
    pub fn permissions(&self) -> i64 {
        self.permissions
    }

    /// Non-secret details of the security handler.
    ///
    /// Names the handler version, revision, key length, `/EncryptMetadata`
    /// value, selected string/stream/embedded ciphers and `/CF` crypt filters.
    /// No key material or password-derived bytes are included.
    pub fn info(&self) -> EncryptionInfo {
        let cipher = |kind: &Kind| match kind {
            Kind::Identity => "Identity",
            Kind::Aes256 { .. } => "AES-256",
            Kind::Legacy { aes: true, .. } => "AES-128",
            Kind::Legacy { aes: false, .. } => "RC4",
        };
        let filter_cipher = |filter: CryptFilter| match filter {
            CryptFilter::Identity => "Identity",
            CryptFilter::Rc4 => "RC4",
            CryptFilter::Aes128 => "AES-128",
            CryptFilter::Aes256 => "AES-256",
        };
        EncryptionInfo {
            version: self.version,
            revision: self.revision,
            key_length: self.key_length,
            encrypt_metadata: self.encrypt_metadata,
            string_cipher: String::from(cipher(&self.string_kind)),
            stream_cipher: String::from(cipher(&self.stream_kind)),
            embedded_cipher: String::from(cipher(&self.embedded_kind)),
            crypt_filters: self
                .crypt_filters
                .iter()
                .map(|(name, filter)| {
                    (
                        String::from_utf8_lossy(name).into_owned(),
                        String::from(filter_cipher(*filter)),
                    )
                })
                .collect(),
        }
    }

    /// Whether this document's strings and streams carry no ciphertext.
    ///
    /// A `/V 5` file whose `/StmF` and `/StrF` are both `/Identity` is legal and
    /// appears in the wild (the corpus has one); nothing in it is encrypted, so
    /// no password can be wrong and every payload is returned as it is.
    pub fn is_identity(&self) -> bool {
        matches!(self.kind, Kind::Identity)
    }

    /// Whether stream payloads are decrypted when the object is read rather than
    /// when the stream is decoded.
    ///
    /// Revisions 2–4 derive a per-object key, so a stream can only be decrypted
    /// where its object number is known — which is [`crate::Document::get_object`],
    /// not [`crate::Document::decode_stream`].
    pub fn streams_are_decrypted_eagerly(&self) -> bool {
        matches!(self.kind, Kind::Legacy { .. })
    }

    /// Select independent string, stream and embedded-file handlers.
    fn set_classes(
        &mut self,
        streams: CryptFilter,
        strings: CryptFilter,
        embedded: CryptFilter,
    ) -> Result<()> {
        self.stream_kind = Self::class_kind(&self.kind, streams)?;
        self.string_kind = Self::class_kind(&self.kind, strings)?;
        self.embedded_kind = Self::class_kind(&self.kind, embedded)?;
        Ok(())
    }

    /// Return the handler for a stream's default class.
    fn stream_kind_for(&self, stream: &Stream) -> &Kind {
        if stream
            .dict()
            .get(b"Type")
            .and_then(Object::as_name)
            .is_some_and(|name| name == b"EmbeddedFile")
        {
            &self.embedded_kind
        } else {
            &self.stream_kind
        }
    }

    /// Clone the handler's key material into one class's cipher selection.
    fn class_kind(kind: &Kind, filter: CryptFilter) -> Result<Kind> {
        match (kind, filter) {
            (_, CryptFilter::Identity) => Ok(Kind::Identity),
            (Kind::Aes256 { file_key }, CryptFilter::Aes256) => Ok(Kind::Aes256 {
                file_key: *file_key,
            }),
            (Kind::Legacy { file_key, .. }, CryptFilter::Rc4) => Ok(Kind::Legacy {
                file_key: file_key.clone(),
                aes: false,
            }),
            (Kind::Legacy { file_key, .. }, CryptFilter::Aes128) => Ok(Kind::Legacy {
                file_key: file_key.clone(),
                aes: true,
            }),
            (Kind::Aes256 { .. }, CryptFilter::Rc4 | CryptFilter::Aes128) => {
                Err(Error::Malformed {
                    what: "crypt filter method does not match the AES-256 handler",
                    offset: None,
                })
            }
            (Kind::Legacy { .. }, CryptFilter::Aes256) => Err(Error::Malformed {
                what: "/V 4 cannot use an AESV3 crypt filter",
                offset: None,
            }),
            (Kind::Identity, _) => Err(Error::Malformed {
                what: "an /Identity security handler has no cipher",
                offset: None,
            }),
        }
    }

    /// Decrypt a string object.
    ///
    /// Revisions 2–4 key strings per object, so this entry point — which knows no
    /// object — is only enough for `/V 5`; use
    /// [`Encryption::decrypt_object_at`] when the object number is known.
    pub fn decrypt_string(&self, data: &[u8]) -> Result<Vec<u8>> {
        self.decrypt_with(&self.string_kind, data, None)
    }

    /// Decrypt a string that belongs to object `id`.
    pub fn decrypt_string_at(&self, data: &[u8], id: ObjectId) -> Result<Vec<u8>> {
        self.decrypt_with(&self.string_kind, data, Some(id))
    }

    /// Decrypt a stream payload, honouring the exceptions in §7.6.1:
    /// cross-reference streams are never encrypted, and `/Metadata` is left in
    /// the clear when `/EncryptMetadata` is false.
    pub fn decrypt_stream(&self, stream: &Stream) -> Result<Vec<u8>> {
        if self.streams_are_decrypted_eagerly() {
            // Already decrypted when the object was read; a second pass would
            // turn plaintext back into noise.
            return Ok(stream.data().to_vec());
        }
        self.decrypt_stream_at(stream, None)
    }

    /// Decrypt a stream payload known to belong to `id`.
    pub fn decrypt_stream_at(&self, stream: &Stream, id: Option<ObjectId>) -> Result<Vec<u8>> {
        match stream.dict().get(b"Type").and_then(Object::as_name) {
            Some(name) if name == b"XRef" => return Ok(stream.data().to_vec()),
            Some(name) if name == b"Metadata" && !self.encrypt_metadata => {
                return Ok(stream.data().to_vec());
            }
            _ => {}
        }
        self.decrypt_with(self.stream_kind_for(stream), stream.data(), id)
    }

    /// Encrypt a string that belongs to object `id`.
    ///
    /// The inverse of [`Encryption::decrypt_string_at`], for the objects an
    /// incremental update appends: revisions 2–4 key each string per object, so
    /// the number is not optional there.
    pub fn encrypt_string_at(&self, data: &[u8], id: ObjectId) -> Result<Vec<u8>> {
        self.encrypt_with(&self.string_kind, data, Some(id))
    }

    /// Encrypt a stream payload that belongs to object `id`.
    ///
    /// Honours the same exceptions as decryption: a cross-reference stream is
    /// never encrypted, and `/Metadata` stays in the clear when
    /// `/EncryptMetadata` is false (§7.6.1).
    pub fn encrypt_stream_at(&self, stream: &Stream, id: ObjectId) -> Result<Vec<u8>> {
        match stream.dict().get(b"Type").and_then(Object::as_name) {
            Some(name) if name == b"XRef" => return Ok(stream.data().to_vec()),
            Some(name) if name == b"Metadata" && !self.encrypt_metadata => {
                return Ok(stream.data().to_vec());
            }
            _ => {}
        }
        if let Some(name) = crate::crypt_filter::direct_crypt_name(stream.dict())? {
            return self.encrypt_named(stream.data(), Some(id), &name);
        }
        self.encrypt_with(self.stream_kind_for(stream), stream.data(), Some(id))
    }

    /// Encrypt every string and stream payload in an object graph.
    ///
    /// What [`Encryption::decrypt_object_at`] undoes: an object written by an
    /// incremental update has to reach the file in exactly the form the base
    /// document holds its own objects, or the appended section reads as noise.
    pub fn encrypt_object_at(&self, object: &Object, id: ObjectId) -> Result<Object> {
        match object {
            Object::String(string) => Ok(Object::String(crate::object::PdfString::literal(
                self.encrypt_with(&self.string_kind, string.as_bytes(), Some(id))?,
            ))),
            Object::Array(items) => {
                let mut encrypted = Vec::with_capacity(items.len());
                for item in items {
                    encrypted.push(self.encrypt_object_at(item, id)?);
                }
                Ok(Object::Array(encrypted))
            }
            Object::Dictionary(dict) => Ok(Object::Dictionary(self.encrypt_dictionary(dict, id)?)),
            Object::Stream(stream) => {
                let dict = self.encrypt_dictionary(stream.dict(), id)?;
                let data = self.encrypt_stream_at(stream, id)?;
                Ok(Object::Stream(Stream::new(dict, data)))
            }
            other => Ok(other.clone()),
        }
    }

    /// Encrypt a payload with the selected class's cipher.
    fn encrypt_with(&self, kind: &Kind, data: &[u8], id: Option<ObjectId>) -> Result<Vec<u8>> {
        match kind {
            Kind::Identity => Ok(data.to_vec()),
            Kind::Aes256 { file_key } => aes256_cbc_encrypt(file_key, data),
            Kind::Legacy { file_key, aes } => {
                let Some(id) = id else {
                    return Err(Error::Malformed {
                        what: "revisions 2 to 4 need the object number to derive a key",
                        offset: None,
                    });
                };
                let key = object_key(file_key, id.number, id.generation, *aes);
                if *aes {
                    aes128_cbc_encrypt(&key, id, data)
                } else {
                    Ok(rc4(&key, data))
                }
            }
        }
    }

    fn encrypt_dictionary(&self, dict: &Dictionary, id: ObjectId) -> Result<Dictionary> {
        // Collect, then convert once: `Dictionary::insert` scans every entry it
        // holds, so building a dictionary one insert at a time is quadratic in
        // the entry count. Parsed dictionaries have unique keys, so `insert`'s
        // replace-in-place semantics are never needed here.
        let mut encrypted = Vec::with_capacity(dict.len());
        for (name, value) in dict.iter() {
            encrypted.push((name.to_vec(), self.encrypt_object_at(value, id)?));
        }
        Ok(Dictionary::from(encrypted))
    }

    /// Decrypt every string inside an object graph.
    ///
    /// Stream *payloads* are left alone for `/V 5` — they are decrypted when the
    /// stream is read through [`crate::Document::decode_stream`], so the cached
    /// object keeps the bytes the file holds — and decrypted here for revisions
    /// 2–4, where the per-object key needs the object number. Strings inside a
    /// stream dictionary are decrypted either way, because they belong to the
    /// object graph.
    pub fn decrypt_object(&self, object: &Object) -> Result<Object> {
        self.decrypt_object_at(object, None)
    }

    /// Decrypt an object that is known to be number `id`.
    pub fn decrypt_object_at(&self, object: &Object, id: Option<ObjectId>) -> Result<Object> {
        match object {
            Object::String(string) => Ok(Object::String(crate::object::PdfString::literal(
                self.decrypt_with(&self.string_kind, string.as_bytes(), id)?,
            ))),
            Object::Array(items) => {
                let mut decrypted = Vec::with_capacity(items.len());
                for item in items {
                    decrypted.push(self.decrypt_object_at(item, id)?);
                }
                Ok(Object::Array(decrypted))
            }
            Object::Dictionary(dict) => Ok(Object::Dictionary(self.decrypt_dictionary(dict, id)?)),
            Object::Stream(stream) => {
                let dict = self.decrypt_dictionary(stream.dict(), id)?;
                let data = if self.streams_are_decrypted_eagerly() {
                    self.decrypt_stream_at(stream, id)?
                } else {
                    stream.data().to_vec()
                };
                Ok(Object::Stream(Stream::new(dict, data)))
            }
            other => Ok(other.clone()),
        }
    }

    fn decrypt_dictionary(&self, dict: &Dictionary, id: Option<ObjectId>) -> Result<Dictionary> {
        // As in `encrypt_dictionary`: a `Vec` and one `Dictionary::from`, not one
        // `insert` per entry (which is quadratic).
        let mut decrypted = Vec::with_capacity(dict.len());
        for (name, value) in dict.iter() {
            decrypted.push((name.to_vec(), self.decrypt_object_at(value, id)?));
        }
        Ok(Dictionary::from(decrypted))
    }

    /// Decrypt a payload with the selected class's cipher.
    fn decrypt_with(&self, kind: &Kind, data: &[u8], id: Option<ObjectId>) -> Result<Vec<u8>> {
        match kind {
            Kind::Identity => Ok(data.to_vec()),
            Kind::Aes256 { file_key } => aes256_cbc_decrypt(file_key, data),
            Kind::Legacy { file_key, aes } => {
                let Some(id) = id else {
                    return Err(Error::Malformed {
                        what: "revisions 2 to 4 need the object number to derive a key",
                        offset: None,
                    });
                };
                let key = object_key(file_key, id.number, id.generation, *aes);
                if *aes {
                    aes128_cbc_decrypt(&key, data)
                } else {
                    Ok(rc4(&key, data))
                }
            }
        }
    }

    /// The `/Perms` tamper check: bytes 9–11 must read `adb`.
    fn check_perms(&self, perms: &[u8]) -> Result<()> {
        if perms.len() != 16 {
            return Err(Error::Malformed {
                what: "/Perms must be 16 bytes",
                offset: None,
            });
        }
        let mut block = [0_u8; 16];
        block.copy_from_slice(perms);
        // AES-256 in ECB mode is a single block decryption; the `cipher` crate
        // exposes that directly.
        let Kind::Aes256 { file_key } = &self.kind else {
            return Ok(());
        };
        let cipher =
            Aes256::new_from_slice(file_key).map_err(|_| Error::malformed("AES-256 key length"))?;
        cipher.decrypt_block((&mut block).into());
        if &block[9..12] != b"adb" {
            return Err(Error::Malformed {
                what: "encryption /Perms does not verify",
                offset: None,
            });
        }
        Ok(())
    }
}

/// Unwrap a revision-6 encrypted file key (`/UE` or `/OE`) with AES-256-CBC
/// under the password's intermediate key and the fixed zero IV (Algorithm 2.A).
fn decrypt_file_key(
    dict: &Dictionary,
    field: &[u8],
    intermediate: &[u8; KEY_LENGTH],
) -> Result<[u8; KEY_LENGTH]> {
    let Some(value) = dict.get(field) else {
        return Err(Error::Malformed {
            what: if field == b"UE" {
                "encrypted document without /UE"
            } else {
                "encrypted document without /OE"
            },
            offset: None,
        });
    };
    let wrapped = value.as_string().ok_or(Error::Malformed {
        what: if field == b"UE" {
            "/UE must be a string"
        } else {
            "/OE must be a string"
        },
        offset: None,
    })?;
    let mut buffer = wrapped.as_bytes().to_vec();
    if buffer.len() != KEY_LENGTH {
        return Err(Error::Malformed {
            what: if field == b"UE" {
                "/UE must be 32 bytes"
            } else {
                "/OE must be 32 bytes"
            },
            offset: None,
        });
    }
    let decrypted = cbc::Decryptor::<Aes256>::new_from_slices(intermediate, &[0_u8; 16])
        .map_err(|_| Error::malformed("AES-256 key length"))?
        .decrypt_padded_mut::<NoPadding>(&mut buffer)
        .map_err(|_| Error::Malformed {
            what: "AES-256 decryption failed",
            offset: None,
        })?;
    let mut key = [0_u8; KEY_LENGTH];
    key.copy_from_slice(decrypted);
    Ok(key)
}

/// Algorithm 2: the file key from the user password (revisions 2–4).
fn file_key(
    password: &[u8],
    owner: &[u8],
    permissions: i64,
    id: &[u8],
    length: usize,
    revision: i64,
    encrypt_metadata: bool,
) -> Vec<u8> {
    let mut input = Vec::with_capacity(32 + 32 + 4 + id.len() + 4);
    input.extend_from_slice(&pad_password(password));
    input.extend_from_slice(&owner[..32]);
    // `/P` is a signed 32-bit integer written little-endian, low byte first.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let permissions = permissions as u32;
    input.extend_from_slice(&permissions.to_le_bytes());
    input.extend_from_slice(id);
    if revision >= 4 && !encrypt_metadata {
        input.extend_from_slice(&[0xFF; 4]);
    }
    let mut digest = md5(&input);
    if revision >= 3 {
        for _ in 0..50 {
            digest = md5(&digest[..length.min(16)]);
        }
    }
    digest[..length.min(16)].to_vec()
}

/// Algorithm 4 (`/R 2`) and Algorithm 5 (`/R 3`, 4): does the key fit `/U`?
fn check_user_password(key: &[u8], user: &[u8], id: &[u8], revision: i64) -> bool {
    if revision == 2 {
        return rc4(key, &pad_password(b"")) == user[..32];
    }
    let mut input = Vec::with_capacity(32 + id.len());
    input.extend_from_slice(&pad_password(b""));
    input.extend_from_slice(id);
    let mut value = md5(&input);
    rc4_in_place(key, &mut value);
    let mut round_key = alloc::vec![0_u8; key.len()];
    for round in 1..=19u8 {
        for (slot, key_byte) in round_key.iter_mut().zip(key) {
            *slot = key_byte ^ round;
        }
        rc4_in_place(&round_key, &mut value);
    }
    value[..16] == user[..16]
}

/// Algorithm 7: recover the user password from `/O` with the owner password.
fn user_password_from_owner(
    password: &[u8],
    owner: &[u8],
    length: usize,
    revision: i64,
) -> Vec<u8> {
    let mut digest = md5(&pad_password(password));
    if revision >= 3 {
        for _ in 0..50 {
            digest = md5(&digest);
        }
    }
    let key = &digest[..length.min(16)];
    if revision == 2 {
        return rc4(key, &owner[..32]);
    }
    let mut value = owner[..32].to_vec();
    rc4_in_place(key, &mut value);
    let mut round_key = alloc::vec![0_u8; key.len()];
    for round in 1..=19u8 {
        for (slot, key_byte) in round_key.iter_mut().zip(key) {
            *slot = key_byte ^ round;
        }
        rc4_in_place(&round_key, &mut value);
    }
    value
}

/// The 32-byte password buffer Algorithm 2 hashes: padded with the standard
/// trailer or truncated.
fn pad_password(password: &[u8]) -> [u8; 32] {
    const PADDING: [u8; 32] = [
        0x28, 0xBF, 0x4E, 0x5E, 0x4E, 0x75, 0x8A, 0x41, 0x64, 0x00, 0x4E, 0x56, 0xFF, 0xFA, 0x01,
        0x08, 0x2E, 0x2E, 0x00, 0xB6, 0xD0, 0x68, 0x3E, 0x80, 0x2F, 0x0C, 0xA9, 0xFE, 0x64, 0x53,
        0x69, 0x7A,
    ];
    let mut buffer = [0_u8; 32];
    let taken = password.len().min(32);
    buffer[..taken].copy_from_slice(&password[..taken]);
    buffer[taken..].copy_from_slice(&PADDING[..32 - taken]);
    buffer
}

/// Algorithm 1: the per-object key for revisions 2–4.
pub(crate) fn object_key(file_key: &[u8], number: u32, generation: u16, aes: bool) -> Vec<u8> {
    let mut input = Vec::with_capacity(file_key.len() + 5 + 4);
    input.extend_from_slice(file_key);
    input.extend_from_slice(&number.to_le_bytes()[..3]);
    input.extend_from_slice(&generation.to_le_bytes());
    if aes {
        // 7.6.2: AES-128 keys mix in this literal, RC4 keys do not.
        input.extend_from_slice(b"sAlT");
    }
    let digest = md5(&input);
    digest[..(file_key.len() + 5).min(16)].to_vec()
}

/// RC4 (7.6.2), the stream cipher revisions 2–4 use.
pub(crate) fn rc4(key: &[u8], data: &[u8]) -> Vec<u8> {
    let mut output = data.to_vec();
    rc4_in_place(key, &mut output);
    output
}

/// RC4 applied to `data` in place, so key-derivation loops reuse one buffer.
fn rc4_in_place(key: &[u8], data: &mut [u8]) {
    if key.is_empty() {
        return;
    }
    let mut state = [0_u8; 256];
    for (index, slot) in state.iter_mut().enumerate() {
        #[allow(clippy::cast_possible_truncation)]
        let index = index as u8;
        *slot = index;
    }
    let mut j = 0_u8;
    let mut key_at = 0_usize;
    for i in 0..256_u16 {
        let index = usize::from(i);
        j = j.wrapping_add(state[index]).wrapping_add(key[key_at]);
        state.swap(index, usize::from(j));
        key_at += 1;
        if key_at == key.len() {
            key_at = 0;
        }
    }
    let mut i = 0_u8;
    let mut j = 0_u8;
    for byte in data {
        i = i.wrapping_add(1);
        j = j.wrapping_add(state[usize::from(i)]);
        state.swap(usize::from(i), usize::from(j));
        let index = state[usize::from(i)].wrapping_add(state[usize::from(j)]);
        *byte ^= state[usize::from(index)];
    }
}

/// AES-128-CBC: a 16-byte IV, the ciphertext, and PKCS#7 padding (7.6.2).
pub(crate) fn aes128_cbc_decrypt(key: &[u8], data: &[u8]) -> Result<Vec<u8>> {
    if data.len() < 32 || !(data.len() - 16).is_multiple_of(16) {
        return Err(Error::Malformed {
            what: "AES-128 payload is not an IV followed by whole blocks",
            offset: None,
        });
    }
    let (iv, ciphertext) = data.split_at(16);
    let mut buffer = ciphertext.to_vec();
    let plaintext = cbc::Decryptor::<Aes128>::new_from_slices(key, iv)
        .map_err(|_| Error::malformed("AES-128 key or IV length"))?
        .decrypt_padded_mut::<NoPadding>(&mut buffer)
        .map_err(|_| Error::Malformed {
            what: "AES-128 decryption failed",
            offset: None,
        })?;
    Ok(unpad(plaintext))
}

pub(crate) fn aes256_cbc_decrypt(file_key: &[u8], data: &[u8]) -> Result<Vec<u8>> {
    if data.len() < 32 || !(data.len() - 16).is_multiple_of(16) {
        return Err(Error::Malformed {
            what: "AES-256 payload is not an IV followed by whole blocks",
            offset: None,
        });
    }
    let (iv, ciphertext) = data.split_at(16);
    let mut buffer = ciphertext.to_vec();
    let plaintext = cbc::Decryptor::<Aes256>::new_from_slices(file_key, iv)
        .map_err(|_| Error::malformed("AES-256 key or IV length"))?
        .decrypt_padded_mut::<NoPadding>(&mut buffer)
        .map_err(|_| Error::Malformed {
            what: "AES-256 decryption failed",
            offset: None,
        })?;
    Ok(unpad(plaintext))
}

/// AES-128-CBC encryption: an IV, then PKCS#7 padding and the ciphertext.
pub(crate) fn aes128_cbc_encrypt(key: &[u8], id: ObjectId, data: &[u8]) -> Result<Vec<u8>> {
    let iv = iv_for(key, &id, data);
    cbc::Encryptor::<Aes128>::new_from_slices(key, &iv)
        .map_err(|_| Error::malformed("AES-128 key or IV length"))
        .and_then(|cipher| finish_encryption(cipher, iv, data))
}

pub(crate) fn aes256_cbc_encrypt(file_key: &[u8], data: &[u8]) -> Result<Vec<u8>> {
    // Revisions 5 and 6 key with the file key itself, so the IV can only be
    // derived from it and the payload.
    let iv = iv_for(file_key, &ObjectId::new(0, 0), data);
    cbc::Encryptor::<Aes256>::new_from_slices(file_key, &iv)
        .map_err(|_| Error::malformed("AES-256 key or IV length"))
        .and_then(|cipher| finish_encryption(cipher, iv, data))
}

/// Pad, encrypt, and put the IV in front of the ciphertext.
fn finish_encryption<C>(cipher: C, iv: [u8; 16], data: &[u8]) -> Result<Vec<u8>>
where
    C: BlockEncryptMut,
{
    let mut buffer = alloc::vec![0_u8; data.len() + 16];
    buffer[..data.len()].copy_from_slice(data);
    let ciphertext = cipher
        .encrypt_padded_mut::<Pkcs7>(&mut buffer, data.len())
        .map_err(|_| Error::malformed("AES padding failed"))?;
    let mut out = Vec::with_capacity(16 + ciphertext.len());
    out.extend_from_slice(&iv);
    out.extend_from_slice(ciphertext);
    Ok(out)
}

/// The 16-byte IV an update uses: SHA-256 over the key, the object number and
/// the payload, truncated.
///
/// Derived rather than drawn from a random source, because the library has none
/// (`no_std`, and a random source is not something a PDF reader should decide
/// for its caller). It is unique per object and payload, and deterministic — so
/// the same edit saved twice is byte-identical, the same property `/ID`'s second
/// string has — at the cost of revealing that two appends carried the same
/// bytes for the same object, which an update never does.
fn iv_for(key: &[u8], id: &ObjectId, data: &[u8]) -> [u8; 16] {
    let mut hash = Sha256::new();
    hash.update(key);
    hash.update(id.number.to_le_bytes());
    hash.update(id.generation.to_le_bytes());
    hash.update(data);
    let digest = hash.finalize();
    let mut iv = [0_u8; 16];
    iv.copy_from_slice(&digest[..16]);
    iv
}

/// Algorithm 2.B: the revision 6 password hash.
///
/// `password` is the UTF-8 password truncated to 127 bytes (§7.6.4.3.3);
/// `udata` is empty for the user password and the 48-byte `/U` value for the
/// owner password. Returns the first 32 bytes of the final digest.
pub fn hash_r6(password: &[u8], salt: &[u8], udata: &[u8]) -> Result<[u8; KEY_LENGTH]> {
    let mut initial = Sha256::new();
    initial.update(password);
    initial.update(salt);
    initial.update(udata);
    let digest = initial.finalize();
    let mut key = [0_u8; 64];
    key[..32].copy_from_slice(&digest);
    let mut key_len = 32_usize;
    // One max-sized K1 buffer is reused across rounds: the first unit is
    // copied once and the remaining 63 repeat by doubling with copy_within,
    // avoiding a full zero-fill and 64 per-unit slice copies each round.
    let mut block = alloc::vec![0_u8; (password.len() + 64 + udata.len()) * 64];

    let mut round: u32 = 0;
    loop {
        let unit_len = password.len() + key_len + udata.len();
        let block_len = unit_len * 64;
        block[..password.len()].copy_from_slice(password);
        block[password.len()..password.len() + key_len].copy_from_slice(&key[..key_len]);
        block[password.len() + key_len..unit_len].copy_from_slice(udata);
        let mut filled = unit_len;
        while filled < block_len {
            let take = filled.min(block_len - filled);
            block.copy_within(0..take, filled);
            filled += take;
        }
        let block_slice = &mut block[..block_len];
        let mut cipher_key = [0_u8; 16];
        cipher_key.copy_from_slice(&key[..16]);
        let mut iv = [0_u8; 16];
        iv.copy_from_slice(&key[16..32]);
        crate::aes_fast::aes128_cbc_encrypt_in_place(&cipher_key, &iv, block_slice);
        let last = block_slice[block_len - 1];
        let checksum: u32 = block_slice[..16].iter().map(|byte| u32::from(*byte)).sum();
        match checksum % 3 {
            0 => {
                let digest = Sha256::digest(&*block_slice);
                key[..32].copy_from_slice(&digest);
                key_len = 32;
            }
            1 => {
                let digest = Sha384::digest(&*block_slice);
                key[..48].copy_from_slice(&digest);
                key_len = 48;
            }
            _ => {
                let digest = Sha512::digest(&*block_slice);
                key[..64].copy_from_slice(&digest);
                key_len = 64;
            }
        }
        round += 1;
        if round >= 64 && u32::from(last) <= round - 32 {
            break;
        }
        if round > 10_000 {
            return Err(Error::Malformed {
                what: "password hashing did not converge",
                offset: None,
            });
        }
    }
    let mut key_bytes = [0_u8; KEY_LENGTH];
    key_bytes.copy_from_slice(&key[..KEY_LENGTH]);
    Ok(key_bytes)
}

/// Remove PKCS#7 padding when it is valid; leave the data alone otherwise,
/// because some writers pad with zeros or not at all.
fn unpad(data: &[u8]) -> Vec<u8> {
    if data.is_empty() {
        return Vec::new();
    }
    let padding = usize::from(data[data.len() - 1]);
    if padding == 0 || padding > 16 || padding > data.len() {
        return data.to_vec();
    }
    if data[data.len() - padding..]
        .iter()
        .all(|byte| usize::from(*byte) == padding)
    {
        return data[..data.len() - padding].to_vec();
    }
    data.to_vec()
}

/// Resolve the three default classes; `/EFF` inherits `/StmF` when absent.
fn resolve_classes(
    dict: &Dictionary,
    filters: &BTreeMap<Vec<u8>, CryptFilter>,
) -> Result<(CryptFilter, CryptFilter, CryptFilter)> {
    let streams = resolve_stmf(dict, filters, b"StmF")?;
    let strings = resolve_stmf(dict, filters, b"StrF")?;
    let embedded = if dict.get(b"EFF").is_some() {
        resolve_stmf(dict, filters, b"EFF")?
    } else {
        streams
    };
    Ok((streams, strings, embedded))
}

/// The declared legacy key length in bits, defaulting to 40 like the standard.
fn legacy_key_bits(dict: &Dictionary) -> u32 {
    match dict.get(b"Length").and_then(Object::as_integer) {
        Some(bits) if bits == 40 || ((48..=128).contains(&bits) && bits % 8 == 0) => {
            u32::try_from(bits).unwrap_or(40)
        }
        _ => 40,
    }
}

fn integer(dict: &Dictionary, key: &[u8]) -> Result<i64> {
    dict.get(key)
        .and_then(Object::as_integer)
        .ok_or(Error::Malformed {
            what: "encryption dictionary without /V and /R integers",
            offset: None,
        })
}

fn bytes(dict: &Dictionary, key: &[u8], length: usize) -> Result<Vec<u8>> {
    let value = dict
        .get(key)
        .and_then(Object::as_string)
        .ok_or(Error::Malformed {
            what: "encryption dictionary without /U and /O strings",
            offset: None,
        })?;
    if value.as_bytes().len() != length {
        return Err(Error::Malformed {
            what: "/U and /O must be 48 bytes for revision 6",
            offset: None,
        });
    }
    Ok(value.as_bytes().to_vec())
}

#[cfg(test)]
mod nist;
#[cfg(test)]
mod tests;
