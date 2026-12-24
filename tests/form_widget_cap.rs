//! The widgets of every form field share one aggregate ceiling, so one field
//! subtree repeated through `/Fields` cannot multiply cloned widget dicts past
//! the bound.

use pdf2::{Document, Error};

fn pdf(objects: &[String]) -> Vec<u8> {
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

#[test]
fn repeated_field_subtrees_cannot_multiply_widgets_past_the_aggregate_cap() {
    // 257 fields each carry 256 widget references: 65 792 widgets, past the
    // 65 536 aggregate ceiling, from a file of a few dozen kilobytes.
    let fields = "4 0 R ".repeat(257);
    let kids = "5 0 R ".repeat(256);
    let bytes = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /AcroForm 3 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [] /Count 0 >>".to_owned(),
        format!("<< /Fields [{fields}] >>"),
        format!("<< /T (f) /FT /Tx /Kids [{kids}] >>"),
        "<< /Type /Annot /Subtype /Widget /Rect [0 0 10 10] >>".to_owned(),
    ]);
    let document = Document::open(bytes).expect("opens");
    assert!(
        matches!(
            pdf2::fields(&document),
            Err(Error::TooMany {
                what: "form widgets",
                limit: 65_536
            })
        ),
        "repeated widgets must be refused"
    );
}
