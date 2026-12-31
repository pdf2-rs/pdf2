//! Page `/TemplateInstantiated` (§7.7.3.3 Table 30).

use pdf2::{Document, Error, MutableDocument, Object};

fn pdf(objects: &[&str]) -> Vec<u8> {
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
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        &format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Rotate 90 {extra} >>"),
    ]))
    .expect("opens")
}

fn malformed(document: &Document) {
    let error = document
        .page_template_instantiated(0)
        .expect_err("malformed /TemplateInstantiated");
    assert!(matches!(error, Error::Malformed { .. }), "{error:?}");
}

#[test]
fn template_instantiated_reads_booleans_and_indirect_value() {
    assert_eq!(
        page("/TemplateInstantiated true")
            .page_template_instantiated(0)
            .expect("reads"),
        Some(true)
    );
    assert_eq!(
        page("/TemplateInstantiated false")
            .page_template_instantiated(0)
            .expect("reads"),
        Some(false)
    );
    let indirect = Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /TemplateInstantiated 4 0 R >>",
        "true",
    ]))
    .expect("opens");
    assert_eq!(
        indirect
            .page_template_instantiated(0)
            .expect("indirect reads"),
        Some(true)
    );
}

#[test]
fn template_instantiated_absent_or_null_is_none() {
    assert_eq!(page("").page_template_instantiated(0).expect("reads"), None);
    assert_eq!(
        page("/TemplateInstantiated null")
            .page_template_instantiated(0)
            .expect("reads"),
        None
    );
}

#[test]
fn template_instantiated_refuses_non_boolean_values() {
    malformed(&page("/TemplateInstantiated /True"));
    malformed(&page("/TemplateInstantiated (true)"));
    malformed(&page("/TemplateInstantiated [true]"));
    malformed(&page("/TemplateInstantiated << /V true >>"));
    malformed(&page("/TemplateInstantiated 1"));
    malformed(&page("/TemplateInstantiated 0"));
}

#[test]
fn template_instantiated_refuses_out_of_range_page() {
    let error = page("")
        .page_template_instantiated(1)
        .expect_err("out of range");
    assert!(matches!(error, Error::Malformed { .. }), "{error:?}");
}

#[test]
fn template_instantiated_set_and_clear_round_trip_preserving_page_keys() {
    let document = page("/Dur 4 /UserUnit 2");
    let before = document.page(0).expect("page");
    let mut edit = MutableDocument::new(document);
    edit.set_page_template_instantiated(0, Some(true))
        .expect("sets flag");
    let saved = edit.save_incremental().expect("saves");
    let updated = Document::open(&saved[..]).expect("reopens");
    assert_eq!(
        updated.page_template_instantiated(0).expect("reads"),
        Some(true)
    );
    let after = updated.page(0).expect("page");
    assert_eq!(after.rotate, before.rotate);
    assert_eq!(after.media_box, before.media_box);
    let dict = updated
        .get_object(after.id.expect("indirect page"))
        .expect("page dict");
    let dict = dict.as_dict().expect("dictionary");
    assert_eq!(
        dict.get(b"TemplateInstantiated"),
        Some(&Object::Boolean(true))
    );
    assert_eq!(dict.get(b"Dur"), Some(&Object::Integer(4)));
    assert_eq!(dict.get(b"UserUnit"), Some(&Object::Integer(2)));
    assert_eq!(dict.get(b"Rotate"), Some(&Object::Integer(90)));

    let mut edit = MutableDocument::new(updated);
    edit.set_page_template_instantiated(0, Some(false))
        .expect("sets false");
    let updated = Document::open(edit.save_incremental().expect("saves")).expect("reopens");
    assert_eq!(
        updated.page_template_instantiated(0).expect("reads"),
        Some(false)
    );

    let mut edit = MutableDocument::new(updated);
    edit.set_page_template_instantiated(0, None)
        .expect("clears flag");
    let cleared = Document::open(edit.save_incremental().expect("saves")).expect("reopens");
    assert_eq!(cleared.page_template_instantiated(0).expect("reads"), None);
    let cleared_page = cleared.page(0).expect("page");
    assert_eq!(cleared_page.rotate, before.rotate);
    assert_eq!(cleared_page.media_box, before.media_box);
    let dict = cleared
        .get_object(cleared_page.id.expect("indirect page"))
        .expect("page dict");
    let dict = dict.as_dict().expect("dictionary");
    assert_eq!(dict.get(b"Dur"), Some(&Object::Integer(4)));
    assert_eq!(dict.get(b"UserUnit"), Some(&Object::Integer(2)));
    assert_eq!(dict.get(b"TemplateInstantiated"), None);
}

#[test]
fn template_instantiated_setter_refuses_out_of_range_page_without_changing_document() {
    let mut edit = MutableDocument::new(page(""));
    let error = edit
        .set_page_template_instantiated(1, Some(true))
        .expect_err("out of range");
    assert!(matches!(error, Error::Malformed { .. }), "{error:?}");
    assert_eq!(
        Document::open(edit.save_incremental().expect("saves"))
            .expect("reopens")
            .page_template_instantiated(0)
            .expect("reads"),
        None
    );
}
