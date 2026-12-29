//! Embedded font-program extraction: committed fixtures, simple and composite
//! fonts, unknown resources and bounded refusals.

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
    for offset in &offsets {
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

fn stream(dict: &str, data: &[u8]) -> String {
    format!(
        "<< /Length {} {dict} >>\nstream\n{}\nendstream",
        data.len(),
        String::from_utf8_lossy(data)
    )
}

fn open(objects: &[String]) -> Document {
    Document::open(pdf(objects)).expect("fixture opens")
}

fn open_fixture(name: &str) -> Document {
    let bytes = std::fs::read(format!("tests/fixtures/{name}")).expect("read fixture");
    Document::open(bytes).expect("fixture opens")
}

#[test]
fn extracts_committed_fixture_font_programs() {
    let book = open_fixture("book.pdf");
    let program = book
        .page_font_program(0, "F1")
        .expect("book program")
        .expect("book has /F1 program");
    let crimson = include_bytes!("fixtures/fonts/CrimsonText-Regular-subset.ttf");
    assert_eq!(program, crimson);
    assert_eq!(program.len(), 27888);
    assert_eq!(&program[..4], &[0, 1, 0, 0], "TrueType sfnt magic");

    let type1 = open_fixture("type1.pdf");
    let program = type1
        .page_font_program(0, "F1")
        .expect("type1 program")
        .expect("type1 has /F1 program");
    assert!(program.starts_with(b"%!PS-AdobeFont-1.0"), "PFB/PFA header");
    assert!(program.len() > 500);

    let opentype = open_fixture("opentype-truetype.pdf");
    let simple = opentype
        .page_font_program(0, "F1")
        .expect("simple OpenType program")
        .expect("simple page has /F1 program");
    let composite = opentype
        .page_font_program(1, "F1")
        .expect("composite OpenType program")
        .expect("composite page has /F1 program");
    assert_eq!(simple.len(), 1276);
    assert_eq!(&simple[..4], &[0, 1, 0, 0]);
    assert_eq!(simple, composite, "descendant shares the embedded program");
    assert!(simple.windows(4).any(|window| window == b"cmap"));

    let calibration = open_fixture("calibration.pdf");
    let simple = calibration
        .page_font_program(8, "F1")
        .expect("calibration simple program")
        .expect("page 9 has /F1 program");
    let composite = calibration
        .page_font_program(9, "F1")
        .expect("calibration composite program")
        .expect("page 10 has /F1 program");
    assert_eq!(&simple[..4], &[0, 1, 0, 0]);
    assert_eq!(simple, composite);

    let text = open_fixture("text.pdf");
    assert_eq!(
        text.page_font_program(0, "F1").expect("unembedded font"),
        None
    );
}

#[test]
fn extracts_inline_simple_and_composite_font_programs() {
    let document = open(&[
        String::from("<< /Type /Catalog /Pages 2 0 R >>"),
        String::from("<< /Type /Pages /Kids [3 0 R] /Count 1 >>"),
        String::from(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Resources << /Font << /F1 4 0 R /F2 5 0 R /F3 6 0 R /F4 7 0 R /F5 null >> >> >>",
        ),
        String::from("<< /Type /Font /Subtype /TrueType /BaseFont /A /FontDescriptor 8 0 R >>"),
        String::from("<< /Type /Font /Subtype /Type0 /BaseFont /B /DescendantFonts [9 0 R] >>"),
        String::from(
            "<< /Type /Font /Subtype /Type0 /BaseFont /C /DescendantFonts [11 0 R 12 0 R] >>",
        ),
        String::from("<< /Type /Font /Subtype /Type1 /BaseFont /D >>"),
        String::from("<< /Type /FontDescriptor /FontName /A /FontFile2 10 0 R >>"),
        String::from(
            "<< /Type /Font /Subtype /CIDFontType2 /BaseFont /B /FontDescriptor 13 0 R >>",
        ),
        stream("/Filter /ASCIIHexDecode", b"54544621>"),
        String::from("<< /Type /Font /Subtype /CIDFontType2 /BaseFont /C >>"),
        String::from(
            "<< /Type /Font /Subtype /CIDFontType2 /BaseFont /C /FontDescriptor 14 0 R >>",
        ),
        String::from("<< /Type /FontDescriptor /FontName /B /FontFile3 15 0 R >>"),
        String::from("<< /Type /FontDescriptor /FontName /C /FontFile 16 0 R >>"),
        stream("/Subtype /OpenType", b"OTF!"),
        stream("", b"T1!"),
    ]);

    assert_eq!(
        document.page_font_program(0, "F1").expect("simple"),
        Some(b"TTF!".to_vec()),
        "ASCIIHexDecode is unwound by the stream decoder"
    );
    assert_eq!(
        document.page_font_program(0, "F2").expect("composite"),
        Some(b"OTF!".to_vec())
    );
    assert_eq!(
        document
            .page_font_program(0, "F3")
            .expect("second descendant"),
        Some(b"T1!".to_vec()),
        "descendants are searched in array order"
    );
    assert_eq!(
        document.page_font_program(0, "F4").expect("unembedded"),
        None
    );
    assert_eq!(
        document.page_font_program(0, "F5").expect("null entry"),
        None
    );
    assert_eq!(
        document
            .page_font_program(0, "Missing")
            .expect("unknown name"),
        None
    );

    let bare = open(&[
        String::from("<< /Type /Catalog /Pages 2 0 R >>"),
        String::from("<< /Type /Pages /Kids [3 0 R] /Count 1 >>"),
        String::from("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>"),
    ]);
    assert_eq!(bare.page_font_program(0, "F1").expect("no resources"), None);
    assert!(matches!(
        bare.page_font_program(1, "F1"),
        Err(Error::Malformed { .. })
    ));
}

#[test]
fn refuses_over_cap_invalid_and_decode_failures() {
    let capped = open(&[
        String::from("<< /Type /Catalog /Pages 2 0 R >>"),
        String::from("<< /Type /Pages /Kids [3 0 R] /Count 1 >>"),
        String::from(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Resources << /Font << /F1 4 0 R >> >> >>",
        ),
        String::from("<< /Type /Font /Subtype /TrueType /BaseFont /A /FontDescriptor 5 0 R >>"),
        String::from("<< /Type /FontDescriptor /FontName /A /FontFile2 6 0 R >>"),
        stream("", b"0123456789"),
    ]);
    capped.set_decoded_limit(4);
    let error = capped
        .page_font_program(0, "F1")
        .expect_err("decoded limit refused");
    assert!(
        matches!(error, Error::Limit { limit: 4, .. }),
        "unexpected error: {error}"
    );

    let bad_filter = open(&[
        String::from("<< /Type /Catalog /Pages 2 0 R >>"),
        String::from("<< /Type /Pages /Kids [3 0 R] /Count 1 >>"),
        String::from(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Resources << /Font << /F1 4 0 R >> >> >>",
        ),
        String::from("<< /Type /Font /Subtype /TrueType /BaseFont /A /FontDescriptor 5 0 R >>"),
        String::from("<< /Type /FontDescriptor /FontName /A /FontFile2 6 0 R >>"),
        stream("/Filter /Bogus", b"data"),
    ]);
    assert!(matches!(
        bad_filter.page_font_program(0, "F1"),
        Err(Error::Malformed { .. })
    ));

    let bad_resources = open(&[
        String::from("<< /Type /Catalog /Pages 2 0 R >>"),
        String::from("<< /Type /Pages /Kids [3 0 R] /Count 1 >>"),
        String::from(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Resources << /Font (name) >> >>",
        ),
    ]);
    assert!(matches!(
        bad_resources.page_font_program(0, "F1"),
        Err(Error::Malformed { .. })
    ));

    let bad_entry = open(&[
        String::from("<< /Type /Catalog /Pages 2 0 R >>"),
        String::from("<< /Type /Pages /Kids [3 0 R] /Count 1 >>"),
        String::from(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Resources << /Font << /F1 5 >> >> >>",
        ),
    ]);
    assert!(matches!(
        bad_entry.page_font_program(0, "F1"),
        Err(Error::Malformed { .. })
    ));

    let cycle = open(&[
        String::from("<< /Type /Catalog /Pages 2 0 R >>"),
        String::from("<< /Type /Pages /Kids [3 0 R] /Count 1 >>"),
        String::from(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Resources << /Font << /F1 4 0 R >> >> >>",
        ),
        String::from("5 0 R"),
        String::from("4 0 R"),
    ]);
    assert!(matches!(
        cycle.page_font_program(0, "F1"),
        Err(Error::Malformed { .. })
    ));

    let mut descendants = String::from("[");
    for _ in 0..=4096 {
        descendants.push_str(" null");
    }
    descendants.push(']');
    let over_cap = open(&[
        String::from("<< /Type /Catalog /Pages 2 0 R >>"),
        String::from("<< /Type /Pages /Kids [3 0 R] /Count 1 >>"),
        String::from(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Resources << /Font << /F1 4 0 R >> >> >>",
        ),
        format!("<< /Type /Font /Subtype /Type0 /DescendantFonts {descendants} >>"),
    ]);
    let error = over_cap
        .page_font_program(0, "F1")
        .expect_err("over-cap descendants refused");
    assert!(
        matches!(error, Error::TooMany { limit: 4096, .. }),
        "unexpected error: {error}"
    );
}
