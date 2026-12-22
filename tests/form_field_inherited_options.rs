//! A choice field inherits `/Opt` from an ancestor field dictionary (12.7.3).

use pdf2::{Document, FieldValue, MutableDocument};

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

fn document_with_inherited_options() -> Document {
    Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /AcroForm 6 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Annots [5 0 R] >>",
        "<< /T (Group) /FT /Ch /Opt [(alpha) [(beta) (Beta)]] /Kids [5 0 R] >>",
        "<< /T (Pick) /Parent 4 0 R /Subtype /Widget /Rect [10 10 90 30] /V (alpha) >>",
        "<< /Fields [4 0 R] >>",
    ]))
    .expect("document opens")
}

#[test]
fn a_choice_field_reads_options_inherited_from_its_parent() {
    let document = document_with_inherited_options();
    let fields = pdf2::fields(&document).expect("fields");
    assert_eq!(fields.len(), 1);
    assert_eq!(fields[0].name, "Group.Pick");
    let choices = fields[0].choices(&document).expect("choices");
    assert_eq!(choices.len(), 2, "the parent /Opt supplies the choices");
    assert_eq!(choices[0].export, "alpha");
    assert_eq!(choices[0].display, "alpha");
    assert_eq!(choices[1].export, "beta");
    assert_eq!(choices[1].display, "Beta");
}

#[test]
fn a_choice_field_resolves_a_display_name_against_inherited_options() {
    let mut edit = MutableDocument::new(document_with_inherited_options());
    edit.set_choice_with_need_appearances("Group.Pick", &["Beta"], Some(true))
        .expect("select the inherited display name");
    let reopened = Document::open(edit.save_incremental().expect("save")).expect("reopen");
    let field = pdf2::field(&reopened, "Group.Pick")
        .expect("lookup")
        .expect("field");
    assert_eq!(field.value, Some(FieldValue::Text("beta".to_owned())));
    assert_eq!(field.selected_indices(&reopened).expect("indices"), [1]);
}
