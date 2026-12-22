//! Building the standard security handler for a new document (§7.6).
//!
//! [`DocumentBuilder::encrypt`](crate::DocumentBuilder::encrypt) records the
//! parameters in [`WriteEncryption`]; [`crate::write_encryption_save`] asks it
//! for a [`Prepared`] handler once the plaintext object graph is fixed, then
//! uses that handler's [`Encryptor`] on every string and stream, and writes
//! its [`Prepared::dictionary`] as the plain `/Encrypt` object.
//!
//! The output is `/V 5 /R 6` (AES-256): `/U`, `/O`, `/UE`, `/OE` and `/Perms`
//! are computed exactly as a revision-6 reader checks them (Algorithms 2.A and
//! 2.B), so [`crate::Document::open_with_password`] accepts either password.
//!
//! ## Deterministic derivation
//!
//! This crate has no random source: it builds `no_std` and takes no dependency
//! that could seed one. A new file therefore derives its secrets rather than
//! drawing them:
//!
//! - The four 8-byte salts are domain-separated SHA-256 digests of the
//!   plaintext document fingerprint (the object graph before encryption), so
//!   different documents get different salts.
//! - The 32-byte file key is Algorithm 2.B applied to the user password with a
//!   fifth domain-separated salt. Checking a guessed password therefore costs
//!   one Algorithm 2.B, the same work as the standard `/U` check; it is not a
//!   fast hash.
//! - `/UE` and `/OE` wrap that file key with the standard Algorithm 2.A keys
//!   (AES-256-CBC, zero IV, no padding), so both passwords recover the same
//!   key, and the owner password path is the standard one.
//! - `/Perms` is encrypted with AES-256-ECB under the file key as §7.6.4.3.4
//!   requires; its trailing four "random" bytes are derived too.
//! - Each string or stream payload gets a fresh, deterministic IV: SHA-256
//!   over the file key, the object id, a per-payload sequence number, the
//!   plaintext length and the plaintext, truncated to 16 bytes. A sequence
//!   number keeps two identical strings in one object from sharing an IV.
//!
//! The consequence is stated in the public documentation rather than hidden:
//! saving the same document with the same passwords and permissions is
//! byte-identical (the property incremental saves and `/ID` already have), and
//! the salts and file key are derived rather than independent random values.
//! Empty passwords behave as the standard specifies: an empty user password
//! opens the file without a password, and an empty owner password makes the
//! owner key computable by anyone.

use core::fmt;

use aes::Aes256;
use aes::cipher::{
    BlockEncrypt, BlockEncryptMut, KeyInit, KeyIvInit,
    block_padding::{NoPadding, Pkcs7},
};
use alloc::vec::Vec;
use sha2::{Digest, Sha256};

use crate::crypto::{KEY_LENGTH, hash_r6, r6_password};
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId, PdfString, Stream};

/// The encryption a [`crate::DocumentBuilder`] will apply on save.
#[derive(Clone)]
pub(crate) struct WriteEncryption {
    user_password: Vec<u8>,
    owner_password: Vec<u8>,
    permissions: i64,
}

impl fmt::Debug for WriteEncryption {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("WriteEncryption")
            .field("user_password", &"<redacted>")
            .field("owner_password", &"<redacted>")
            .field("permissions", &self.permissions)
            .finish()
    }
}

impl WriteEncryption {
    pub(crate) fn new(user_password: &[u8], owner_password: &[u8], permissions: i64) -> Self {
        Self {
            user_password: r6_password(user_password).to_vec(),
            owner_password: r6_password(owner_password).to_vec(),
            permissions,
        }
    }

    /// Derive the keys and encryption dictionary for `fingerprint`.
    pub(crate) fn prepare(&self, fingerprint: &[u8; 32]) -> Result<Prepared> {
        let permissions = i32::try_from(self.permissions).map_err(|_| Error::Malformed {
            what: "encryption permissions must fit a signed 32-bit integer",
            offset: None,
        })?;
        let user_salt_check = salt(fingerprint, b"pdf2-user-validation-salt-v1");
        let user_salt_key = salt(fingerprint, b"pdf2-user-key-salt-v1");
        let owner_salt_check = salt(fingerprint, b"pdf2-owner-validation-salt-v1");
        let owner_salt_key = salt(fingerprint, b"pdf2-owner-key-salt-v1");
        let file_key_salt = salt(fingerprint, b"pdf2-file-key-salt-v1");

        // The file key is a slow (Algorithm 2.B) function of the user
        // password and a document salt, never a fast digest of either.
        let file_key = hash_r6(&self.user_password, &file_key_salt, &[])?;

        // `/U`: validation hash, validation salt, key salt.
        let mut u = Vec::with_capacity(48);
        u.extend_from_slice(&hash_r6(&self.user_password, &user_salt_check, &[])?);
        u.extend_from_slice(&user_salt_check);
        u.extend_from_slice(&user_salt_key);
        let user_intermediate = hash_r6(&self.user_password, &user_salt_key, &[])?;
        let ue = wrap_file_key(&user_intermediate, &file_key)?;

        // `/O`: the owner validation and key hashes include `/U` as udata.
        let mut o = Vec::with_capacity(48);
        let owner_check = hash_r6(&self.owner_password, &owner_salt_check, &u)?;
        o.extend_from_slice(&owner_check);
        o.extend_from_slice(&owner_salt_check);
        o.extend_from_slice(&owner_salt_key);
        let owner_intermediate = hash_r6(&self.owner_password, &owner_salt_key, &u)?;
        let oe = wrap_file_key(&owner_intermediate, &file_key)?;

        let perms = encrypt_perms(&file_key, permissions, fingerprint)?;

        let mut standard = Dictionary::new();
        standard.insert("AuthEvent", Object::name("DocOpen"));
        standard.insert("CFM", Object::name("AESV3"));
        standard.insert("Length", Object::Integer(32));
        let mut filters = Dictionary::new();
        filters.insert("StdCF", Object::Dictionary(standard));

        let mut dictionary = Dictionary::new();
        dictionary.insert("Filter", Object::name("Standard"));
        dictionary.insert("V", Object::Integer(5));
        dictionary.insert("R", Object::Integer(6));
        dictionary.insert("Length", Object::Integer(256));
        dictionary.insert("CF", Object::Dictionary(filters));
        dictionary.insert("StmF", Object::name("StdCF"));
        dictionary.insert("StrF", Object::name("StdCF"));
        dictionary.insert("U", hex_string(u));
        dictionary.insert("O", hex_string(o));
        dictionary.insert("UE", hex_string(ue));
        dictionary.insert("OE", hex_string(oe));
        dictionary.insert("Perms", hex_string(perms));
        dictionary.insert("P", Object::Integer(i64::from(permissions)));
        dictionary.insert("EncryptMetadata", Object::Boolean(true));

        Ok(Prepared {
            file_key,
            dictionary,
        })
    }
}

/// One prepared `/V 5 /R 6` handler: its file key and `/Encrypt` dictionary.
pub(crate) struct Prepared {
    file_key: [u8; KEY_LENGTH],
    dictionary: Dictionary,
}

impl Prepared {
    /// The plain `/Encrypt` dictionary to write as its own unencrypted object.
    pub(crate) fn dictionary(&self) -> Dictionary {
        self.dictionary.clone()
    }

    /// A fresh encryptor for the strings and streams of one save.
    pub(crate) fn encryptor(&self) -> Encryptor {
        Encryptor {
            file_key: self.file_key,
            sequence: 0,
        }
    }
}

/// AES-256-CBC encryptor with the per-payload IV schedule described above.
pub(crate) struct Encryptor {
    file_key: [u8; KEY_LENGTH],
    sequence: u64,
}

impl Encryptor {
    /// Encrypt one stream's dictionary strings and raw payload.
    ///
    /// A `/Type /XRef` stream is left in the clear because §7.6.1 exempts
    /// cross-reference streams from encryption.
    pub(crate) fn encrypt_stream(&mut self, stream: &Stream, id: ObjectId) -> Result<Stream> {
        if stream
            .dict()
            .get(b"Type")
            .and_then(Object::as_name)
            .is_some_and(|name| name == b"XRef")
        {
            return Ok(stream.clone());
        }
        let mut dict = Dictionary::new();
        for (name, value) in stream.dict().iter() {
            dict.insert(name.to_vec(), self.encrypt_object(value, id)?);
        }
        let data = self.encrypt_bytes(stream.data(), id, 1)?;
        Ok(Stream::new(dict, data))
    }

    /// Encrypt every string in an object graph; stream payloads are encrypted by
    /// [`Encryptor::encrypt_stream`].
    fn encrypt_object(&mut self, object: &Object, id: ObjectId) -> Result<Object> {
        match object {
            Object::String(string) => {
                let data = self.encrypt_bytes(string.as_bytes(), id, 0)?;
                Ok(Object::String(PdfString::hex(data)))
            }
            Object::Array(items) => {
                let mut out = Vec::with_capacity(items.len());
                for item in items {
                    out.push(self.encrypt_object(item, id)?);
                }
                Ok(Object::Array(out))
            }
            Object::Dictionary(dict) => {
                let mut out = Dictionary::new();
                for (name, value) in dict.iter() {
                    out.insert(name.to_vec(), self.encrypt_object(value, id)?);
                }
                Ok(Object::Dictionary(out))
            }
            Object::Stream(stream) => Ok(Object::Stream(self.encrypt_stream(stream, id)?)),
            other => Ok(other.clone()),
        }
    }

    fn encrypt_bytes(&mut self, data: &[u8], id: ObjectId, kind: u8) -> Result<Vec<u8>> {
        let sequence = self.sequence;
        self.sequence = self.sequence.wrapping_add(1);
        let iv = self.iv(id, kind, sequence, data);
        aes256_cbc_encrypt(&self.file_key, &iv, data)
    }

    fn iv(&self, id: ObjectId, kind: u8, sequence: u64, data: &[u8]) -> [u8; 16] {
        let mut hash = Sha256::new();
        hash.update(b"pdf2-write-iv-v1");
        hash.update(self.file_key);
        hash.update(id.number.to_le_bytes());
        hash.update(id.generation.to_le_bytes());
        hash.update([kind]);
        hash.update(sequence.to_le_bytes());
        hash.update((data.len() as u64).to_le_bytes());
        hash.update(data);
        let digest = hash.finalize();
        let mut iv = [0_u8; 16];
        iv.copy_from_slice(&digest[..16]);
        iv
    }
}

/// An 8-byte salt for `domain`, derived from the plaintext fingerprint.
fn salt(fingerprint: &[u8; 32], domain: &[u8]) -> [u8; 8] {
    let mut hash = Sha256::new();
    hash.update(domain);
    hash.update(fingerprint);
    let digest = hash.finalize();
    let mut salt = [0_u8; 8];
    salt.copy_from_slice(&digest[..8]);
    salt
}

fn hex_string(bytes: impl Into<Vec<u8>>) -> Object {
    Object::String(PdfString::hex(bytes))
}

/// Algorithm 2.A's key wrap: AES-256-CBC, zero IV, no padding, 32 bytes in
/// and 32 bytes out.
fn wrap_file_key(wrapping_key: &[u8; 32], file_key: &[u8; 32]) -> Result<[u8; 32]> {
    let mut buffer = *file_key;
    let cipher = cbc::Encryptor::<Aes256>::new_from_slices(wrapping_key, &[0_u8; 16])
        .map_err(|_| Error::malformed("AES-256 key or IV length"))?;
    let encrypted = cipher
        .encrypt_padded_mut::<NoPadding>(&mut buffer, KEY_LENGTH)
        .map_err(|_| Error::malformed("AES-256 key wrap failed"))?;
    let mut out = [0_u8; KEY_LENGTH];
    out.copy_from_slice(encrypted);
    Ok(out)
}

/// The encrypted `/Perms` block: `/P`, 0xFFFFFFFF, `T`, `adb`, 4 derived bytes.
fn encrypt_perms(
    file_key: &[u8; KEY_LENGTH],
    permissions: i32,
    fingerprint: &[u8; 32],
) -> Result<[u8; 16]> {
    let mut block = [0_u8; 16];
    block[..4].copy_from_slice(&permissions.to_le_bytes());
    block[4..8].copy_from_slice(&[0xFF; 4]);
    block[8] = b'T';
    block[9..12].copy_from_slice(b"adb");
    let mut pad_hash = Sha256::new();
    pad_hash.update(b"pdf2-perms-pad-v1");
    pad_hash.update(fingerprint);
    let pad = pad_hash.finalize();
    block[12..16].copy_from_slice(&pad[..4]);
    let cipher =
        Aes256::new_from_slice(file_key).map_err(|_| Error::malformed("AES-256 key length"))?;
    cipher.encrypt_block((&mut block).into());
    Ok(block)
}

/// AES-256-CBC with PKCS#7 padding, prefixed by the 16-byte IV.
fn aes256_cbc_encrypt(file_key: &[u8; KEY_LENGTH], iv: &[u8; 16], data: &[u8]) -> Result<Vec<u8>> {
    let mut buffer = alloc::vec![0_u8; data.len() + 16];
    buffer[..data.len()].copy_from_slice(data);
    let cipher = cbc::Encryptor::<Aes256>::new_from_slices(file_key, iv)
        .map_err(|_| Error::malformed("AES-256 key or IV length"))?;
    let ciphertext = cipher
        .encrypt_padded_mut::<Pkcs7>(&mut buffer, data.len())
        .map_err(|_| Error::malformed("AES-256 padding failed"))?;
    let mut out = Vec::with_capacity(16 + ciphertext.len());
    out.extend_from_slice(iv);
    out.extend_from_slice(ciphertext);
    Ok(out)
}
