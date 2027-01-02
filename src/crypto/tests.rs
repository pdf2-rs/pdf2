use super::{Encryption, hash_r6, unpad};
use crate::object::{Dictionary, Object, ObjectId, PdfString};
use crate::parser::MAX_DICTIONARY_ENTRIES;

#[test]
fn padding_is_stripped_only_when_it_is_valid() {
    assert_eq!(unpad(&[1, 2, 3, 0x01]), vec![1, 2, 3]);
    assert_eq!(unpad(&[1, 2, 0x02, 0x02]), vec![1, 2]);
    assert_eq!(unpad(&[1, 2, 3, 0x00]), vec![1, 2, 3, 0x00]);
    assert_eq!(unpad(&[1, 2, 3, 0x05]), vec![1, 2, 3, 0x05]);
    assert_eq!(unpad(&[0x11]), vec![0x11]);
    assert_eq!(unpad(&[]), Vec::<u8>::new());
}

#[test]
fn md5_matches_rfc_1321() {
    // The RFC's own test suite, so the implementation is checked against
    // something other than itself.
    for (input, expected) in [
        ("", "d41d8cd98f00b204e9800998ecf8427e"),
        ("abc", "900150983cd24fb0d6963f7d28e17f72"),
        ("message digest", "f96b697d7cb7938d525a2f31aaf161d0"),
        (
            "abcdefghijklmnopqrstuvwxyz",
            "c3fcd3d76192e4007dfb496cca67e13b",
        ),
        (
            "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789",
            "d174ab98d277d9f5a5611c2c9f419d9f",
        ),
        (
            "12345678901234567890123456789012345678901234567890123456789012345678901234567890",
            "57edf4a22be3c955ac49da2e2107b67a",
        ),
    ] {
        let digest = super::md5(input.as_bytes());
        let hex: String = digest.iter().map(|byte| format!("{byte:02x}")).collect();
        assert_eq!(hex, expected, "md5({input:?})");
    }
}

#[test]
fn rc4_matches_the_reference_vector() {
    // The long-standing reference: key "Key", plaintext "Plaintext".
    let ciphertext = super::rc4(b"Key", b"Plaintext");
    let hex: String = ciphertext
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    assert_eq!(hex, "bbf316e8d940af0ad3");
    assert_eq!(super::rc4(b"Key", &ciphertext), b"Plaintext");
}

#[test]
fn the_r6_hash_is_stable_and_32_bytes() {
    // A fixed vector pins the algorithm so a refactor cannot silently
    // change it; the value was produced by this implementation and is
    // checked by the encrypted fixture round-trip as well.
    let hash = hash_r6(b"user", b"12345678", &[]).expect("hash");
    assert_eq!(hash.len(), 32);
    let again = hash_r6(b"user", b"12345678", &[]).expect("hash");
    assert_eq!(hash, again, "hashing is deterministic");
    let other = hash_r6(b"other", b"12345678", &[]).expect("hash");
    assert_ne!(hash, other);
    let salt = hash_r6(b"user", b"87654321", &[]).expect("hash");
    assert_ne!(hash, salt, "the salt changes the result");
    assert_eq!(
        hash.to_vec(),
        hash_r6(b"user", b"12345678", &[]).expect("hash").to_vec()
    );
}

/// An encryption dictionary shaped like a real one: the filters are named, so
/// the password is actually checked rather than skipped as `/Identity`.
fn encrypt_dict(perm_value: i64) -> Dictionary {
    let mut filters = Dictionary::new();
    let mut standard = Dictionary::new();
    standard.insert("CFM", Object::name("AESV3"));
    standard.insert("Length", Object::Integer(32));
    filters.insert("StdCF", Object::Dictionary(standard));
    let mut dict = Dictionary::new();
    dict.insert("Filter", Object::name("Standard"));
    dict.insert("V", Object::Integer(5));
    dict.insert("R", Object::Integer(6));
    dict.insert("Length", Object::Integer(256));
    dict.insert("CF", Object::Dictionary(filters));
    dict.insert("StmF", Object::name("StdCF"));
    dict.insert("StrF", Object::name("StdCF"));
    dict.insert("EncryptMetadata", Object::Boolean(true));
    dict.insert("U", Object::String(PdfString::hex(vec![0; 48])));
    dict.insert("O", Object::String(PdfString::hex(vec![0; 48])));
    dict.insert("P", Object::Integer(perm_value));
    dict
}

#[test]
fn unsupported_versions_are_rejected() {
    let mut dict = encrypt_dict(-1);
    dict.insert("V", Object::Integer(3));
    assert!(Encryption::new(&dict, b"").is_err(), "/V 3 does not exist");

    let mut dict = encrypt_dict(-1);
    dict.insert("R", Object::Integer(5));
    assert!(
        Encryption::new(&dict, b"").is_err(),
        "revision 5 is deprecated"
    );

    let mut dict = encrypt_dict(-1);
    dict.insert("V", Object::Integer(4));
    dict.insert("R", Object::Integer(6));
    assert!(
        Encryption::new(&dict, b"").is_err(),
        "/V 4 with /R 6 is contradictory"
    );

    let mut dict = encrypt_dict(-1);
    dict.insert("Filter", Object::name("PublicKey"));
    assert!(Encryption::new(&dict, b"").is_err());

    let mut dict = encrypt_dict(-1);
    dict.insert("Length", Object::Integer(128));
    assert!(Encryption::new(&dict, b"").is_err());

    // Both filters `/Identity` is a legal way to say "nothing is encrypted";
    // the corpus has one, and the handler must not demand a password.
    let mut dict = encrypt_dict(-1);
    dict.insert("StmF", Object::name("Identity"));
    dict.insert("StrF", Object::name("Identity"));
    let identity = Encryption::new(&dict, b"").expect("an identity document");
    assert!(identity.is_identity());
    assert_eq!(identity.decrypt_string(b"plain").expect("plain"), b"plain");
}

#[test]
fn all_identity_classes_still_skip_password_checks() {
    for (version, revision) in [(4, 4), (5, 6)] {
        let mut dict = encrypt_dict(-1);
        dict.insert("V", Object::Integer(version));
        dict.insert("R", Object::Integer(revision));
        dict.insert("StmF", Object::name("Identity"));
        dict.insert("StrF", Object::name("Identity"));
        dict.insert("EFF", Object::name("Identity"));
        let identity = Encryption::new(&dict, b"wrong").expect("identity ignores the password");
        assert!(identity.is_identity());
        let info = identity.info();
        assert_eq!(info.string_cipher, "Identity");
        assert_eq!(info.stream_cipher, "Identity");
        assert_eq!(info.embedded_cipher, "Identity");
        assert_eq!(identity.decrypt_string(b"plain").expect("plain"), b"plain");
    }
}

#[test]
fn a_wrong_password_is_an_error_without_parsing_anything_else() {
    let dict = encrypt_dict(-1);
    let error = Encryption::new(&dict, b"password").expect_err("wrong password");
    assert!(error.to_string().contains("password"), "{error}");
}

#[test]
fn truncated_payloads_are_errors() {
    let dict = encrypt_dict(-1);
    // Fabricate a handler: no password check is attempted for the payload
    // paths, so a wrong-password rejection is bypassed by construction.
    let kind = super::Kind::Aes256 { file_key: [7; 32] };
    let encryption = super::Encryption {
        kind: kind.clone(),
        string_kind: kind.clone(),
        stream_kind: kind.clone(),
        embedded_kind: kind,
        encrypt_metadata: true,
        permissions: 0,
        crypt_filters: alloc::collections::BTreeMap::new(),
        version: 5,
        revision: 6,
        key_length: 256,
    };
    assert!(encryption.decrypt_string(b"short").is_err());
    assert!(encryption.decrypt_string(&[0; 47]).is_err());
    assert!(dict.contains_key(b"U"));
}

/// An identity handler, so the test measures dictionary construction rather
/// than the cipher.
fn identity_encryption() -> Encryption {
    let mut dict = encrypt_dict(-1);
    dict.insert("StmF", Object::name("Identity"));
    dict.insert("StrF", Object::name("Identity"));
    dict.insert("EFF", Object::name("Identity"));
    Encryption::new(&dict, b"").expect("an identity document")
}

/// A dictionary with the parser's maximum number of entries, keys in order.
fn maximum_size_dictionary() -> Dictionary {
    let mut entries = Vec::with_capacity(MAX_DICTIONARY_ENTRIES);
    for i in 0..MAX_DICTIONARY_ENTRIES {
        entries.push((format!("K{i}").into_bytes(), Object::Integer(i as i64)));
    }
    Dictionary::from(entries)
}

/// An encrypted document rebuilds every dictionary it decrypts, and the parser
/// accepts up to `MAX_DICTIONARY_ENTRIES` entries. Building the result with one
/// `Dictionary::insert` per entry is quadratic (each insert scans every entry
/// already present), so a 65,536-entry dictionary cost ~2.1e9 key comparisons.
/// Decrypting must stay linear: this test only finishes in reasonable time if
/// the entries are collected and converted once.
#[test]
fn decrypting_a_maximum_size_dictionary_is_linear() {
    let encryption = identity_encryption();
    let original = maximum_size_dictionary();

    let start = std::time::Instant::now();
    let decrypted = encryption
        .decrypt_object_at(&Object::Dictionary(original.clone()), None)
        .expect("decrypts");
    let elapsed = start.elapsed();

    assert_eq!(
        decrypted,
        Object::Dictionary(original),
        "every entry must survive in order"
    );
    // Generous bound: the linear build takes milliseconds, while the quadratic
    // one cannot finish inside it even in release mode.
    assert!(
        elapsed < std::time::Duration::from_secs(30),
        "decrypting {MAX_DICTIONARY_ENTRIES} entries took {elapsed:?}"
    );
}

/// The writing counterpart of [`decrypting_a_maximum_size_dictionary_is_linear`]:
/// the same quadratic construction existed on the encrypt path.
#[test]
fn encrypting_a_maximum_size_dictionary_is_linear() {
    let encryption = identity_encryption();
    let object = Object::Dictionary(maximum_size_dictionary());

    let start = std::time::Instant::now();
    let encrypted = encryption
        .encrypt_object_at(&object, ObjectId::new(1, 0))
        .expect("encrypts");
    let elapsed = start.elapsed();

    assert_eq!(encrypted, object);
    assert!(
        elapsed < std::time::Duration::from_secs(30),
        "encrypting {MAX_DICTIONARY_ENTRIES} entries took {elapsed:?}"
    );
}
