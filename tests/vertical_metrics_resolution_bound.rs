//! Direct `/W2` and `/DW2` arrays are read in place and resolved per entry.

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

fn vertical_document(descendant: &str) -> Vec<u8> {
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
        "<< /Type /Font /Subtype /Type0 /BaseFont /X /Encoding /90ms-RKSJ-V \
         /DescendantFonts [6 0 R] >>"
            .into(),
        format!("<< /Type /Font /Subtype /CIDFontType2 /BaseFont /X /WMode 1 {descendant} >>"),
    ])
}

#[test]
fn malformed_w2_entry_is_refused_before_later_references_resolve() {
    // The trailing missing reference must never be reached: pre-fix, resolving
    // the whole direct array first failed on it instead of on the bad entry.
    let bytes = vertical_document("/W2 [1 << >> 99 0 R]");
    let document = Document::open(&bytes[..]).expect("opens");
    let page = document.page(0).expect("page");
    assert!(matches!(
        document.extract_text(&page),
        Err(Error::Malformed {
            what: "/W2 entry is neither an array nor a range",
            ..
        })
    ));
}

#[test]
fn oversized_dw2_is_refused_before_later_references_resolve() {
    let bytes = vertical_document("/DW2 [880 -1000 99 0 R]");
    let document = Document::open(&bytes[..]).expect("opens");
    let page = document.page(0).expect("page");
    assert!(matches!(
        document.extract_text(&page),
        Err(Error::Malformed {
            what: "/DW2 must be two numbers",
            ..
        })
    ));
}
