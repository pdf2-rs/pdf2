//! Document::has_links early-exit link presence checks.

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

fn one_page(annots: Option<&str>) -> Vec<u8> {
    let page = match annots {
        Some(annots) => {
            format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Annots {annots} >>")
        }
        None => "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>".to_owned(),
    };
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        page,
    ])
}

fn one_annotation(annotation: &str) -> Vec<u8> {
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Annots [4 0 R] >>".into(),
        annotation.into(),
    ])
}

#[test]
fn empty_document_has_no_links() {
    for bytes in [one_page(None), one_page(Some("[ ]"))] {
        let document = Document::open(bytes).expect("opens");
        assert!(!document.has_links().expect("reads"));
        assert!(document.links().expect("reads").is_empty());
    }
}

#[test]
fn link_annotation_is_found_and_short_circuits() {
    let document = Document::open(one_annotation(
        "<< /Type /Annot /Subtype /Link /Rect [0 0 10 10] /A << /S /URI /URI (https://example.test/) >> >>",
    ))
    .expect("opens");
    assert!(document.has_links().expect("reads"));
    assert_eq!(document.links().expect("reads").len(), 1);
}

#[test]
fn non_link_annotations_are_ignored() {
    let document = Document::open(one_annotation(
        "<< /Type /Annot /Subtype /Text /Rect [0 0 10 10] >>",
    ))
    .expect("opens");
    assert!(!document.has_links().expect("reads"));
    assert!(document.links().expect("reads").is_empty());
}

#[test]
fn link_without_rect_matches_links_absence() {
    let document =
        Document::open(one_annotation("<< /Type /Annot /Subtype /Link >>")).expect("opens");
    assert!(!document.has_links().expect("reads"));
    assert!(document.links().expect("reads").is_empty());
}

#[test]
fn malformed_annotations_error_like_links() {
    let malformed_annots = Document::open(one_page(Some("<< >>"))).expect("opens");
    let links_error = malformed_annots.links().expect_err("malformed /Annots");
    let has_error = malformed_annots.has_links().expect_err("malformed /Annots");
    assert!(matches!(links_error, Error::Malformed { .. }));
    assert!(matches!(has_error, Error::Malformed { .. }));

    let malformed_rect = Document::open(one_annotation(
        "<< /Type /Annot /Subtype /Link /Rect (bad) >>",
    ))
    .expect("opens");
    let links_error = malformed_rect.links().expect_err("malformed /Rect");
    let has_error = malformed_rect.has_links().expect_err("malformed /Rect");
    assert!(matches!(links_error, Error::Malformed { .. }));
    assert!(matches!(has_error, Error::Malformed { .. }));

    let entries = "4 0 R ".repeat(4097);
    let oversized = Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Annots [{entries}] >>"),
        "<< /Type /Annot /Subtype /Text /Rect [0 0 10 10] >>".into(),
    ]))
    .expect("opens");
    let links_error = oversized.links().expect_err("oversized /Annots");
    let has_error = oversized.has_links().expect_err("oversized /Annots");
    assert!(matches!(links_error, Error::TooMany { limit: 4096, .. }));
    assert!(matches!(has_error, Error::TooMany { limit: 4096, .. }));
}
