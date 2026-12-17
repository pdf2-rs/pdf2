use pdf2::{Document, Error, FieldKind};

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

#[test]
fn viewer_preference_flag_resolution_errors_propagate() {
    let document = Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /ViewerPreferences << /HideToolbar 9 0 R >> >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>".to_owned(),
    ]))
    .expect("opens");
    assert!(document.viewer_preferences().is_err());
}

#[test]
fn transparency_group_subtype_resolution_errors_propagate() {
    let document = Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Group 4 0 R >>".to_owned(),
        "<< /S 9 0 R >>".to_owned(),
    ]))
    .expect("opens");
    assert!(matches!(
        document.page_uses_transparency(0),
        Err(Error::Malformed { .. })
    ));
}

#[test]
fn indirect_acroform_fields_array_is_read() {
    let document = Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /AcroForm 4 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>".to_owned(),
        "<< /Fields 5 0 R >>".to_owned(),
        "[6 0 R]".to_owned(),
        "<< /T (name) /FT /Tx /V (value) >>".to_owned(),
    ]))
    .expect("opens");
    let fields = pdf2::fields(&document).expect("fields");
    assert_eq!(fields.len(), 1);
    assert_eq!(fields[0].name, "name");
    assert_eq!(fields[0].kind, FieldKind::Text);
}
