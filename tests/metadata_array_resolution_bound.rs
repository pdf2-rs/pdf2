//! Info, MarkInfo and Extensions readers refuse direct arrays without
//! resolving their entries first.

use pdf2::{Document, Error};

fn pdf(objects: &[String], trailer_extra: &str) -> Vec<u8> {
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
            "trailer\n<< /Size {} /Root 1 0 R {trailer_extra} >>\nstartxref\n{xref}\n%%EOF\n",
            objects.len() + 1
        )
        .as_bytes(),
    );
    out
}

fn catalog(extra: &str) -> Document {
    Document::open(pdf(
        &[
            format!("<< /Type /Catalog /Pages 2 0 R {extra} >>"),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>".into(),
        ],
        "",
    ))
    .expect("opens")
}

#[test]
fn info_direct_array_is_refused_without_resolving_entries() {
    let document = Document::open(pdf(
        &[
            "<< /Type /Catalog /Pages 2 0 R >>".into(),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>".into(),
        ],
        "/Info [99 0 R]",
    ))
    .expect("opens");
    let error = document.info_fields().expect_err("not a dictionary");
    assert!(
        matches!(
            error,
            Error::Malformed { what, .. } if what == "/Info must be a dictionary"
        ),
        "{error:?}"
    );
}

#[test]
fn info_field_direct_array_is_skipped_without_resolving_entries() {
    let document = Document::open(pdf(
        &[
            "<< /Type /Catalog /Pages 2 0 R >>".into(),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>".into(),
        ],
        "/Info << /Title [99 0 R] >>",
    ))
    .expect("opens");
    let info = document
        .info_fields()
        .expect("non-string entries are skipped")
        .expect("info dictionary");
    assert!(info.title.is_none());
}

#[test]
fn mark_info_direct_array_is_refused_without_resolving_entries() {
    let document = catalog("/MarkInfo [99 0 R]");
    let error = document.mark_info().expect_err("not a dictionary");
    assert!(
        matches!(
            error,
            Error::Malformed { what, .. } if what == "/MarkInfo must be a dictionary"
        ),
        "{error:?}"
    );
}

#[test]
fn mark_info_flag_direct_array_is_refused_without_resolving_entries() {
    let document = catalog("/MarkInfo << /Marked [99 0 R] >>");
    let error = document.mark_info().expect_err("not a boolean");
    assert!(
        matches!(
            error,
            Error::Malformed { what, .. } if what == "MarkInfo flags must be boolean"
        ),
        "{error:?}"
    );
}

#[test]
fn extensions_direct_array_is_refused_without_resolving_entries() {
    let document = catalog("/Extensions [99 0 R]");
    let error = document.extensions().expect_err("not a dictionary");
    assert!(
        matches!(
            error,
            Error::Malformed { what, .. } if what == "/Extensions must be a dictionary"
        ),
        "{error:?}"
    );
}

#[test]
fn extension_entry_direct_array_is_refused_without_resolving_entries() {
    let document = catalog("/Extensions << /D [[99 0 R]] >>");
    let error = document.extensions().expect_err("not a dictionary");
    assert!(
        matches!(
            error,
            Error::Malformed { what, .. } if what == "an /Extensions entry must be a dictionary"
        ),
        "{error:?}"
    );
}

#[test]
fn extension_version_direct_arrays_are_skipped_without_resolving_entries() {
    let document =
        catalog("/Extensions << /D << /BaseVersion [99 0 R] /ExtensionLevel [99 0 R] >> >>");
    let extensions = document.extensions().expect("one extension");
    assert_eq!(extensions.len(), 1);
    assert_eq!(extensions[0].developer, "D");
    assert!(extensions[0].base_version.is_none());
    assert!(extensions[0].extension_level.is_none());
}
