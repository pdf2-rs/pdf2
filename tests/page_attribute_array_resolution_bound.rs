//! Page attribute readers refuse or ignore direct arrays without resolving
//! their entries first.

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
fn page_group_direct_array_is_refused_without_resolving_entries() {
    let error = page("/Group [99 0 R]")
        .page_group(0)
        .expect_err("not a dictionary");
    malformed(error, "/Group must be a dictionary");
}

#[test]
fn page_group_subtype_direct_array_is_refused_without_resolving_entries() {
    let error = page("/Group << /S [99 0 R] >>")
        .page_group(0)
        .expect_err("not /Transparency");
    malformed(error, "page /Group /S must be /Transparency");
}

#[test]
fn page_group_color_space_direct_array_is_refused_without_resolving_entries() {
    let error = page("/Group << /S /Transparency /CS [99 0 R] >>")
        .page_group(0)
        .expect_err("not a name");
    malformed(error, "page group /CS must be a name");
}

#[test]
fn page_group_flag_direct_array_is_refused_without_resolving_entries() {
    let error = page("/Group << /S /Transparency /I [99 0 R] >>")
        .page_group(0)
        .expect_err("not a boolean");
    malformed(error, "page group flags must be boolean");
}

#[test]
fn page_metadata_direct_array_is_refused_without_resolving_entries() {
    let error = page("/Metadata [99 0 R]")
        .page_metadata(0)
        .expect_err("not a stream");
    malformed(error, "page /Metadata must be a stream");
}

#[test]
fn page_last_modified_direct_array_is_refused_without_resolving_entries() {
    let error = page("/LastModified [99 0 R]")
        .page_last_modified(0)
        .expect_err("not a date string");
    malformed(error, "page /LastModified must be a date string");
}

#[test]
fn catalog_metadata_direct_array_is_refused_without_resolving_entries() {
    let document = catalog("/Metadata [99 0 R]");
    malformed(
        document.metadata().expect_err("not a stream"),
        "/Metadata must be a stream",
    );
    malformed(
        document.metadata_fields().expect_err("not a stream"),
        "/Metadata must be a stream",
    );
}

#[test]
fn page_tree_root_count_direct_array_is_refused_without_resolving_entries() {
    let document = Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count [99 0 R] >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>".into(),
    ]))
    .expect("opens");
    malformed(
        document.declared_page_count().expect_err("not an integer"),
        "the page tree root has no /Count integer",
    );
}

#[test]
fn page_user_unit_direct_array_defaults_without_resolving_entries() {
    let document = page("/UserUnit [99 0 R]");
    let page = document.page(0).expect("page");
    assert_eq!(document.page_user_unit(&page).expect("user unit"), 1.0);
}
