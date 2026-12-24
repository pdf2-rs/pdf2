//! `/Parent` on a non-popup annotation is not a popup link.
//!
//! A widget annotation commonly carries `/Parent` naming its form field
//! dictionary (12.7.3); Table 166 reserves the popup `/Parent` for
//! `/Subtype /Popup` annotations.

use pdf2::{Document, ObjectId};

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
fn a_widget_parent_field_is_not_a_popup_parent() {
    let bytes = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [6 0 R] >> >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Annots [4 0 R 5 0 R] >>".into(),
        "<< /Type /Annot /Subtype /Widget /Rect [0 0 20 10] /Parent 6 0 R /FT /Tx /T (Name) >>"
            .into(),
        "<< /Type /Annot /Subtype /Popup /Rect [30 0 60 20] /Parent 7 0 R >>".into(),
        "<< /T (Name) /FT /Tx /Kids [4 0 R] >>".into(),
        "<< /Type /Annot /Subtype /Square /Rect [0 20 10 30] >>".into(),
    ]);
    let document = Document::open(&bytes[..]).expect("opens");
    let popups = document.page_annotation_popups(0).expect("popups");
    assert_eq!(popups.len(), 2);
    assert_eq!(
        popups[0], None,
        "the widget's /Parent is its form field, not a popup"
    );
    let popup = popups[1].as_ref().expect("the Popup's /Parent is a link");
    assert_eq!(popup.parent, Some(ObjectId::new(7, 0)));
    assert_eq!(popup.parent_index, None, "object 7 is not an annotation");
    assert_eq!(popup.popup, None);
}
