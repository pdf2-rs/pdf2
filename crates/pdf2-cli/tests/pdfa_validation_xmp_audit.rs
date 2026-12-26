//! Focused CLI regressions for the post-merge XMP validation audit.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/xmp-audit")
        .join(name)
}

fn check(name: &str, profile: &str) -> Output {
    Command::new(env!("CARGO_BIN_EXE_pdf2"))
        .args([
            "check",
            fixture(name).to_str().expect("utf-8 path"),
            "--profile",
            profile,
        ])
        .output()
        .expect("spawn pdf2")
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn findings(name: &str, profile: &str) -> String {
    let output = check(name, profile);
    let text = stdout(&output);
    assert_eq!(output.status.code(), Some(1), "{text}");
    text
}

fn absent(name: &str, profile: &str, needle: &str) {
    let text = stdout(&check(name, profile));
    assert!(!text.contains(needle), "unexpected {needle:?} in: {text}");
}

#[test]
fn arbitrary_xml_is_not_an_xmp_rdf_package() {
    let text = findings("pdfa2b-audit-arbitrary-root.pdf", "pdfa-2b");
    assert!(text.contains("pdfa-xmp-syntax"), "{text}");
    assert!(text.contains("x:xmpmeta"), "{text}");
}

#[test]
fn identification_decodes_entities_and_legal_attribute_whitespace() {
    for needle in [
        "pdfa-metadata (",
        "pdfa-identification-schema",
        "pdfa-xmp-syntax",
    ] {
        absent("pdfa2b-audit-entity-identification.pdf", "pdfa-2b", needle);
    }
}

#[test]
fn comments_cdata_and_text_cannot_spoof_identification() {
    let text = findings("pdfa2b-audit-spoofed-identification.pdf", "pdfa-2b");
    assert!(text.contains("`pdfaid:part` 2"), "{text}");
    assert!(text.contains("`pdfaid:conformance` b"), "{text}");
    absent(
        "pdfa4-audit-comment-conformance.pdf",
        "pdfa-4",
        "must not declare `pdfaid:conformance`",
    );
    absent(
        "pdfa4-audit-comment-conformance.pdf",
        "pdfa-4",
        "does not declare `pdfaid:rev`",
    );
}

#[test]
fn nested_struct_fields_cannot_spoof_identification() {
    let text = findings("pdfa2b-audit-nested-wrapper.pdf", "pdfa-2b");
    assert!(text.contains("`pdfaid:part` 2"), "{text}");
    assert!(text.contains("`pdfaid:conformance` b"), "{text}");
    assert!(!text.contains("pdfa-identification-schema"), "{text}");
    assert!(!text.contains("pdfa-xmp-syntax"), "{text}");

    let text = findings("pdfa4-audit-nested-identification.pdf", "pdfa-4");
    assert!(
        text.contains("does not declare `pdfaid:rev` 2020"),
        "{text}"
    );
    assert!(
        !text.contains("must not declare `pdfaid:conformance`"),
        "{text}"
    );
    assert!(!text.contains("pdfa-xmp-syntax"), "{text}");
}

#[test]
fn identification_prefix_uses_actual_properties_not_unused_declarations() {
    let text = findings("pdfa2b-audit-unused-pdfaid.pdf", "pdfa-2b");
    assert!(
        text.contains(
            "binds the PDF/A Identification namespace to prefix `pdfa` rather than `pdfaid`"
        ),
        "{text}"
    );
    assert!(!text.contains("pdfa-metadata ("), "{text}");
    for needle in ["pdfa-identification-schema", "pdfa-metadata ("] {
        absent("pdfa2b-audit-bound-pdfaid.pdf", "pdfa-2b", needle);
    }
}

#[test]
fn namespace_declarations_and_substrings_are_not_extension_candidates() {
    for name in [
        "pdfa2b-audit-xmlns-name.pdf",
        "pdfa2b-audit-namespace-substring.pdf",
        "pdfa2b-audit-colorant.pdf",
    ] {
        absent(name, "pdfa-2b", "pdfa-xmp-extension");
    }
    let text = findings("pdfa2b-audit-damaged-container-context.pdf", "pdfa-2b");
    assert!(text.contains("pdfa-xmp-extension"), "{text}");
    assert!(text.contains("urn:wrong"), "{text}");
}

#[test]
fn standardized_and_custom_types_use_profile_and_container_context() {
    let text = findings("pdfa1b-audit-colorant.pdf", "pdfa-1b");
    assert!(text.contains("undefined property valueType"), "{text}");
    assert!(text.contains("Colorant"), "{text}");
    let text = findings("pdfa2b-audit-stray-custom-type.pdf", "pdfa-2b");
    assert!(text.contains("undefined property valueType"), "{text}");
    assert!(text.contains("Seq Review"), "{text}");
}

#[test]
fn damaged_rdf_shorthand_and_reserved_attributes_are_findings() {
    let text = findings("pdfa2b-audit-nonempty-resource.pdf", "pdfa-2b");
    assert!(text.contains("non-literal namespaceURI"), "{text}");
    let text = findings("pdfa2b-audit-unknown-parse-type.pdf", "pdfa-2b");
    assert!(text.contains("property that is not one rdf:Seq"), "{text}");
    let text = findings("pdfa2b-audit-reserved-attributes.pdf", "pdfa-2b");
    for name in ["rdf:bogus", "xml:bogus", "\"bogus\""] {
        assert!(text.contains(name), "missing {name} in: {text}");
    }
    let text = findings("pdfa2b-audit-container-attribute.pdf", "pdfa-2b");
    assert!(text.contains("pdfa-xmp-extension"), "{text}");
    assert!(text.contains("rdf:Bag"), "{text}");
}

#[test]
fn required_uris_validate_percent_encoding_and_ip_literals() {
    let text = findings("pdfa2b-audit-invalid-uris.pdf", "pdfa-2b");
    assert!(text.contains("invalid namespaceURI"), "{text}");
    assert!(text.contains("%zz"), "{text}");
    assert!(text.contains("http://[::1"), "{text}");
}

#[test]
fn compressed_oversized_xmp_stops_at_the_decode_bound() {
    use pdf2::{Document, Error, Object};

    let document = Document::open(
        std::fs::read(fixture("pdfa2b-audit-oversized-xmp.pdf")).expect("read fixture"),
    )
    .expect("open fixture");
    let Object::Stream(stream) = document.get_object_by_number(7).expect("metadata object") else {
        panic!("metadata is not a stream")
    };
    let bounded = document
        .decode_stream_with_limit(&stream, pdf2::metadata::MAX_XMP_BYTES)
        .expect_err("bounded decode must fail");
    assert!(matches!(
        bounded,
        Error::Limit {
            limit: pdf2::metadata::MAX_XMP_BYTES,
            ..
        }
    ));
    // The missing trailer is discovered only by a full decode. Getting Limit
    // from the bounded read therefore proves exhaustion precedes completion.
    assert!(matches!(
        document.decode_stream(&stream),
        Err(Error::Malformed { .. })
    ));
    let text = findings("pdfa2b-audit-oversized-xmp.pdf", "pdfa-2b");
    assert!(text.contains("pdfa-xmp-syntax"), "{text}");
    assert!(text.contains("1048576"), "{text}");
}

#[test]
fn metadata_walk_limit_is_visible_to_every_applicable_rule() {
    let text = findings("pdfa2b-audit-xmp-walk-limit.pdf", "pdfa-2b");
    for check in ["pdfa-xmp-syntax", "pdfa-xmp-extension", "pdfa-xmp-encoding"] {
        assert!(text.contains(check), "missing {check} in: {text}");
    }
    assert!(text.contains("256 metadata-stream limit"), "{text}");
    assert!(text.contains("metadata stream object 7"), "{text}");

    let text = findings("pdfa1b-audit-xmp-walk-limit.pdf", "pdfa-1b");
    assert!(text.contains("pdfa-metadata-stream (6.7.2-2)"), "{text}");
    assert!(text.contains("256 metadata-stream limit"), "{text}");
}
