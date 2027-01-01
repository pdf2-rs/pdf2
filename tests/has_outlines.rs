//! Early-exit outline presence: absent, null, present and malformed roots.

use pdf2::Document;

fn pdf(objects: &[&str]) -> Vec<u8> {
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::with_capacity(objects.len());
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n{body}\nendobj\n", index + 1).as_bytes());
    }
    let xref = out.len();
    out.extend_from_slice(
        format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).as_bytes(),
    );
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

fn outlined(objects: &[&str]) -> Document {
    let open = pdf(objects);
    Document::open(open).expect("opens")
}

#[test]
fn absent_outlines_is_false() {
    let document = outlined(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [] /Count 0 >>",
    ]);
    assert!(!document.has_outlines().expect("presence"));
}

#[test]
fn null_outlines_is_absent() {
    let direct = outlined(&[
        "<< /Type /Catalog /Pages 2 0 R /Outlines null >>",
        "<< /Type /Pages /Kids [] /Count 0 >>",
    ]);
    assert!(!direct.has_outlines().expect("presence"));
    let indirect = outlined(&[
        "<< /Type /Catalog /Pages 2 0 R /Outlines 3 0 R >>",
        "<< /Type /Pages /Kids [] /Count 0 >>",
        "null",
    ]);
    assert!(!indirect.has_outlines().expect("presence"));
}

#[test]
fn empty_outline_root_without_first_item_is_false() {
    let document = outlined(&[
        "<< /Type /Catalog /Pages 2 0 R /Outlines 3 0 R >>",
        "<< /Type /Pages /Kids [] /Count 0 >>",
        "<< /Type /Outlines /Count 0 >>",
    ]);
    assert!(!document.has_outlines().expect("presence"));
}

#[test]
fn present_outlines_is_true() {
    let document = outlined(&[
        "<< /Type /Catalog /Pages 2 0 R /Outlines 4 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>",
        "<< /Type /Outlines /First 5 0 R >>",
        "<< /Title (Bookmark) /Dest [3 0 R /Fit] >>",
    ]);
    assert!(document.has_outlines().expect("presence"));
}

#[test]
fn malformed_outline_root_matches_outlines_error() {
    let document = outlined(&[
        "<< /Type /Catalog /Pages 2 0 R /Outlines 42 >>",
        "<< /Type /Pages /Kids [] /Count 0 >>",
    ]);
    let expected = document.outlines().expect_err("outlines refuses root");
    let error = document.has_outlines().expect_err("presence refuses root");
    assert_eq!(error, expected);
}

#[test]
fn malformed_first_item_matches_outlines_error() {
    let document = outlined(&[
        "<< /Type /Catalog /Pages 2 0 R /Outlines 3 0 R >>",
        "<< /Type /Pages /Kids [] /Count 0 >>",
        "<< /Type /Outlines /First 4 0 R >>",
        "42",
    ]);
    let expected = document.outlines().expect_err("outlines refuses item");
    let error = document.has_outlines().expect_err("presence refuses item");
    assert_eq!(error, expected);
}

#[test]
fn next_cycle_is_present() {
    let document = outlined(&[
        "<< /Type /Catalog /Pages 2 0 R /Outlines 3 0 R >>",
        "<< /Type /Pages /Kids [] /Count 0 >>",
        "<< /Type /Outlines /First 4 0 R >>",
        "<< /Title (A) /Next 5 0 R >>",
        "<< /Title (B) /Next 4 0 R >>",
    ]);
    assert!(document.has_outlines().expect("presence"));
    assert_eq!(document.outlines().expect("outlines").len(), 2);
}

#[test]
fn cyclic_outline_root_matches_outlines_error() {
    let self_first = outlined(&[
        "<< /Type /Catalog /Pages 2 0 R /Outlines 3 0 R >>",
        "<< /Type /Pages /Kids [] /Count 0 >>",
        "<< /Type /Outlines /First 3 0 R >>",
    ]);
    let expected = self_first.outlines().expect_err("outlines refuses cycle");
    let error = self_first
        .has_outlines()
        .expect_err("presence refuses cycle");
    assert_eq!(error, expected);
    let root_next = outlined(&[
        "<< /Type /Catalog /Pages 2 0 R /Outlines 3 0 R >>",
        "<< /Type /Pages /Kids [] /Count 0 >>",
        "<< /Type /Outlines /First 4 0 R >>",
        "<< /Title (A) /Next 3 0 R >>",
    ]);
    let expected = root_next.outlines().expect_err("outlines refuses cycle");
    let error = root_next
        .has_outlines()
        .expect_err("presence refuses cycle");
    assert_eq!(error, expected);
}

#[test]
fn present_outlines_does_not_resolve_item_fields() {
    let document = outlined(&[
        "<< /Type /Catalog /Pages 2 0 R /Outlines 3 0 R >>",
        "<< /Type /Pages /Kids [] /Count 0 >>",
        "<< /Type /Outlines /First 4 0 R >>",
        "<< /Title 99 0 R >>",
    ]);
    assert!(document.has_outlines().expect("presence"));
    assert!(document.outlines().is_err());
}
