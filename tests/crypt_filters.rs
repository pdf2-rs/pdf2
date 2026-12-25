//! Per-stream `/Crypt` filters (§7.4.10).
//!
//! Fixtures are produced by `examples/make_crypt_filters_fixture.rs`:
//! `crypt-r6.pdf` (`/V 5 /R 6`, named AESV3 + `/None` + `/Identity`, plus
//! malformed-name streams) and `crypt-r4.pdf` (`/V 4 /R 4`, default AESV2 with
//! named RC4 `/V2` and `/None`). Every stream that carries an explicit
//! `/Crypt` filter is decoded through that named `/CF` entry; unknown names,
//! wrong ordering and bad `/Name` types are refused.

use pdf2::{Document, Error, MutableDocument, Object, ObjectId, Stream};

const R6: &[u8] = include_bytes!("fixtures/crypt-r6.pdf");
const R4: &[u8] = include_bytes!("fixtures/crypt-r4.pdf");
const USER_PASSWORD: &[u8] = b"user";
const CONTENT: &[u8] = b"BT /F1 24 Tf 72 700 Td (Crypt hello) Tj ET";
const ALT: &[u8] = b"BT /F1 12 Tf 72 680 Td (named None) Tj ET";
const XMP: &[u8] = b"<?xpacket begin=\"\" id=\"W5M0MpCehiHzreSzNTczkc9d\"?>\n<x:xmpmeta xmlns:x=\"adobe:ns:meta/\"><rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\"/></x:xmpmeta>\n<?xpacket end=\"w\"?>";

fn deflate(data: &[u8]) -> Vec<u8> {
    miniz_oxide::deflate::compress_to_vec_zlib(data, 6)
}

fn r6() -> Document {
    Document::open_with_password(R6, USER_PASSWORD).expect("crypt-r6 opens")
}

fn r4() -> Document {
    Document::open_with_password(R4, USER_PASSWORD).expect("crypt-r4 opens")
}

#[test]
fn r6_named_aesv3_crypt_filter_decrypts_then_flates() {
    let document = r6();
    assert_eq!(document.version(), "2.0");
    let page = document.page(0).expect("page");
    assert_eq!(document.page_content(&page).expect("content"), CONTENT);
    assert_eq!(
        document.stream_data(ObjectId::new(4, 0)).expect("stream 4"),
        CONTENT
    );
    assert_eq!(
        document.stream_data(ObjectId::new(13, 0)).expect("default"),
        CONTENT,
        "a stream without /Crypt still uses /StmF"
    );
    assert_eq!(
        document
            .catalog()
            .expect("catalog")
            .as_dict()
            .and_then(|dict| dict.get(b"Lang")),
        Some(&Object::string("en-US")),
        "strings still use /StrF"
    );
}

#[test]
fn mixed_string_and_stream_classes_use_their_own_handlers() {
    let document = r6();
    let mut dict = document
        .get_object(ObjectId::new(7, 0))
        .expect("encrypt dictionary")
        .as_dict()
        .expect("dictionary")
        .clone();
    dict.insert("StrF", Object::name("Identity"));
    let encryption = pdf2::Encryption::new(&dict, USER_PASSWORD).expect("mixed classes open");
    assert_eq!(
        encryption
            .decrypt_string(b"en-US")
            .expect("Identity string"),
        b"en-US"
    );
    let stream = document
        .stream(ObjectId::new(13, 0))
        .expect("default stream");
    let decrypted = encryption
        .decrypt_stream_at(&stream, Some(ObjectId::new(13, 0)))
        .expect("StdCF stream");
    assert_eq!(decrypted, deflate(CONTENT));
}

#[test]
fn r6_metadata_with_explicit_crypt_filter_is_decrypted() {
    let document = r6();
    assert_eq!(document.metadata().expect("metadata").expect("some"), XMP);
}

#[test]
fn named_none_crypt_filter_and_builtin_identity_pass_data_through() {
    let document = r6();
    assert_eq!(
        document
            .stream_data(ObjectId::new(8, 0))
            .expect("named None"),
        ALT
    );
    assert_eq!(
        document.stream_data(ObjectId::new(9, 0)).expect("Identity"),
        b"BT /F1 12 Tf (identity) Tj ET",
        "explicit /Crypt /Identity bypasses the default /StmF cipher"
    );
}

#[test]
fn unknown_wrong_order_and_bad_name_crypt_filters_are_refused() {
    let document = r6();
    let unknown = document
        .stream_data(ObjectId::new(10, 0))
        .expect_err("unknown name");
    assert!(
        matches!(unknown, Error::Malformed { .. })
            && unknown.to_string().contains("not declared in /CF"),
        "{unknown}"
    );
    let order = document
        .stream_data(ObjectId::new(11, 0))
        .expect_err("not first");
    assert!(
        order.to_string().contains("first filter"),
        "wrong order must be refused: {order}"
    );
    let name = document
        .stream_data(ObjectId::new(12, 0))
        .expect_err("bad /Name");
    assert!(
        name.to_string().contains("/Name"),
        "non-name /Name must be refused: {name}"
    );
}

#[test]
fn r4_named_rc4_aesv2_and_none_crypt_filters_decode_to_the_plain_twin() {
    let document = r4();
    assert_eq!(document.version(), "1.7");
    let page = document.page(0).expect("page");
    assert_eq!(document.page_content(&page).expect("content"), CONTENT);
    assert_eq!(
        document
            .catalog()
            .expect("catalog")
            .as_dict()
            .and_then(|dict| dict.get(b"Lang")),
        Some(&Object::string("en-US"))
    );
    assert_eq!(
        document.metadata().expect("metadata").expect("some"),
        XMP,
        "explicit /Crypt AESV2 metadata stream decrypts"
    );
    assert_eq!(
        document.stream_data(ObjectId::new(8, 0)).expect("NoneCF"),
        ALT
    );
    assert_eq!(
        document.stream_data(ObjectId::new(10, 0)).expect("default"),
        CONTENT,
        "a stream without /Crypt uses the default AESV2 handler"
    );
}

#[test]
fn edit_reencrypts_an_appended_crypt_stream_with_its_named_filter() {
    let base = r6();
    let old = base.stream(ObjectId::new(4, 0)).expect("stream 4");
    let mut replacement = Stream::new(old.dict().clone(), Vec::new());
    replacement.set_data(deflate(b"BT /F1 12 Tf (edited) Tj ET"));
    let mut edit = MutableDocument::new(base);
    edit.set_object(ObjectId::new(4, 0), Object::Stream(replacement));
    let saved = edit.save_incremental().expect("save");
    let reopened = Document::open_with_password(&saved[..], USER_PASSWORD).expect("reopened");
    let page = reopened.page(0).expect("page");
    assert_eq!(
        reopened.page_content(&page).expect("content"),
        b"BT /F1 12 Tf (edited) Tj ET"
    );
}

fn plain_pdf(entries: &str, data: &[u8]) -> Vec<u8> {
    let mut out = b"%PDF-2.0\n".to_vec();
    let objects: [Vec<u8>; 2] = [
        b"<< /Type /Catalog >>".to_vec(),
        format!("<< /Length {} {entries} >>\nstream\n", data.len())
            .into_bytes()
            .into_iter()
            .chain(data.iter().copied())
            .chain(b"\nendstream".iter().copied())
            .collect(),
    ];
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        let number = index + 1;
        offsets.push((number, out.len()));
        out.extend_from_slice(format!("{number} 0 obj\n").as_bytes());
        out.extend_from_slice(body);
        out.extend_from_slice(b"\nendobj\n");
    }
    let xref = out.len();
    out.extend_from_slice(b"xref\n");
    for (number, offset) in offsets {
        out.extend_from_slice(format!("{number} 1\n{offset:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(b"trailer\n<< /Size 3 /Root 1 0 R >>\nstartxref\n");
    out.extend_from_slice(format!("{xref}\n%%EOF\n").as_bytes());
    out
}

#[test]
fn self_referential_filter_reference_is_refused_not_stack_overflow() {
    // In a legacy-encrypted document a stream is decrypted eagerly, and the
    // eager path resolves its /Filter and /DecodeParms references before the
    // object is cached. A stream pointing one of those at itself must hit the
    // resolution depth limit rather than recursing until the stack overflows.
    let base = r4();
    let old = base.stream(ObjectId::new(4, 0)).expect("stream 4");
    let mut dict = old.dict().clone();
    dict.insert("Filter", Object::Reference(ObjectId::new(4, 0)));
    let mut edit = MutableDocument::new(base);
    edit.set_object(
        ObjectId::new(4, 0),
        Object::Stream(Stream::new(dict, old.data().to_vec())),
    );
    let saved = edit.save_incremental().expect("save");
    let reopened = Document::open_with_password(&saved[..], USER_PASSWORD).expect("reopened");
    let error = reopened
        .stream_data(ObjectId::new(4, 0))
        .expect_err("self-referential filter must be refused");
    assert!(
        matches!(error, Error::Malformed { .. }) && error.to_string().contains("nested too deeply"),
        "expected the resolution depth refusal, got {error:?}"
    );
}

#[test]
fn unencrypted_identity_crypt_filter_passes_through_but_named_cipher_is_refused() {
    let identity = plain_pdf(
        "/Filter /Crypt /DecodeParms << /Name /Identity >>",
        b"clear",
    );
    let document = Document::open(identity).expect("plain document opens");
    assert_eq!(
        document.stream_data(ObjectId::new(2, 0)).expect("identity"),
        b"clear"
    );
    let named = plain_pdf(
        "/Filter /Crypt /DecodeParms << /Name /StdCF >>",
        b"cannot decrypt",
    );
    let document = Document::open(named).expect("plain document opens");
    let error = document
        .stream_data(ObjectId::new(2, 0))
        .expect_err("no encryption handler");
    assert!(error.to_string().contains("encrypted document"), "{error}");
}
