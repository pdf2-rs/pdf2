//! Direct `/W` and `/DescendantFonts` arrays are read on demand, not resolved
//! whole before validation.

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

fn composite_document(descendants: &str, descendant: &str) -> Vec<u8> {
    let content = "BT /F1 12 Tf (A) Tj ET";
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 4 0 R \
         /Resources << /Font << /F1 5 0 R >> >> >>"
            .into(),
        format!(
            "<< /Length {} >>\nstream\n{content}\nendstream",
            content.len()
        ),
        format!(
            "<< /Type /Font /Subtype /Type0 /BaseFont /X /Encoding /90ms-RKSJ-H \
             /DescendantFonts {descendants} >>"
        ),
        format!("<< /Type /Font /Subtype /CIDFontType2 /BaseFont /X {descendant} >>"),
    ])
}

#[test]
fn malformed_w_entry_is_refused_before_later_references_resolve() {
    // The trailing missing reference must never be reached: pre-fix, resolving
    // the whole direct array first failed on it instead of on the bad entry.
    let bytes = composite_document("[6 0 R]", "/W [1 << >> 99 0 R]");
    let document = Document::open(&bytes[..]).expect("opens");
    let page = document.page(0).expect("page");
    assert!(matches!(
        document.extract_text(&page),
        Err(Error::Malformed {
            what: "/W entry is neither an array nor a range",
            ..
        })
    ));
}

#[test]
fn oversized_w_array_is_refused_before_resolving_entries() {
    // 4097 entries of missing references: the entry ceiling is checked before
    // any reference is resolved, so the error is TooMany rather than Malformed.
    let entries = "99 0 R ".repeat(4097);
    let bytes = composite_document("[6 0 R]", &format!("/W [{entries}]"));
    let document = Document::open(&bytes[..]).expect("opens");
    let page = document.page(0).expect("page");
    assert!(matches!(
        document.extract_text(&page),
        Err(Error::TooMany {
            what: "/W entries",
            limit: 4096
        })
    ));
}

#[test]
fn descendant_fonts_only_resolves_its_first_entry() {
    // Only the first /DescendantFonts entry is used. Pre-fix, resolving the
    // direct array eagerly failed on the trailing missing reference.
    let bytes = composite_document("[6 0 R 99 0 R]", "/DW 1000 /W [1 [600]]");
    let document = Document::open(&bytes[..]).expect("opens");
    let page = document.page(0).expect("page");
    assert_eq!(document.extract_text(&page).expect("text"), "A");
}

#[test]
fn malformed_w_widths_are_refused_not_zero() {
    for descendant in [
        // A range entry cut off before its width.
        "/W [1 2]",
        // A non-numeric range width.
        "/W [1 2 (wide)]",
        // A non-numeric entry in the array form.
        "/W [1 [500 null]]",
    ] {
        let bytes = composite_document("[6 0 R]", descendant);
        let document = Document::open(&bytes[..]).expect("opens");
        let page = document.page(0).expect("page");
        assert!(
            matches!(document.extract_text(&page), Err(Error::Malformed { .. })),
            "{descendant} must be malformed"
        );
    }
}
