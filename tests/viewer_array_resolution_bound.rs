//! Viewer and catalog scalar readers refuse direct arrays without resolving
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

fn malformed(error: Error, expected: &str) {
    assert!(
        matches!(error, Error::Malformed { what, .. } if what == expected),
        "{error:?}"
    );
}

#[test]
fn catalog_language_direct_array_is_refused_without_resolving_entries() {
    let error = catalog("/Lang [99 0 R]")
        .document_language()
        .expect_err("not a string");
    malformed(error, "catalog entry must be a string");
}

#[test]
fn catalog_page_mode_direct_array_is_refused_without_resolving_entries() {
    let error = catalog("/PageMode [99 0 R]")
        .document_page_mode()
        .expect_err("not a name");
    malformed(error, "catalog entry must be a name");
}

#[test]
fn catalog_page_layout_direct_array_is_refused_without_resolving_entries() {
    let error = catalog("/PageLayout [99 0 R]")
        .document_page_layout()
        .expect_err("not a name");
    malformed(error, "catalog entry must be a name");
}

#[test]
fn catalog_version_direct_array_is_refused_without_resolving_entries() {
    let error = catalog("/Version [99 0 R]")
        .document_catalog_version()
        .expect_err("not a name");
    malformed(error, "catalog entry must be a name");
}

#[test]
fn viewer_boundary_direct_array_is_refused_without_resolving_entries() {
    let error = catalog("/ViewerPreferences [99 0 R]")
        .viewer_boundary_preferences()
        .expect_err("not a dictionary");
    malformed(error, "/ViewerPreferences must be a dictionary");
}

#[test]
fn viewer_boundary_name_direct_array_is_refused_without_resolving_entries() {
    let error = catalog("/ViewerPreferences << /ViewArea [99 0 R] >>")
        .viewer_boundary_preferences()
        .expect_err("not a name");
    malformed(error, "a viewer page-boundary preference must be a name");
}
