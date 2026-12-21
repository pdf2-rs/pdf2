//! Oversized widget `/MK` style arrays are refused before `resolve` expands them.

use pdf2::{Document, Error, MutableDocument};

fn pdf(objects: &[&str]) -> Vec<u8> {
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::with_capacity(objects.len());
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

const FONT: &str = "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>";

fn form_with_style(mk: &str, extra: &str) -> Vec<u8> {
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /AcroForm 7 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [5 0 R] >>",
        "<< /T (Name) /FT /Tx /V (Ada) /DA (/Helv 12 Tf 0 g) /Kids [5 0 R] >>",
        &format!(
            "<< /Type /Annot /Subtype /Widget /Parent 4 0 R /Rect [10 10 90 30] /MK << {mk} >> {extra} >>"
        ),
        FONT,
        "<< /Fields [4 0 R] /DR << /Font << /Helv 6 0 R >> >> >>",
    ])
}

#[test]
fn oversized_mk_colour_array_is_refused() {
    let mut bg = String::from("[");
    for index in 0..4097 {
        if index > 0 {
            bg.push(' ');
        }
        bg.push('0');
    }
    bg.push(']');
    let bytes = form_with_style(&format!("/BG {bg}"), "");
    let mut edit = MutableDocument::new(Document::open(bytes).expect("opens"));
    let error = edit
        .regenerate_form_appearances()
        .expect_err("oversized /MK /BG must be refused");
    assert!(
        matches!(error, Error::TooMany { limit: 4096, .. }),
        "{error}"
    );
}

#[test]
fn oversized_mk_border_array_is_refused() {
    let mut border = String::from("[0 0 1");
    for _ in 0..4097 {
        border.push_str(" 0");
    }
    border.push(']');
    let bytes = form_with_style("/BC [0]", &format!("/Border {border}"));
    let mut edit = MutableDocument::new(Document::open(bytes).expect("opens"));
    let error = edit
        .regenerate_form_appearances()
        .expect_err("oversized /MK /Border must be refused");
    assert!(
        matches!(error, Error::TooMany { limit: 4096, .. }),
        "{error}"
    );
}
