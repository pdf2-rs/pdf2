//! Page label number-tree readers refuse direct arrays without resolving their
//! entries.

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

fn with_labels(labels: &str) -> Document {
    Document::open(pdf(&[
        format!("<< /Type /Catalog /Pages 2 0 R /PageLabels {labels} >>"),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>".into(),
    ]))
    .expect("opens")
}

fn refusal(document: &Document, expected: &str) {
    let error = document.page_labels().expect_err("must refuse");
    assert!(
        matches!(
            error,
            Error::Malformed { what, .. } if what == expected
        ),
        "{error:?}"
    );
}

#[test]
fn page_labels_direct_array_is_refused_without_resolving_entries() {
    let document = with_labels("[99 0 R]");
    refusal(&document, "/PageLabels is not a dictionary");
    let error = document
        .page_label_ranges()
        .expect_err("must refuse ranges");
    assert!(
        matches!(
            error,
            Error::Malformed { what, .. } if what == "/PageLabels is not a dictionary"
        ),
        "{error:?}"
    );
}

#[test]
fn page_label_nums_direct_array_is_refused_without_resolving_entries() {
    let document = with_labels("<< /Nums [0 [99 0 R]] >>");
    refusal(
        &document,
        "a page label number tree value is not a dictionary",
    );
}

#[test]
fn page_label_key_direct_array_is_refused_without_resolving_entries() {
    let document = with_labels("<< /Nums [[99 0 R] <<>>] >>");
    refusal(&document, "a page label number tree key is not an integer");
}

#[test]
fn page_label_prefix_direct_array_is_refused_without_resolving_entries() {
    let document = with_labels("<< /Nums [0 << /P [99 0 R] >>] >>");
    refusal(&document, "/PageLabels /P must be a string");
}

#[test]
fn page_label_style_direct_array_is_refused_without_resolving_entries() {
    let document = with_labels("<< /Nums [0 << /S [99 0 R] >>] >>");
    refusal(&document, "/PageLabels /S must be a name");
}

#[test]
fn page_label_start_direct_array_is_refused_without_resolving_entries() {
    let document = with_labels("<< /Nums [0 << /St [99 0 R] >>] >>");
    refusal(&document, "/PageLabels /St must be a positive integer");
}

#[test]
fn page_label_nested_kid_direct_array_is_not_resolved() {
    let document = with_labels("<< /Kids [[99 0 R]] >>");
    assert_eq!(document.page_labels().expect("reads"), vec![String::new()]);
}
