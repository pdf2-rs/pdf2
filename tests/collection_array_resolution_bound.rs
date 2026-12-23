//! Portfolio collection readers reject direct arrays without resolving their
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

fn assert_malformed(result: pdf2::Result<Option<pdf2::Collection>>, what: &str) {
    let error = result.expect_err("shape check must refuse the array");
    assert!(
        matches!(error, Error::Malformed { what: actual, .. } if actual == what),
        "expected Malformed {what:?}, got {error:?}"
    );
}

#[test]
fn collection_direct_array_is_refused_without_resolving_entries() {
    let document = with_collection("[99 0 R]");
    assert_malformed(document.collection(), "/Collection must be a dictionary");
}

#[test]
fn collection_sort_and_schema_arrays_are_refused_without_resolving_entries() {
    assert_malformed(
        with_collection("<< /Sort [99 0 R] >>").collection(),
        "/Collection /Sort must be a dictionary",
    );
    assert_malformed(
        with_collection("<< /Schema [99 0 R] >>").collection(),
        "/Collection /Schema must be a dictionary",
    );
    assert_malformed(
        with_collection("<< /Schema << /Name [99 0 R] >> >>").collection(),
        "a collection field must be a dictionary",
    );
}

#[test]
fn collection_scalar_fields_reject_direct_arrays_without_resolving_entries() {
    assert_malformed(
        with_collection("<< /View [99 0 R] >>").collection(),
        "/Collection /View must be a name",
    );
    assert_malformed(
        with_collection("<< /Sort << /S [99 0 R] >> >>").collection(),
        "/Collection /Sort needs /S",
    );
    assert_malformed(
        with_collection("<< /Sort << /S /F /A [99 0 R] >> >>").collection(),
        "a collection flag must be boolean",
    );
    assert_malformed(
        with_collection("<< /Schema << /Field << /Subtype [99 0 R] >> >> >>").collection(),
        "a collection field /Subtype must be a name",
    );
    assert_malformed(
        with_collection("<< /Schema << /Field << /Order [99 0 R] >> >> >>").collection(),
        "a collection field /Order must be an integer",
    );
    assert_malformed(
        with_collection("<< /Schema << /Field << /ReadOnly [99 0 R] >> >> >>").collection(),
        "a collection flag must be boolean",
    );
}
