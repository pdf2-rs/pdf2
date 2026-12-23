//! Complete form field metadata is read from the field tree and widgets.

use pdf2::{Document, FieldKind};

fn pdf() -> Vec<u8> {
    let objects = [
        (
            "1",
            "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R] >> >>",
        ),
        ("2", "<< /Type /Pages /Kids [3 0 R] /Count 1 >>"),
        (
            "3",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R] >>",
        ),
        (
            "4",
            "<< /Type /Annot /Subtype /Widget /FT /Tx /T (Name) /Rect [10 10 80 30] \
             /TU (Your name) /TM (name_map) /RV (rich value) /DS (Helvetica 12) /MaxLen 20 >>",
        ),
    ];
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::new();
    for (number, body) in objects {
        offsets.push((number, out.len()));
        out.extend_from_slice(format!("{number} 0 obj\n{body}\nendobj\n").as_bytes());
    }
    let xref = out.len();
    out.extend_from_slice(b"xref\n");
    for (number, offset) in &offsets {
        out.extend_from_slice(format!("{number} 1\n{offset:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(b"trailer\n<< /Size 5 /Root 1 0 R >>\n");
    out.extend_from_slice(format!("startxref\n{xref}\n%%EOF\n").as_bytes());
    out
}

#[test]
fn form_field_metadata_reads_tooltip_mapping_rich_text_style_and_limit() {
    let document = Document::open(pdf()).expect("open");
    let metadata = document.form_field_metadata().expect("metadata");
    assert_eq!(metadata.len(), 1);
    let field = &metadata[0];
    assert_eq!(field.name, "Name");
    assert_eq!(field.kind, FieldKind::Text);
    assert_eq!(field.tooltip.as_deref(), Some("Your name"));
    assert_eq!(field.mapping_name.as_deref(), Some("name_map"));
    assert_eq!(field.rich_text_value.as_deref(), Some("rich value"));
    assert_eq!(field.default_style.as_deref(), Some("Helvetica 12"));
    assert_eq!(field.max_length, Some(20));
}

#[test]
fn form_field_metadata_reads_rich_text_stream() {
    let text = "Rich text RV";
    let objects = [
        (
            "1",
            "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R] >> >>".to_owned(),
        ),
        ("2", "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned()),
        (
            "3",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R] >>".to_owned(),
        ),
        (
            "4",
            "<< /Type /Annot /Subtype /Widget /FT /Tx /T (Name) /Rect [10 10 80 30] \
             /RV 5 0 R >>"
                .to_owned(),
        ),
        (
            "5",
            format!("<< /Length {} >>\nstream\n{text}\nendstream", text.len()),
        ),
    ];
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::new();
    for (number, body) in &objects {
        offsets.push((*number, out.len()));
        out.extend_from_slice(format!("{number} 0 obj\n{body}\nendobj\n").as_bytes());
    }
    let xref = out.len();
    out.extend_from_slice(b"xref\n");
    for (number, offset) in &offsets {
        out.extend_from_slice(format!("{number} 1\n{offset:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(b"trailer\n<< /Size 6 /Root 1 0 R >>\n");
    out.extend_from_slice(format!("startxref\n{xref}\n%%EOF\n").as_bytes());

    let document = Document::open(out).expect("open");
    let metadata = document.form_field_metadata().expect("metadata");
    assert_eq!(metadata.len(), 1);
    assert_eq!(
        metadata[0].rich_text_value.as_deref(),
        Some(text),
        "an /RV text stream must decode like a text string"
    );
}
