//! Catalog document-level readers refuse or ignore direct arrays without
//! resolving their entries first.

use pdf2::{Document, Error};

fn pdf(objects: &[String]) -> Vec<u8> {
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n{body}\nendobj\n", index + 1).as_bytes());
    }
    let xref = out.len();
    out.extend_from_slice(format!("xref\n0 {}\n", objects.len() + 1).as_bytes());
    out.extend_from_slice(b"0000000000 65535 f \n");
    for offset in offsets {
        out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
            objects.len() + 1
        )
        .as_bytes(),
    );
    out
}

fn catalog(extra: &str) -> Document {
    Document::open(pdf(&[
        format!("<< /Type /Catalog /Pages 2 0 R {extra} >>"),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>".into(),
    ]))
    .expect("opens")
}

fn page(extra: &str) -> Document {
    Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] {extra} >>"),
    ]))
    .expect("opens")
}

fn malformed(error: Error, expected: &str) {
    assert!(
        matches!(error, Error::Malformed { what, .. } if what == expected),
        "{error:?}"
    );
}

#[test]
fn output_intents_nested_array_entry_is_refused_without_resolving_entries() {
    let error = catalog("/OutputIntents [[99 0 R]]")
        .output_intents()
        .expect_err("not a dictionary");
    malformed(error, "an /OutputIntents entry must be a dictionary");
}

#[test]
fn output_intent_subtype_direct_array_is_ignored_without_resolving_entries() {
    let intents = catalog("/OutputIntents [<< /S [99 0 R] >>]")
        .output_intents()
        .expect("intents");
    assert_eq!(intents.len(), 1);
    assert!(intents[0].subtype.is_empty());
}

#[test]
fn output_intent_text_direct_array_is_ignored_without_resolving_entries() {
    let intents =
        catalog("/OutputIntents [<< /S /GTS_PDFA1 /Info [99 0 R] /RegistryName [99 0 R] >>]")
            .output_intents()
            .expect("intents");
    assert_eq!(intents.len(), 1);
    assert!(intents[0].info.is_none());
    assert!(intents[0].registry_name.is_none());
}

#[test]
fn requirements_nested_array_entry_is_refused_without_resolving_entries() {
    let error = catalog("/Requirements [[99 0 R]]")
        .requirements()
        .expect_err("not a dictionary");
    malformed(error, "a /Requirements entry must be a dictionary");
}

#[test]
fn requirement_subtype_direct_array_is_refused_without_resolving_entries() {
    let error = catalog("/Requirements [<< /S [99 0 R] >>]")
        .requirements()
        .expect_err("missing /S");
    malformed(error, "a /Requirements entry needs /S");
}

#[test]
fn requirement_version_direct_array_is_ignored_without_resolving_entries() {
    let requirements = catalog("/Requirements [<< /S /PDFA /V [99 0 R] >>]")
        .requirements()
        .expect("requirements");
    assert_eq!(requirements.len(), 1);
    assert_eq!(requirements[0].subtype, "PDFA");
    assert!(requirements[0].version.is_none());
}

#[test]
fn piece_entry_direct_array_is_refused_without_resolving_entries() {
    let error = page("/PieceInfo << /App [99 0 R] >>")
        .page_piece_info(0)
        .expect_err("not a dictionary");
    malformed(error, "a /PieceInfo entry must be a dictionary");
}

#[test]
fn catalog_piece_entry_direct_array_is_refused_without_resolving_entries() {
    let error = catalog("/PieceInfo << /App [99 0 R] >>")
        .document_piece_info()
        .expect_err("not a dictionary");
    malformed(error, "a /PieceInfo entry must be a dictionary");
}

#[test]
fn piece_last_modified_direct_array_is_refused_without_resolving_entries() {
    let error = page("/PieceInfo << /App << /LastModified [99 0 R] >> >>")
        .page_piece_info(0)
        .expect_err("not a date string");
    malformed(error, "/LastModified must be a date string");
}

#[test]
fn piece_private_direct_array_is_classified_without_resolving_entries() {
    let pieces = page("/PieceInfo << /App << /Private [99 0 R] >> >>")
        .page_piece_info(0)
        .expect("pieces");
    assert_eq!(pieces.len(), 1);
    assert_eq!(pieces[0].private_type.as_deref(), Some("array"));
}

#[test]
fn has_metadata_direct_array_is_ignored_without_resolving_entries() {
    assert!(
        !catalog("/Metadata [99 0 R]")
            .has_metadata()
            .expect("not a stream")
    );
}
