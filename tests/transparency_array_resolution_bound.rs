//! Transparency detection ignores direct arrays without resolving their
//! entries first.

use pdf2::Document;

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

fn page(extra: &str) -> Document {
    Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] {extra} >>"),
    ]))
    .expect("opens")
}

fn with_resources(resources: &str) -> Document {
    page(&format!("/Resources << {resources} >>"))
}

fn assert_opaque(document: Document) {
    assert!(!document.page_uses_transparency(0).expect("opaque"));
}

#[test]
fn page_group_direct_array_is_ignored_without_resolving_entries() {
    assert_opaque(page("/Group [99 0 R]"));
}

#[test]
fn ext_gstate_map_direct_array_is_ignored_without_resolving_entries() {
    assert_opaque(with_resources("/ExtGState [99 0 R]"));
}

#[test]
fn ext_gstate_entry_direct_array_is_ignored_without_resolving_entries() {
    assert_opaque(with_resources("/ExtGState << /GS [99 0 R] >>"));
}

#[test]
fn ext_gstate_ca_direct_array_defaults_without_resolving_entries() {
    assert_opaque(with_resources("/ExtGState << /GS << /CA [99 0 R] >> >>"));
}

#[test]
fn ext_gstate_ca_lower_direct_array_defaults_without_resolving_entries() {
    assert_opaque(with_resources("/ExtGState << /GS << /ca [99 0 R] >> >>"));
}

#[test]
fn ext_gstate_blend_entry_direct_array_is_ignored_without_resolving_entries() {
    assert_opaque(with_resources(
        "/ExtGState << /GS << /BM [/Normal [99 0 R]] >> >>",
    ));
}

#[test]
fn ext_gstate_soft_mask_direct_array_is_ignored_without_resolving_entries() {
    assert_opaque(with_resources("/ExtGState << /GS << /SMask [99 0 R] >> >>"));
}

#[test]
fn xobject_map_direct_array_is_ignored_without_resolving_entries() {
    assert_opaque(with_resources("/XObject [99 0 R]"));
}

#[test]
fn xobject_entry_direct_array_is_ignored_without_resolving_entries() {
    assert_opaque(with_resources("/XObject << /X1 [99 0 R] >>"));
}

#[test]
fn form_xobject_group_direct_array_is_ignored_without_resolving_entries() {
    let document = Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Resources << /XObject << /X1 4 0 R >> >> >>".into(),
        "<< /Subtype /Form /BBox [0 0 1 1] /Group [99 0 R] >>".into(),
    ]))
    .expect("opens");
    assert_opaque(document);
}

#[test]
fn form_xobject_soft_mask_direct_array_is_ignored_without_resolving_entries() {
    let document = Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Resources << /XObject << /X1 4 0 R >> >> >>".into(),
        "<< /Subtype /Form /BBox [0 0 1 1] /SMask [99 0 R] >>".into(),
    ]))
    .expect("opens");
    assert_opaque(document);
}

#[test]
fn form_stream_group_direct_array_is_ignored_without_resolving_entries() {
    let document = Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Resources << /XObject << /X1 4 0 R >> >> >>".into(),
        "<< /Subtype /Form /BBox [0 0 1 1] /Length 0 /Group [99 0 R] >>\nstream\n\nendstream"
            .into(),
    ]))
    .expect("opens");
    assert_opaque(document);
}
