//! Qualified form field names share the reader's text cap.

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
fn a_qualified_field_name_longer_than_the_text_cap_is_refused() {
    // Each /T is under the 4096-byte per-string cap, but the parent and child
    // joined with `.` exceed it. A shared field subtree would repeat such a
    // name once per leaf, so the joined name must be bounded before the tree
    // walk can multiply it.
    let parent = "p".repeat(2048);
    let child = "c".repeat(2048);
    let document = Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /AcroForm 4 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>".to_owned(),
        "<< /Fields [5 0 R] >>".to_owned(),
        format!("<< /T ({parent}) /FT /Tx /Kids [6 0 R] >>"),
        format!("<< /T ({child}) /FT /Tx >>"),
    ]))
    .expect("opens");
    for result in [
        pdf2::fields(&document).map(|fields| fields.len()),
        pdf2::field(&document, "target").map(|field| usize::from(field.is_some())),
    ] {
        assert!(
            matches!(
                result,
                Err(Error::TooMany {
                    what: "a text string",
                    limit: 4096
                })
            ),
            "{result:?}"
        );
    }
}
