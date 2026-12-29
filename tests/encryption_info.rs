//! Non-secret encryption-handler details on `Document::encryption_info`.
//!
//! Covers the unencrypted twin, the generated revision 6 AES-256 fixture, the
//! revision 4 RC4 and AES-128 fixtures, named `/CF` entries and mixed
//! string/stream/embedded classes, and a builder-encrypted document.

use std::collections::BTreeMap;

use pdf2::{Document, EncryptionInfo, Rect};

const R6: &[u8] = include_bytes!("fixtures/encrypted-r6.pdf");
const RC4: &[u8] = include_bytes!("fixtures/encrypted-r4-rc4.pdf");
const AES: &[u8] = include_bytes!("fixtures/encrypted-r4-aes.pdf");
const PLAIN: &[u8] = include_bytes!("fixtures/plain-twin.pdf");
const CRYPT_R6: &[u8] = include_bytes!("fixtures/crypt-r6.pdf");
const CRYPT_R4: &[u8] = include_bytes!("fixtures/crypt-r4.pdf");
const CLASSES_R6: &[u8] = include_bytes!("fixtures/crypt-classes-r6.pdf");
const CLASSES_R4: &[u8] = include_bytes!("fixtures/crypt-classes-r4.pdf");
const USER: &[u8] = b"user";

fn details(bytes: &[u8]) -> EncryptionInfo {
    Document::open_with_password(bytes, USER)
        .expect("encrypted document opens")
        .encryption_info()
        .expect("info reads without error")
        .expect("encrypted document has encryption info")
}

fn filters(entries: &[(&str, &str)]) -> BTreeMap<String, String> {
    entries
        .iter()
        .map(|(name, cipher)| ((*name).to_owned(), (*cipher).to_owned()))
        .collect()
}

#[test]
fn unencrypted_documents_have_no_encryption_info() {
    let document = Document::open(PLAIN).expect("plain document opens");
    assert_eq!(document.encryption_info().expect("no error"), None);
}

#[test]
fn revision_6_fixture_reports_its_aes256_handler() {
    let info = details(R6);
    assert_eq!(info.version, 5);
    assert_eq!(info.revision, 6);
    assert_eq!(info.key_length, 256);
    assert!(info.encrypt_metadata);
    assert_eq!(info.string_cipher, "AES-256");
    assert_eq!(info.stream_cipher, "AES-256");
    assert_eq!(info.embedded_cipher, "AES-256");
    assert_eq!(info.crypt_filters, filters(&[("StdCF", "AES-256")]));
    let debug = format!("{info:?}").to_lowercase();
    assert!(!debug.contains("647eea44"), "{debug}");
    assert!(!debug.contains("user"), "{debug}");
}

#[test]
fn legacy_fixtures_report_rc4_and_aes128_handlers() {
    for (bytes, cipher) in [(RC4, "RC4"), (AES, "AES-128")] {
        let info = details(bytes);
        assert_eq!(info.version, 4);
        assert_eq!(info.revision, 4);
        assert_eq!(info.key_length, 128);
        assert!(info.encrypt_metadata);
        assert_eq!(info.string_cipher, cipher);
        assert_eq!(info.stream_cipher, cipher);
        assert_eq!(info.embedded_cipher, cipher);
        assert_eq!(info.crypt_filters, filters(&[("StdCF", cipher)]));
    }
}

#[test]
fn encrypt_metadata_false_is_reported_without_changing_decryption() {
    // Same-length edit: R6 key derivation does not mix /EncryptMetadata.
    let mut bytes = R6.to_vec();
    let from = b"/EncryptMetadata true ";
    let to = b"/EncryptMetadata false";
    assert_eq!(from.len(), to.len());
    let at = bytes
        .windows(from.len())
        .position(|window| window == from)
        .expect("metadata flag in the fixture");
    bytes[at..at + from.len()].copy_from_slice(to);
    let document = Document::open_with_password(&bytes[..], USER).expect("document opens");
    let info = document
        .encryption_info()
        .expect("info")
        .expect("encrypted");
    assert!(!info.encrypt_metadata);
    assert_eq!(info.version, 5);
    assert_eq!(info.revision, 6);
    assert_eq!(document.page_count().expect("pages"), 1);
}

#[test]
fn crypt_filter_names_and_selected_classes_are_reported() {
    let r6 = details(CRYPT_R6);
    assert_eq!(
        r6.crypt_filters,
        filters(&[("AltCF", "Identity"), ("StdCF", "AES-256")])
    );
    let r4 = details(CRYPT_R4);
    assert_eq!(
        r4.crypt_filters,
        filters(&[
            ("NoneCF", "Identity"),
            ("Rc4CF", "RC4"),
            ("StdCF", "AES-128"),
        ])
    );

    let classes_r6 = details(CLASSES_R6);
    assert_eq!(classes_r6.string_cipher, "Identity");
    assert_eq!(classes_r6.stream_cipher, "AES-256");
    assert_eq!(classes_r6.embedded_cipher, "Identity");
    assert_eq!(
        classes_r6.crypt_filters,
        filters(&[("AltCF", "Identity"), ("StdCF", "AES-256")])
    );

    let classes_r4 = details(CLASSES_R4);
    assert_eq!(classes_r4.string_cipher, "Identity");
    assert_eq!(classes_r4.stream_cipher, "AES-128");
    assert_eq!(classes_r4.embedded_cipher, "RC4");
    assert_eq!(
        classes_r4.crypt_filters,
        filters(&[
            ("NoneCF", "Identity"),
            ("Rc4CF", "RC4"),
            ("StdCF", "AES-128"),
        ])
    );
}

#[test]
fn builder_encrypted_output_reports_the_r6_handler() {
    let mut builder = Document::new();
    builder.add_page(
        Rect::new(0.0, 0.0, 200.0, 120.0),
        "BT /F1 12 Tf 20 60 Td (Secret) Tj ET",
    );
    builder.encrypt(b"user", b"owner", -3904);
    let bytes = builder.save().expect("encrypted save");
    let document = Document::open_with_password(&bytes[..], USER).expect("document opens");
    let info = document
        .encryption_info()
        .expect("info")
        .expect("encrypted");
    assert_eq!(info.version, 5);
    assert_eq!(info.revision, 6);
    assert_eq!(info.key_length, 256);
    assert!(info.encrypt_metadata);
    assert_eq!(info.string_cipher, "AES-256");
    assert_eq!(info.stream_cipher, "AES-256");
    assert_eq!(info.embedded_cipher, "AES-256");
    assert_eq!(info.crypt_filters, filters(&[("StdCF", "AES-256")]));
}
