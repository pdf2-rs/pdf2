//! Visibility expression operands referencing an OCG through an indirect
//! reference alias resolve to the terminal OCG dictionary id.

use pdf2::{Document, ObjectId, OptionalContentVisibilityExpression};

fn build_pdf(objects: &[String]) -> Vec<u8> {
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

#[test]
fn visibility_expression_resolves_group_aliases_to_terminal_ocg() {
    let pdf = build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /OCProperties 5 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>".into(),
        "<< /Type /OCG /Name (Layer) >>".into(),
        "<< /OCGs [4 0 R] /D << /BaseState /ON >> >>".into(),
        "<< /Type /OCMD /OCGs [4 0 R] /VE [/And 8 0 R 4 0 R [/Not 7 0 R]] >>".into(),
        "4 0 R".into(),
        "7 0 R".into(),
    ]);
    let document = Document::open(pdf).expect("opens");
    let expression = document
        .optional_content_membership_visibility(ObjectId::new(6, 0))
        .expect("reads visibility expression")
        .expect("expression present");
    let group = OptionalContentVisibilityExpression::Group(ObjectId::new(4, 0));
    assert_eq!(
        expression,
        OptionalContentVisibilityExpression::And(vec![
            group.clone(),
            group.clone(),
            OptionalContentVisibilityExpression::Not(Box::new(group)),
        ])
    );
}
