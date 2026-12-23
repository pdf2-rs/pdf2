//! Oversized form arrays are refused before `resolve` expands their entries.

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

#[test]
fn oversized_field_value_array_is_refused_before_resolving_entries() {
    // Missing references would fail resolution with Malformed; the entry
    // ceiling must be checked first so no entry is resolved at all.
    let entries = "99 0 R ".repeat(4097);
    let bytes = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /AcroForm 3 0 R >>".into(),
        "<< /Type /Pages /Kids [] /Count 0 >>".into(),
        "<< /Fields [4 0 R] >>".into(),
        format!("<< /T (F) /FT /Ch /V [{entries}] >>"),
    ]);
    let document = Document::open(&bytes[..]).expect("opens");
    assert!(matches!(
        pdf2::fields(&document),
        Err(Error::TooMany {
            what: "a choice field /V array's entries",
            limit: 4096
        })
    ));
}

#[test]
fn oversized_selected_indices_array_is_refused_before_resolving_entries() {
    let entries = "99 0 R ".repeat(4097);
    let bytes = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /AcroForm 3 0 R >>".into(),
        "<< /Type /Pages /Kids [] /Count 0 >>".into(),
        "<< /Fields [4 0 R] >>".into(),
        format!("<< /T (C) /FT /Ch /I [{entries}] >>"),
    ]);
    let document = Document::open(&bytes[..]).expect("opens");
    let fields = pdf2::fields(&document).expect("fields");
    assert!(matches!(
        fields[0].selected_indices(&document),
        Err(Error::TooMany {
            what: "/I entries",
            limit: 4096
        })
    ));
}
