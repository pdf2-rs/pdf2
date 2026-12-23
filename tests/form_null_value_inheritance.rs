//! A null `/V` or `/DV` is equivalent to an absent entry (7.3.9), so it must
//! not mask the value a field inherits from its ancestor (12.7.3).

use pdf2::{Document, FieldValue};

fn pdf(objects: &[&str]) -> Vec<u8> {
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::new();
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

fn document() -> Document {
    Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /AcroForm 8 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Annots [7 0 R] >>",
        "<< /T (Group) /FT /Tx /V (Inherited) /DV 9 0 R /Kids [5 0 R] >>",
        "<< /T (Null) /V null /DV null /Kids [7 0 R] >>",
        "<< /T (Own) /FT /Ch /V (alpha) /Opt [(alpha) (beta)] >>",
        "<< /Subtype /Widget /Rect [0 0 100 20] >>",
        "<< /Fields [4 0 R 6 0 R] >>",
        "(Fallback)",
    ]))
    .expect("opens")
}

#[test]
fn explicit_null_value_and_default_inherit_from_the_ancestor() {
    let document = document();
    let fields = pdf2::fields(&document).expect("fields");
    let child = fields
        .iter()
        .find(|field| field.name == "Group.Null")
        .expect("child field");
    assert_eq!(
        child.value,
        Some(FieldValue::Text("Inherited".to_owned())),
        "/V null does not mask the inherited value"
    );
    assert_eq!(
        child.default,
        Some(FieldValue::Text("Fallback".to_owned())),
        "/DV null does not mask the inherited indirect default"
    );
}

#[test]
fn single_field_lookup_agrees_about_null_inheritance() {
    let document = document();
    let child = pdf2::field(&document, "Group.Null")
        .expect("lookup")
        .expect("child field");
    assert_eq!(child.value, Some(FieldValue::Text("Inherited".to_owned())));
    assert_eq!(child.default, Some(FieldValue::Text("Fallback".to_owned())));
}

#[test]
fn choice_values_skip_a_null_child_value() {
    let document = Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /AcroForm 3 0 R >>",
        "<< /Type /Pages /Kids [] /Count 0 >>",
        "<< /Fields [4 0 R] >>",
        "<< /T (Group) /FT /Ch /V (beta) /Opt [(alpha) (beta)] /Kids [5 0 R] >>",
        "<< /T (Child) /V null /Opt [(alpha) (beta)] >>",
    ]))
    .expect("opens");
    let child = pdf2::field(&document, "Group.Child")
        .expect("lookup")
        .expect("child field");
    assert_eq!(
        child.choice_values(&document).expect("choice values"),
        vec!["beta".to_owned()],
        "a null child /V reads the ancestor's selection"
    );
}
