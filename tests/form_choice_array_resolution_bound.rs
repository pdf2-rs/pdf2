//! Form choice and widget readers do not resolve entries of direct arrays.

use pdf2::{Document, Error};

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

fn form(field: &str) -> Document {
    Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /AcroForm 3 0 R >>".into(),
        "<< /Type /Pages /Kids [4 0 R] /Count 1 >>".into(),
        "<< /Fields [5 0 R] >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>".into(),
        field.into(),
    ]))
    .expect("opens")
}

fn assert_malformed<T: std::fmt::Debug>(result: pdf2::Result<T>, what: &str) {
    let error = result.expect_err("shape check must refuse the array");
    assert!(
        matches!(error, Error::Malformed { what: actual, .. } if actual == what),
        "expected Malformed {what:?}, got {error:?}"
    );
}

#[test]
fn selected_indices_nested_array_is_refused_without_resolving() {
    let document = form("<< /T (Pick) /FT /Ch /I [[99 0 R]] >>");
    let fields = pdf2::fields(&document).expect("fields");
    assert_malformed(
        fields[0].selected_indices(&document),
        "/I holds an entry that is not an integer",
    );
}

#[test]
fn field_value_nested_array_is_refused_without_resolving() {
    let document = form("<< /T (Pick) /FT /Ch /V [[99 0 R]] >>");
    assert_malformed(
        pdf2::fields(&document),
        "a field /V or /DV array holds something that is not a string",
    );
}

#[test]
fn field_default_value_nested_array_is_refused_without_resolving() {
    let document = form("<< /T (Pick) /FT /Ch /DV [[99 0 R]] >>");
    assert_malformed(
        pdf2::fields(&document),
        "a field /V or /DV array holds something that is not a string",
    );
}

#[test]
fn widget_colour_nested_arrays_are_ignored_without_resolving() {
    let document = form(
        "<< /T (W) /FT /Btn /Subtype /Widget /Rect [0 0 10 10] \
         /MK << /BG [[99 0 R]] /BC [[99 0 R]] >> >>",
    );
    let appearances = document.form_field_appearances().expect("appearances");
    let widget = &appearances[0].widgets[0];
    assert_eq!(widget.background, None);
    assert_eq!(widget.border, None);
    assert_eq!(widget.rotation, 0);
    assert_eq!(widget.caption, None);
}
