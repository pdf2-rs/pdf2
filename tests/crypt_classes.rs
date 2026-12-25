//! Independent `/StrF`, `/StmF` and `/EFF` classes and incremental writes.
//!
//! Both fixtures are generated independently by
//! `examples/make_crypt_filters_fixture.rs`. Strings are plaintext, ordinary
//! streams use `/StdCF`, and embedded files use `/EFF`: RC4 in revision 4 and
//! named `/None` in revision 6.

use pdf2::{Document, MutableDocument, Object, ObjectId, Stream};

const R6: &[u8] = include_bytes!("fixtures/crypt-classes-r6.pdf");
const R4: &[u8] = include_bytes!("fixtures/crypt-classes-r4.pdf");
const PASSWORD: &[u8] = b"user";
const CONTENT: &[u8] = b"BT /F1 24 Tf 72 700 Td (Crypt hello) Tj ET";
const EMBEDDED: &[u8] = b"embedded\x00payload";
const XMP: &[u8] = b"<?xpacket begin=\"\" id=\"W5M0MpCehiHzreSzNTczkc9d\"?>\n<x:xmpmeta xmlns:x=\"adobe:ns:meta/\"><rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\"/></x:xmpmeta>\n<?xpacket end=\"w\"?>";

fn open(bytes: &[u8]) -> Document {
    Document::open_with_password(bytes, PASSWORD).expect("mixed-class document opens")
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack
        .windows(needle.len())
        .any(|window| window == needle)
}

fn deflate(data: &[u8]) -> Vec<u8> {
    miniz_oxide::deflate::compress_to_vec_zlib(data, 6)
}

fn assert_round_trip(bytes: &[u8], version: &str) {
    let document = open(bytes);
    assert_eq!(document.version(), version);
    assert_eq!(
        document
            .catalog()
            .expect("catalog")
            .as_dict()
            .and_then(|dict| dict.get(b"Lang")),
        Some(&Object::string("en-US")),
        "StrF Identity leaves the on-disk string plaintext"
    );
    let page = document.page(0).expect("page");
    assert_eq!(document.page_content(&page).expect("content"), CONTENT);
    assert_eq!(document.extract_text(&page).expect("text"), "Crypt hello");
    assert_eq!(document.metadata().expect("metadata").expect("XMP"), XMP);
    let files = document.embedded_files().expect("embedded files");
    assert_eq!(files.len(), 1);
    assert_eq!(
        document
            .embedded_file_data(&files[0])
            .expect("embedded data"),
        EMBEDDED,
        "EFF selects a different handler from StmF"
    );

    assert!(contains(bytes, b"/Lang (en-US)"));
    assert!(!contains(bytes, &deflate(CONTENT)), "StmF ciphertext");
}

#[test]
fn revision_6_mixed_classes_decrypt_strings_streams_and_eff() {
    assert!(contains(R6, b"/StmF /StdCF /StrF /Identity /EFF /AltCF"));
    assert_round_trip(R6, "2.0");
    assert!(
        contains(R6, EMBEDDED),
        "named /None EFF leaves the embedded file plaintext"
    );
}

#[test]
fn revision_4_mixed_classes_decrypt_strings_streams_and_eff() {
    assert!(contains(R4, b"/StmF /StdCF /StrF /Identity /EFF /Rc4CF"));
    assert_round_trip(R4, "1.7");
    assert!(!contains(R4, EMBEDDED), "RC4 EFF ciphertext");
}

fn replace_same_length(bytes: &[u8], from: &[u8], to: &[u8]) -> Vec<u8> {
    assert_eq!(from.len(), to.len());
    let mut changed = bytes.to_vec();
    let at = changed
        .windows(from.len())
        .position(|window| window == from)
        .expect("fixture entry");
    changed[at..at + from.len()].copy_from_slice(to);
    changed
}

#[test]
fn unknown_and_malformed_class_filters_are_still_refused() {
    for (from, to, expected) in [
        (
            &b"/StrF /Identity"[..],
            &b"/StrF /IdentitX"[..],
            "not declared in /CF",
        ),
        (
            &b"/EFF /Rc4CF"[..],
            &b"/EFF /XXXXX"[..],
            "not declared in /CF",
        ),
        (&b"/StmF /StdCF"[..], &b"/StmF 42    "[..], "must be names"),
    ] {
        let changed = replace_same_length(R4, from, to);
        let error = Document::open_with_password(changed, PASSWORD)
            .expect_err("invalid class filter must fail while opening");
        assert!(error.to_string().contains(expected), "{error}");
    }
}

#[test]
fn incremental_save_uses_each_appended_objects_own_class() {
    const NEW_CONTENT: &[u8] = b"BT /F1 12 Tf 72 700 Td (Class edit) Tj ET";
    const NEW_EMBEDDED: &[u8] = b"new-embedded\x00payload";

    for (bytes, encrypt_embedded) in [(R4, true), (R6, false)] {
        let base = open(bytes);
        let mut catalog = base
            .get_object(ObjectId::new(1, 0))
            .expect("catalog")
            .as_dict()
            .expect("dictionary")
            .clone();
        catalog.insert("ClassNote", Object::string("plain-string"));
        let content_dict = base
            .stream(ObjectId::new(4, 0))
            .expect("content")
            .dict()
            .clone();
        let embedded_dict = base
            .stream(ObjectId::new(8, 0))
            .expect("embedded")
            .dict()
            .clone();
        let mut edit = MutableDocument::new(base);
        edit.set_object(ObjectId::new(1, 0), Object::Dictionary(catalog));
        edit.set_object(
            ObjectId::new(4, 0),
            Object::Stream(Stream::new(content_dict, deflate(NEW_CONTENT))),
        );
        edit.set_object(
            ObjectId::new(8, 0),
            Object::Stream(Stream::new(embedded_dict, NEW_EMBEDDED.to_vec())),
        );
        let saved = edit.save_incremental().expect("incremental save");

        assert!(contains(&saved, b"(plain-string)"), "StrF Identity");
        assert!(!contains(&saved, &deflate(NEW_CONTENT)), "StmF cipher");
        assert_eq!(
            contains(&saved, NEW_EMBEDDED),
            !encrypt_embedded,
            "EFF must independently select RC4 or named None"
        );

        let reopened = open(&saved);
        assert_eq!(
            reopened
                .catalog()
                .expect("catalog")
                .as_dict()
                .and_then(|dict| dict.get(b"ClassNote")),
            Some(&Object::string("plain-string"))
        );
        let page = reopened.page(0).expect("page");
        assert_eq!(
            reopened.page_content(&page).expect("updated content"),
            NEW_CONTENT
        );
        let files = reopened.embedded_files().expect("embedded files");
        assert_eq!(
            reopened
                .embedded_file_data(&files[0])
                .expect("updated embedded data"),
            NEW_EMBEDDED
        );
    }
}
