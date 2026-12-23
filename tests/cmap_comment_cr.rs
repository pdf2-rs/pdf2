//! A `/ToUnicode` CMap comment ends at CR as well as LF.
//!
//! PostScript treats CR, LF and CRLF as end-of-line markers (ISO 32000-2
//! 7.2.2). A CMap written with CR line endings whose comment sits before
//! `beginbfchar` must still map the codes that follow; before the fix the
//! comment skip only stopped at LF and swallowed the whole mapping.

use pdf2::Document;

/// Assemble a classic-xref PDF around `(number, body)` byte pairs.
fn pdf(objects: &[(u32, &[u8])]) -> Vec<u8> {
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::new();
    for (number, body) in objects {
        offsets.push((*number, out.len()));
        out.extend_from_slice(format!("{number} 0 obj\n").as_bytes());
        out.extend_from_slice(body);
        out.extend_from_slice(b"\nendobj\n");
    }
    let xref = out.len();
    out.extend_from_slice(b"xref\n");
    for (number, offset) in &offsets {
        out.extend_from_slice(format!("{number} 1\n{offset:010} 00000 n \n").as_bytes());
    }
    let size = objects.iter().map(|(number, _)| *number).max().unwrap_or(0) + 1;
    out.extend_from_slice(format!("trailer\n<< /Size {size} /Root 1 0 R >>\n").as_bytes());
    out.extend_from_slice(format!("startxref\n{xref}\n%%EOF\n").as_bytes());
    out
}

#[test]
fn a_cmap_comment_terminated_by_cr_keeps_the_next_mapping() {
    let content = "BT /F1 12 Tf 10 50 Td <0041> Tj ET";
    let content_stream = format!(
        "<< /Length {} >>\nstream\n{content}\nendstream",
        content.len()
    );
    // The comment runs to a bare CR; the mapping on the following line must
    // survive. Before the fix the LF-only skip swallowed `beginbfchar` and the
    // extraction came back empty.
    let cmap = b"/CIDInit /ProcSet findresource begin\n\
12 dict begin\n\
begincmap\n\
/CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def\n\
1 begincodespacerange\n\
<0000> <FFFF>\n\
endcodespacerange\n\
% mapping follows\r1 beginbfchar\n\
<0041> <0058>\n\
endbfchar\n\
endcmap\n\
CMapName currentdict /CMap defineresource pop\n\
end\n\
end\n";
    let cmap_stream = {
        let mut stream = format!("<< /Length {} >>\nstream\n", cmap.len()).into_bytes();
        stream.extend_from_slice(cmap);
        stream.extend_from_slice(b"\nendstream");
        stream
    };
    let bytes = pdf(&[
        (1, b"<< /Type /Catalog /Pages 2 0 R >>"),
        (2, b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>"),
        (
            3,
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Contents 4 0 R \
             /Resources << /Font << /F1 5 0 R >> >> >>",
        ),
        (4, content_stream.as_bytes()),
        (
            5,
            b"<< /Type /Font /Subtype /Type0 /BaseFont /Test /Encoding /Identity-H \
             /DescendantFonts [6 0 R] /ToUnicode 7 0 R >>",
        ),
        (
            6,
            b"<< /Type /Font /Subtype /CIDFontType2 /BaseFont /Test \
             /CIDSystemInfo << /Registry (Adobe) /Ordering (Identity) /Supplement 0 >> \
             /DW 1000 >>",
        ),
        (7, &cmap_stream),
    ]);
    let document = Document::open(bytes).expect("document opens");
    let page = document.page(0).expect("page");
    assert_eq!(document.extract_text(&page).expect("text"), "X");
}
