//! Form `/MaxLen` is inheritable (Table 229): a terminal field under an
//! ancestor that states it reads and renders the ancestor's limit.

use pdf2::{Document, MutableDocument, Object};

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
fn max_length_inherits_from_an_ancestor_field() {
    let document = Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /AcroForm 10 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Annots [7 0 R 8 0 R] >>",
        "<< /T (Parent) /FT /Tx /MaxLen 9 0 R /Kids [5 0 R 6 0 R] >>",
        "<< /T (Inherited) /Kids [7 0 R] >>",
        "<< /T (Own) /MaxLen 4 /Kids [8 0 R] >>",
        "<< /Subtype /Widget /Rect [0 0 100 20] >>",
        "<< /Subtype /Widget /Rect [0 0 100 20] >>",
        "8",
        "<< /Fields [4 0 R] >>",
    ]))
    .expect("opens");
    let fields = pdf2::fields(&document).expect("fields");
    let inherited = fields
        .iter()
        .find(|field| field.name == "Parent.Inherited")
        .expect("inherited field");
    assert_eq!(
        inherited.max_length(&document).expect("max length"),
        Some(8),
        "an indirect /MaxLen on an ancestor applies"
    );
    let own = fields
        .iter()
        .find(|field| field.name == "Parent.Own")
        .expect("own field");
    assert_eq!(
        own.max_length(&document).expect("max length"),
        Some(4),
        "a nearer /MaxLen overrides the ancestor"
    );
    let metadata = document.form_field_metadata().expect("metadata");
    let inherited_meta = metadata
        .iter()
        .find(|field| field.name == "Parent.Inherited")
        .expect("metadata");
    assert_eq!(inherited_meta.max_length, Some(8));
}

#[test]
fn a_comb_fill_uses_a_max_length_inherited_from_an_ancestor() {
    let mut edit = MutableDocument::new(
        Document::open(pdf(&[
            "<< /Type /Catalog /Pages 2 0 R /AcroForm 7 0 R >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Annots [6 0 R] >>",
            "<< /T (Parent) /FT /Tx /Ff 16777216 /MaxLen 6 /DA (/Helv 12 Tf 0 g) /Kids [5 0 R] >>",
            "<< /T (Comb) /Kids [6 0 R] >>",
            "<< /Type /Annot /Subtype /Widget /Parent 5 0 R /Rect [10 10 130 30] >>",
            "<< /Fields [4 0 R] >>",
        ]))
        .expect("opens"),
    );
    edit.set_text("Parent.Comb", "AB12", Some(false))
        .expect("comb fill regenerates its appearance from the inherited limit");
    let saved = edit.save_incremental().expect("save");
    let document = Document::open(saved).expect("reopens");
    let catalog = document.catalog().expect("catalog");
    let acro = match catalog.as_dict().and_then(|dict| dict.get(b"AcroForm")) {
        Some(Object::Reference(id)) => document.get_object(*id).expect("acro"),
        other => panic!("/AcroForm is {other:?}"),
    };
    assert_eq!(
        acro.as_dict().and_then(|dict| dict.get(b"NeedAppearances")),
        None,
        "the appearance was regenerated"
    );
    let field = pdf2::field(&document, "Parent.Comb")
        .expect("lookup")
        .expect("Parent.Comb");
    assert_eq!(field.max_length(&document).expect("max length"), Some(6));
    let ap = field.widgets[0]
        .dict
        .get(b"AP")
        .and_then(Object::as_dict)
        .expect("/AP");
    let Some(Object::Reference(id)) = ap.get(b"N") else {
        panic!("expected indirect appearance stream");
    };
    let Object::Stream(stream) = document.get_object(*id).expect("stream") else {
        panic!("expected appearance stream");
    };
    let content = String::from_utf8_lossy(stream.data());
    // Six cells across the 120-unit widget width: cell 20, glyph 6 wide.
    assert!(content.contains("1 0 0 1 7.000 4.000 Tm"), "{content}");
    assert!(content.contains("1 0 0 1 27.000 4.000 Tm"), "{content}");
    for glyph in ["(A) Tj", "(B) Tj", "(1) Tj", "(2) Tj"] {
        assert!(content.contains(glyph), "comb missing {glyph}: {content}");
    }
}

#[test]
fn max_length_refuses_negative_and_non_integer_scalar_field_values() {
    for (value, what) in [
        ("-5", "a form field /MaxLen is negative"),
        ("(20)", "a form field /MaxLen is not an integer"),
    ] {
        let field_entry = format!("<< /T (F) /FT /Tx /MaxLen {value} >>");
        let document = Document::open(pdf(&[
            "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R] >> >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>",
            &field_entry,
        ]))
        .expect("opens");
        let fields = pdf2::fields(&document).expect("fields");
        let error = fields[0]
            .max_length(&document)
            .expect_err("a present scalar /MaxLen must be a non-negative integer");
        assert!(
            matches!(error, pdf2::Error::Malformed { what: got, .. } if got == what),
            "{error:?}"
        );
    }
}

#[test]
fn max_length_refuses_negative_and_non_integer_scalar_widget_values() {
    for (value, what) in [
        ("-5", "a form field /MaxLen is negative"),
        ("(20)", "a form field /MaxLen is not an integer"),
    ] {
        let widget = format!("<< /Subtype /Widget /Rect [0 0 100 20] /MaxLen {value} >>");
        let document = Document::open(pdf(&[
            "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R] >> >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Annots [5 0 R] >>",
            "<< /T (F) /FT /Tx /Kids [5 0 R] >>",
            &widget,
        ]))
        .expect("opens");
        let fields = pdf2::fields(&document).expect("fields");
        let error = fields[0]
            .max_length(&document)
            .expect_err("a widget scalar /MaxLen must be a non-negative integer");
        assert!(
            matches!(error, pdf2::Error::Malformed { what: got, .. } if got == what),
            "{error:?}"
        );
    }
}

#[test]
fn null_max_length_falls_through_to_an_inherited_value() {
    let document = Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /AcroForm 7 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Annots [6 0 R] >>",
        "<< /T (Parent) /FT /Tx /MaxLen 9 /Kids [5 0 R] >>",
        "<< /T (Child) /MaxLen null /Kids [6 0 R] >>",
        "<< /Subtype /Widget /Rect [0 0 100 20] >>",
        "<< /Fields [4 0 R] >>",
    ]))
    .expect("opens");
    let fields = pdf2::fields(&document).expect("fields");
    let child = fields
        .iter()
        .find(|field| field.name == "Parent.Child")
        .expect("child field");
    assert_eq!(child.max_length(&document).expect("max length"), Some(9));
}
