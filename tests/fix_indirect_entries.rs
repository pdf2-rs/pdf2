use pdf2::{DestinationKind, Document, FieldKind, FieldValue, ObjectId, Rect, StructChild};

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

#[test]
fn outline_title_flags_and_goto_type_resolve_indirect_values() {
    let document = Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /Outlines 4 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>",
        "<< /Type /Outlines /First 5 0 R /Count 1 >>",
        "<< /Title 6 0 R /F 7 0 R /A 8 0 R /Count 10 0 R >>",
        "(Indirect title)",
        "3",
        "<< /S 9 0 R /D [3 0 R /Fit] >>",
        "/GoTo",
        "1",
    ]))
    .expect("opens");
    let outlines = document.outlines().expect("outlines");
    assert_eq!(outlines.len(), 1);
    assert_eq!(outlines[0].title, "Indirect title");
    assert!(outlines[0].open && outlines[0].bold && outlines[0].italic);
    let destination = outlines[0].destination.as_ref().expect("destination");
    assert_eq!(destination.page, Some(0));
    assert_eq!(destination.kind, DestinationKind::Fit);
}

#[test]
fn form_field_attributes_and_widget_entries_resolve_indirect_values() {
    let document = Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R] >> >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>",
        "<< /T 10 0 R /Kids 11 0 R /FT 12 0 R /Ff 13 0 R /V 16 0 R /DV 17 0 R /DA 14 0 R /Q 15 0 R >>",
        "<< /T (child) /Subtype 18 0 R /Rect 19 0 R >>",
        "(unused)",
        "(unused)",
        "(unused)",
        "(unused)",
        "(parent)",
        "[5 0 R]",
        "/Tx",
        "5",
        "(0 g)",
        "1",
        "(initial)",
        "(default)",
        "/Widget",
        "[0 0 100 20]",
    ]))
    .expect("opens");
    let fields = pdf2::fields(&document).expect("fields");
    assert_eq!(fields.len(), 1);
    let field = &fields[0];
    assert_eq!(field.name, "parent.child");
    assert_eq!(field.kind, FieldKind::Text);
    assert_eq!(field.flags, 5);
    assert_eq!(field.default_appearance.as_deref(), Some("0 g"));
    assert_eq!(field.quadding, 1);
    assert_eq!(field.value, Some(FieldValue::Text("initial".to_owned())));
    assert_eq!(field.default, Some(FieldValue::Text("default".to_owned())));
    assert_eq!(field.widgets.len(), 1);
    assert_eq!(field.widgets[0].rect, Rect::new(0.0, 0.0, 100.0, 20.0));
}

#[test]
fn structure_type_and_k_array_resolve_indirect_values() {
    let document = Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /StructTreeRoot 4 0 R /MarkInfo << /Marked true >> >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>",
        "<< /Type /StructTreeRoot /K 5 0 R >>",
        "[6 0 R]",
        "<< /S 7 0 R /K [0] >>",
        "/P",
    ]))
    .expect("opens");
    let root = document
        .structure_tree()
        .expect("tree")
        .expect("structure tree");
    assert_eq!(root.children.len(), 1);
    let StructChild::Element(element) = &root.children[0] else {
        panic!("expected an element child");
    };
    assert_eq!(element.kind.as_deref(), Some("P"));
    assert_eq!(element.id, Some(ObjectId::new(6, 0)));
    assert!(element.children[0].is_content(0));
}
