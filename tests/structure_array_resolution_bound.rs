//! Structure tree readers reject direct arrays without resolving their entries.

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

fn tagged(catalog_extra: &str, root_extra: &str) -> Document {
    Document::open(pdf(&[
        format!("<< /Type /Catalog /Pages 2 0 R /StructTreeRoot 3 0 R {catalog_extra} >>"),
        "<< /Type /Pages /Kids [4 0 R] /Count 1 >>".into(),
        format!("<< /Type /StructTreeRoot /K [5 0 R] {root_extra} >>"),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>".into(),
        "<< /S /P /K [0] >>".into(),
    ]))
    .expect("opens")
}

fn assert_malformed(result: pdf2::Result<Option<pdf2::StructNode>>, what: &str) {
    let error = result.expect_err("shape check must refuse the array");
    assert!(
        matches!(error, Error::Malformed { what: actual, .. } if actual == what),
        "expected Malformed {what:?}, got {error:?}"
    );
}

#[test]
fn struct_tree_root_scalar_arrays_are_refused_without_resolving_entries() {
    let document = tagged("", "");
    let root = document.structure_tree().expect("tree").expect("root");
    assert!(root.kind.is_none());

    let document = tagged("", "/S [99 0 R]");
    let root = document.structure_tree().expect("tree").expect("root");
    assert!(root.kind.is_none(), "an array /S is not a name");

    let document = tagged("", "/Alt [99 0 R]");
    assert_malformed(document.structure_tree(), "a structure string property");
}

#[test]
fn struct_element_string_arrays_are_refused_without_resolving_entries() {
    let document = tagged("", "/K [ << /S /P /Alt [99 0 R] >> ]");
    assert_malformed(document.structure_tree(), "a structure string property");

    let document = tagged("", "/K [ << /S /P /ActualText [99 0 R] >> ]");
    assert_malformed(document.structure_tree(), "a structure string property");

    let document = tagged("", "/K [ << /S /P /Lang [99 0 R] >> ]");
    assert_malformed(document.structure_tree(), "a structure string property");
}

#[test]
fn mark_info_marked_array_is_refused_without_resolving_entries() {
    let document = tagged("/MarkInfo << /Marked [99 0 R] >>", "");
    let error = document.is_tagged().expect_err("not a boolean");
    assert!(
        matches!(
            error,
            Error::Malformed { what, .. } if what == "MarkInfo /Marked not boolean"
        ),
        "{error:?}"
    );
}
