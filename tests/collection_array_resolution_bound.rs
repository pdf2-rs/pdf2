//! Portfolio collection readers refuse direct arrays without resolving their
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

fn with_collection(collection: &str) -> Document {
    Document::open(pdf(&[
        format!("<< /Type /Catalog /Pages 2 0 R /Collection {collection} >>"),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>".into(),
    ]))
    .expect("opens")
}

fn refusal(document: &Document, expected: &str) {
    let error = document.collection().expect_err("must refuse");
    assert!(
        matches!(
            error,
            Error::Malformed { what, .. } if what == expected
        ),
        "{error:?}"
    );
}

#[test]
fn collection_direct_array_is_refused_without_resolving_entries() {
    let document = with_collection("[99 0 R]");
    refusal(&document, "/Collection must be a dictionary");
}

#[test]
fn collection_view_direct_array_is_refused_without_resolving_entries() {
    let document = with_collection("<< /View [99 0 R] >>");
    refusal(&document, "/Collection /View must be a name");
}

#[test]
fn collection_sort_key_direct_array_is_refused_without_resolving_entries() {
    let document = with_collection("<< /Sort << /S [99 0 R] >> >>");
    refusal(&document, "/Collection /Sort needs /S");
}

#[test]
fn collection_flag_direct_array_is_refused_without_resolving_entries() {
    let document = with_collection("<< /Sort << /S /S /A [99 0 R] >> >>");
    refusal(&document, "a collection flag must be boolean");
}

#[test]
fn collection_schema_field_direct_array_is_refused_without_resolving_entries() {
    let document = with_collection("<< /Schema << /F [99 0 R] >> >>");
    refusal(&document, "a collection field must be a dictionary");
}

#[test]
fn collection_schema_order_direct_array_is_refused_without_resolving_entries() {
    let document = with_collection("<< /Schema << /F << /Order [99 0 R] >> >> >>");
    refusal(&document, "a collection field /Order must be an integer");
}
