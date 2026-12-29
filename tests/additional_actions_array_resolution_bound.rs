//! Additional-actions readers refuse direct arrays without resolving entries.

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

fn with_catalog_actions(aa: &str) -> Document {
    Document::open(pdf(&[
        format!("<< /Type /Catalog /Pages 2 0 R /AA {aa} >>"),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>".into(),
    ]))
    .expect("opens")
}

fn with_page_actions(aa: &str) -> Document {
    Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /AA {aa} >>"),
    ]))
    .expect("opens")
}

fn refusal(error: Error, expected: &str) {
    assert!(
        matches!(
            error,
            Error::Malformed { what, .. } if what == expected
        ),
        "{error:?}"
    );
}

#[test]
fn catalog_actions_direct_array_is_refused_without_resolving_entries() {
    let document = with_catalog_actions("[99 0 R]");
    refusal(
        document
            .catalog_additional_actions()
            .expect_err("must refuse"),
        "/AA must be a dictionary",
    );
}

#[test]
fn catalog_action_trigger_direct_array_is_refused_without_resolving_entries() {
    let document = with_catalog_actions("<< /WC [99 0 R] >>");
    refusal(
        document
            .catalog_additional_actions()
            .expect_err("must refuse"),
        "an /AA entry must be an action dictionary",
    );
}

#[test]
fn page_actions_direct_array_is_refused_without_resolving_entries() {
    let document = with_page_actions("[99 0 R]");
    refusal(
        document
            .page_additional_actions(0)
            .expect_err("must refuse"),
        "/AA must be a dictionary",
    );
}

#[test]
fn page_action_trigger_direct_array_is_refused_without_resolving_entries() {
    let document = with_page_actions("<< /O [99 0 R] >>");
    refusal(
        document
            .page_additional_actions(0)
            .expect_err("must refuse"),
        "an /AA entry must be an action dictionary",
    );
}

fn with_annotation_actions(aa: &str) -> Document {
    Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Annots [4 0 R] >>".into(),
        format!("<< /Type /Annot /Subtype /Widget /Rect [0 0 5 5] /AA {aa} >>"),
    ]))
    .expect("opens")
}

#[test]
fn annotation_actions_direct_array_is_refused_without_resolving_entries() {
    let document = with_annotation_actions("[99 0 R]");
    refusal(
        document
            .page_annotation_additional_actions(0)
            .expect_err("must refuse"),
        "/AA must be a dictionary",
    );
}

#[test]
fn annotation_action_trigger_direct_array_is_refused_without_resolving_entries() {
    let document = with_annotation_actions("<< /E [99 0 R] >>");
    refusal(
        document
            .page_annotation_additional_actions(0)
            .expect_err("must refuse"),
        "an /AA entry must be an action dictionary",
    );
}

#[test]
fn annotation_action_uri_over_cap_is_refused() {
    let uri = "x".repeat(4097);
    let document = with_annotation_actions(&format!("<< /E << /S /URI /URI ({uri}) >> >>"));
    assert!(document.page_annotation_additional_actions(0).is_err());
}

#[test]
fn annotation_action_dictionary_entry_cap_is_refused() {
    let mut aa = String::from("<<");
    for index in 0..4097 {
        aa.push_str(&format!(" /K{index} 1"));
    }
    aa.push_str(" >>");
    let document = with_annotation_actions(&aa);
    assert!(document.page_annotation_additional_actions(0).is_err());
}
