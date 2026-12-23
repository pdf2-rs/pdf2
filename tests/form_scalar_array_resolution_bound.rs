//! Form readers ignore non-scalar entries without resolving their array items.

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

/// A form whose field dictionaries carry the given objects beyond the catalog,
/// page tree, AcroForm and `/Fields` entries.
fn form(extra: &[&str]) -> Document {
    let mut objects = vec![
        "<< /Type /Catalog /Pages 2 0 R /AcroForm 3 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [4 0 R] /Count 1 >>".to_owned(),
        "<< /Fields [5 0 R] >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>".to_owned(),
    ];
    objects.extend(extra.iter().map(|body| (*body).to_owned()));
    Document::open(pdf(&objects)).expect("opens")
}

#[test]
fn field_scalar_arrays_are_not_resolved() {
    // Before the fix these direct arrays resolved the missing reference 99,
    // so reading the field tree failed with Malformed instead of ignoring
    // the non-scalar entries.
    let document = form(&[
        "<< /T (Parent) /FT /Tx /DA (0 g) /Q 2 /Kids [6 0 R] >>",
        "<< /T (Child) /FT [99 0 R] /Ff [99 0 R] /DA [99 0 R] /Q [99 0 R] >>",
    ]);
    let fields = pdf2::fields(&document).expect("fields");
    assert_eq!(fields.len(), 1);
    assert_eq!(fields[0].name, "Parent.Child");
    assert_eq!(fields[0].kind, pdf2::FieldKind::Text);
    assert_eq!(fields[0].flags, 0);
    assert_eq!(fields[0].quadding, 2);
    assert_eq!(fields[0].default_appearance.as_deref(), Some("0 g"));
}

#[test]
fn field_metadata_scalar_arrays_are_not_resolved() {
    let document = form(&["<< /T (F) /FT /Tx /MaxLen [99 0 R] >>"]);
    let fields = pdf2::fields(&document).expect("fields");
    assert_eq!(fields[0].max_length(&document).expect("max length"), None);

    // A non-scalar /TU is still refused by the shape check, but the missing
    // reference inside it is never resolved: the error names the string rule.
    let document = form(&["<< /T (F) /FT /Tx /TU [99 0 R] >>"]);
    let error = document.form_field_metadata().expect_err("not a string");
    assert!(
        matches!(
            error,
            pdf2::Error::Malformed { what, .. }
                if what == "a form field metadata entry is not a string"
        ),
        "{error:?}"
    );
}

#[test]
fn widget_subtype_array_is_not_resolved() {
    let document = form(&["<< /T (W) /FT /Btn /Subtype [99 0 R] /Rect [0 0 1 1] >>"]);
    let fields = pdf2::fields(&document).expect("fields");
    assert_eq!(fields.len(), 1);
    assert!(fields[0].widgets.is_empty());
}

#[test]
fn widget_appearance_scalar_arrays_are_not_resolved() {
    let document = form(&[
        "<< /T (W) /FT /Btn /Subtype /Widget /Rect [0 0 1 1] /MK 6 0 R >>",
        "<< /R [99 0 R] >>",
    ]);
    let appearances = document.form_field_appearances().expect("appearances");
    assert_eq!(appearances[0].widgets[0].rotation, 0);
    assert_eq!(appearances[0].widgets[0].caption.as_deref(), None);

    let document = form(&[
        "<< /T (W) /FT /Btn /Subtype /Widget /Rect [0 0 1 1] /MK 6 0 R >>",
        "<< /CA [99 0 R] >>",
    ]);
    let error = document.form_field_appearances().expect_err("not a string");
    assert!(
        matches!(
            error,
            pdf2::Error::Malformed { what, .. }
                if what == "a widget /MK /CA caption must be a string"
        ),
        "{error:?}"
    );
}
