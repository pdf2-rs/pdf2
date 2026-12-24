//! `/Opt` and `/I` belong to choice fields (12.7.4.4); a text field carrying
//! them is not a choice field and exposes neither choices nor selections.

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

#[test]
fn a_text_field_with_opt_and_i_exposes_no_choice_data() {
    let bytes = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /AcroForm 3 0 R >>".into(),
        "<< /Type /Pages /Kids [4 0 R] /Count 1 >>".into(),
        "<< /Fields [5 0 R] >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>".into(),
        "<< /T (Name) /FT /Tx /Opt [(alpha)] /I [0] >>".into(),
    ]);
    let document = Document::open(&bytes[..]).expect("opens");
    let fields = pdf2::fields(&document).expect("fields");
    assert_eq!(fields.len(), 1);
    let field = &fields[0];
    assert_eq!(field.name, "Name");
    assert!(
        field.choices(&document).expect("choices").is_empty(),
        "a text field is not a choice field"
    );
    assert!(
        field
            .selected_indices(&document)
            .expect("indices")
            .is_empty(),
        "a text field has no choice selection indices"
    );
}
