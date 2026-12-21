//! `/ToUnicode` `bfrange` bounds: a four-byte domain must not overflow the
//! mapping count or the array domain comparison, and an over-budget range is
//! refused before it allocates.

use pdf2::Document;

/// Assemble a classic-xref PDF around `(object number, body)` pairs.
fn pdf(objects: &[(u32, &str)]) -> Vec<u8> {
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::new();
    for (number, body) in objects {
        offsets.push((*number, out.len()));
        out.extend_from_slice(format!("{number} 0 obj\n{body}\nendobj\n").as_bytes());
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

/// A one-page PDF with a composite font whose `/ToUnicode` is `to_unicode` and
/// whose content shows `content`.
fn composite_with(to_unicode: &str, content: &str) -> Vec<u8> {
    let stream = |body: &str| format!("<< /Length {} >>\nstream\n{body}\nendstream", body.len());
    let map = stream(to_unicode);
    let page = stream(content);
    pdf(&[
        (1, "<< /Type /Catalog /Pages 2 0 R >>"),
        (2, "<< /Type /Pages /Kids [3 0 R] /Count 1 >>"),
        (
            3,
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Contents 4 0 R \
             /Resources << /Font << /F1 5 0 R >> >> >>",
        ),
        (4, &page),
        (
            5,
            "<< /Type /Font /Subtype /Type0 /BaseFont /X /Encoding /Identity-H \
             /DescendantFonts [6 0 R] /ToUnicode 7 0 R >>",
        ),
        (
            6,
            "<< /Type /Font /Subtype /CIDFontType2 /BaseFont /X /DW 1000 >>",
        ),
        (7, &map),
    ])
}

#[test]
fn a_bfrange_past_the_mapping_budget_is_refused_not_overflowed() {
    // Four-byte bounds: `last - first + 1` is 2^32, which does not fit in a
    // `u32`. Before the fix this panicked in debug (and wrapped to zero in
    // release, expanding past the cap check).
    let map = "\
/CIDInit /ProcSet findresource begin
12 dict begin
begincmap
1 begincodespacerange
<00000000> <FFFFFFFF>
endcodespacerange
1 beginbfrange
<00000000> <FFFFFFFF> <0041>
endbfrange
endcmap
end
end
";
    let bytes = composite_with(map, "BT /F1 12 Tf 10 50 Td <00000000> Tj ET");
    let document = Document::open(bytes).expect("open");
    let page = document.page(0).expect("page");
    let error = document
        .extract_text(&page)
        .expect_err("an over-budget bfrange is refused");
    assert!(error.to_string().contains("too many mappings"), "{error}");
}

#[test]
fn a_bfrange_array_at_the_largest_four_byte_code_does_not_overflow() {
    // The domain is a single code, `0xFFFFFFFF`: incrementing the domain index
    // and comparing against `last + 1` used to overflow `u32` even though there
    // is exactly one mapping.
    let map = "\
/CIDInit /ProcSet findresource begin
12 dict begin
begincmap
1 begincodespacerange
<00000000> <FFFFFFFF>
endcodespacerange
1 beginbfrange
<FFFFFFFF> <FFFFFFFF> [<0041>]
endbfrange
endcmap
end
end
";
    let bytes = composite_with(map, "BT /F1 12 Tf 10 50 Td <FFFFFFFF> Tj ET");
    let document = Document::open(bytes).expect("open");
    let page = document.page(0).expect("page");
    assert_eq!(document.extract_text(&page).expect("text"), "A");
}
