//! A font's `/Encoding` dictionary resolves an indirect `/BaseEncoding`.

use pdf2::Document;

fn pdf(objects: &[&str]) -> Vec<u8> {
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
fn indirect_base_encoding_is_used_by_both_font_lookup_paths() {
    let content = "BT /F1 12 Tf 10 100 Td (\\351) Tj ET\n\
                   BT /F2 12 Tf 10 80 Td (\\351) Tj ET";
    let stream = format!(
        "<< /Length {} >>\nstream\n{content}\nendstream",
        content.len()
    );
    let document = Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 4 0 R \
         /Resources << /Font << /F1 5 0 R /F2 6 0 R >> >> >>",
        &stream,
        // F1's /Encoding is an indirect dictionary whose /BaseEncoding is indirect.
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding 7 0 R >>",
        // F2's /Encoding is a direct dictionary whose /BaseEncoding is indirect.
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica \
         /Encoding << /BaseEncoding 8 0 R >> >>",
        "<< /BaseEncoding 8 0 R >>",
        "/WinAnsiEncoding",
    ]))
    .expect("opens");
    let page = document.page(0).expect("page");
    assert_eq!(
        document.extract_text(&page).expect("text"),
        "é\né",
        "both lookup paths take WinAnsiEncoding from the indirect /BaseEncoding"
    );
}
