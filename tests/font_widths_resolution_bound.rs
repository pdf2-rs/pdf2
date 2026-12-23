//! Direct and indirect simple-font `/Widths` arrays are capped before any
//! entry is resolved.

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

fn simple_document(widths: &str, extra: Option<&str>) -> Vec<u8> {
    let content = "BT /F1 12 Tf (A) Tj ET";
    let mut objects = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 4 0 R \
         /Resources << /Font << /F1 5 0 R >> >> >>"
            .to_string(),
        format!(
            "<< /Length {} >>\nstream\n{content}\nendstream",
            content.len()
        ),
        format!(
            "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica \
             /Encoding /WinAnsiEncoding /FirstChar 65 /Widths {widths} >>"
        ),
    ];
    if let Some(extra) = extra {
        objects.push(extra.to_string());
    }
    pdf(&objects)
}

#[test]
fn oversized_direct_widths_is_refused_before_resolving_entries() {
    // 4097 missing references: the ceiling runs before any reference is
    // resolved, so the error is TooMany rather than Malformed.
    let entries = "99 0 R ".repeat(4097);
    let bytes = simple_document(&format!("[{entries}]"), None);
    let document = Document::open(&bytes[..]).expect("opens");
    let page = document.page(0).expect("page");
    assert!(matches!(
        document.extract_text(&page),
        Err(Error::TooMany {
            what: "/Widths entries",
            limit: 4096
        })
    ));
}

#[test]
fn oversized_scalar_widths_is_refused() {
    // A 4097-entry scalar array used to bypass the reader's cap entirely.
    let entries = "600 ".repeat(4097);
    let bytes = simple_document(&format!("[{entries}]"), None);
    let document = Document::open(&bytes[..]).expect("opens");
    let page = document.page(0).expect("page");
    assert!(matches!(
        document.extract_text(&page),
        Err(Error::TooMany {
            what: "/Widths entries",
            limit: 4096
        })
    ));
}

#[test]
fn oversized_indirect_widths_is_refused_before_resolving_entries() {
    let entries = "99 0 R ".repeat(4097);
    let bytes = simple_document("6 0 R", Some(&format!("[{entries}]")));
    let document = Document::open(&bytes[..]).expect("opens");
    let page = document.page(0).expect("page");
    assert!(matches!(
        document.extract_text(&page),
        Err(Error::TooMany {
            what: "/Widths entries",
            limit: 4096
        })
    ));
}

#[test]
fn indirect_width_entry_resolves_to_its_number() {
    let bytes = simple_document("[6 0 R]", Some("600"));
    let document = Document::open(&bytes[..]).expect("opens");
    let page = document.page(0).expect("page");
    assert_eq!(document.extract_text(&page).expect("text"), "A");
    let span = document.spans(&page).expect("spans").remove(0);
    assert!((span.bounds.x1 - span.bounds.x0 - 7.2).abs() < 0.01);
}
