//! Vertical writing mode (`/WMode 1`, 9.7.4.2): a composite font whose pen
//! advances down the page rather than across it.
//!
//! The fixture is a Type 0 font over the generated TrueType program (the same
//! one `make_fixtures.py` builds: CID 1 is `A`, CID 2 is `B`), drawn twice — once
//! horizontally and once with `/WMode 1`. The proof is the traced glyph boxes:
//! horizontally the second glyph sits one advance to the right; vertically it
//! sits one advance *below* the first, at the same x.

use pdf2::Document;
use pdf2_render::{RenderOptions, render_page_number_traced};

mod common;
use common::FONT_PROGRAM;

/// A one-page PDF drawing the two-byte string `codes` with a Type 0 font whose
/// descendant carries `wmode` (0 horizontal, 1 vertical). Each glyph is 600/1000
/// em horizontally; vertically the default `/DW2 [880 -1000]` advances one em.
fn pdf(wmode: i64, codes: &[u16]) -> Vec<u8> {
    pdf_with_widths(wmode, codes, "[1 [600 600]]")
}

/// The same page with an explicit `/W` array for the CID font.
fn pdf_with_widths(wmode: i64, codes: &[u16], widths: &str) -> Vec<u8> {
    pdf_with_encoding("/Identity-H", wmode, codes, widths)
}

/// The same page with a chosen `/Encoding` name.
fn pdf_with_encoding(encoding: &str, wmode: i64, codes: &[u16], widths: &str) -> Vec<u8> {
    // The string is a run of two-byte codes (Identity-H).
    let mut string = Vec::new();
    for code in codes {
        string.extend_from_slice(&code.to_be_bytes());
    }
    let content = format!("BT /F1 100 Tf 40 160 Td <{}> Tj ET", hex(&string));
    pdf_with_content(&content, encoding, wmode, widths)
}

/// The same page with an explicit content stream and `/Encoding` name.
fn pdf_with_content(content: &str, encoding: &str, wmode: i64, widths: &str) -> Vec<u8> {
    pdf_with_metrics(content, encoding, wmode, widths, "")
}

/// The same page with explicit horizontal and vertical metric arrays.
fn pdf_with_metrics(
    content: &str,
    encoding: &str,
    wmode: i64,
    widths: &str,
    vertical_widths: &str,
) -> Vec<u8> {
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets: std::collections::BTreeMap<usize, usize> = std::collections::BTreeMap::new();
    let mut object = |number: usize, body: &[u8], out: &mut Vec<u8>| {
        offsets.insert(number, out.len());
        out.extend_from_slice(format!("{number} 0 obj\n").as_bytes());
        out.extend_from_slice(body);
        out.extend_from_slice(b"\nendobj\n");
    };
    object(1, b"<< /Type /Catalog /Pages 2 0 R >>", &mut out);
    object(2, b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>", &mut out);
    object(
        3,
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>",
        &mut out,
    );
    object(
        4,
        format!(
            "<< /Length {} >>\nstream\n{}\nendstream",
            content.len(),
            content
        )
        .as_bytes(),
        &mut out,
    );
    // The Type 0 font over a CIDFontType2 descendant carrying /WMode.
    object(
        5,
        format!(
            "<< /Type /Font /Subtype /Type0 /BaseFont /Pdf2Fixture /Encoding {encoding} /DescendantFonts [6 0 R] >>"
        )
        .as_bytes(),
        &mut out,
    );
    // The descendant: /WMode, /CIDToGIDMap /Identity, /DW 1000, /W.
    object(
        6,
        format!(
            "<< /Type /Font /Subtype /CIDFontType2 /BaseFont /Pdf2Fixture /CIDSystemInfo << /Registry (Adobe) /Ordering (Identity) /Supplement 0 >> /FontDescriptor 7 0 R /CIDToGIDMap /Identity /DW 1000 /W {widths}{vertical_widths} /WMode {wmode} >>"
        )
        .as_bytes(),
        &mut out,
    );
    // The font descriptor pointing at the embedded program.
    object(
        7,
        b"<< /Type /FontDescriptor /FontName /Pdf2Fixture /Flags 4 /FontBBox [0 -200 600 750] /ItalicAngle 0 /Ascent 800 /Descent -200 /CapHeight 700 /StemV 80 /MissingWidth 600 /FontFile2 8 0 R >>",
        &mut out,
    );
    // The embedded TrueType program as a stream.
    offsets.insert(8, out.len());
    out.extend_from_slice(b"8 0 obj\n");
    out.extend_from_slice(
        format!(
            "<< /Length1 {} /Length {} >>\nstream\n",
            FONT_PROGRAM.len(),
            FONT_PROGRAM.len()
        )
        .as_bytes(),
    );
    out.extend_from_slice(FONT_PROGRAM);
    out.extend_from_slice(b"\nendstream\nendobj\n");
    // A numeric object 9 that a /W array can reference indirectly.
    offsets.insert(9, out.len());
    out.extend_from_slice(b"9 0 obj\n600\nendobj\n");
    let xref = out.len();
    out.extend_from_slice(b"xref\n0 10\n0000000000 65535 f \n");
    for number in 1..10_usize {
        match offsets.get(&number) {
            Some(offset) => out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes()),
            None => out.extend_from_slice(b"0000000000 00000 f \n"),
        }
    }
    out.extend_from_slice(
        format!("trailer\n<< /Size 10 /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n").as_bytes(),
    );
    out
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn traced(pdf: Vec<u8>) -> pdf2_render::TracedPage {
    let document = Document::open(pdf).expect("open");
    render_page_number_traced(&document, 0, &RenderOptions::default()).expect("render")
}

#[test]
fn a_horizontal_font_advances_across() {
    // CID 1 (A) then CID 2 (B), horizontal: the second glyph is one advance
    // (60 pt) to the right of the first, at the same y.
    let rendered = traced(pdf(0, &[1, 2]));
    assert_eq!(rendered.glyphs.len(), 2, "two glyphs drawn");
    let (a, b) = (&rendered.glyphs[0], &rendered.glyphs[1]);
    assert!(
        (b.x - a.x - 60.0).abs() < 0.5,
        "horizontal: B is 60 pt right of A: {:?}",
        (a.x, b.x)
    );
    assert!(
        (b.y - a.y).abs() < 0.5,
        "horizontal: same baseline: {:?}",
        (a.y, b.y)
    );
}

#[test]
fn a_hostile_width_range_is_bounded_and_valid_widths_still_resolve() {
    // `/W` names a range from CID 100 to 4294967294 (billions of CIDs). Before
    // the range was stored compactly, this expanded to a `Vec<f64>` of ~34 GB
    // during font loading. CIDs 1 and 2 still resolve to the 600/1000 em list
    // widths, so the second glyph is 60 pt to the right of the first.
    let rendered = traced(pdf_with_widths(
        0,
        &[1, 2],
        "[1 [600 600] 100 4294967294 500]",
    ));
    assert_eq!(rendered.glyphs.len(), 2, "two glyphs drawn");
    let (a, b) = (&rendered.glyphs[0], &rendered.glyphs[1]);
    assert!(
        (b.x - a.x - 60.0).abs() < 0.5,
        "valid widths resolve despite the hostile range: {:?}",
        (a.x, b.x)
    );
}

#[test]
fn a_constant_range_width_covers_reachable_cids_without_expanding() {
    // A range over the whole two-byte CID space: only 0..=0xFFFF can ever be
    // looked up, so the range stays one width and CIDs 1 and 2 advance by the
    // 500/1000 em value (50 pt at 100 pt).
    let rendered = traced(pdf_with_widths(0, &[1, 2], "[0 4294967294 500]"));
    assert_eq!(rendered.glyphs.len(), 2, "two glyphs drawn");
    let (a, b) = (&rendered.glyphs[0], &rendered.glyphs[1]);
    assert!(
        (b.x - a.x - 50.0).abs() < 0.5,
        "the constant range covers CID 1 and 2: {:?}",
        (a.x, b.x)
    );
}

#[test]
fn a_vertical_font_advances_down() {
    // The same codes with /WMode 1: the second glyph is the `/DW2` default
    // `[880 -1000]` advance (100 pt) *below* the first, not `/W`'s 600.
    let rendered = traced(pdf(1, &[1, 2]));
    assert_eq!(rendered.glyphs.len(), 2, "two glyphs drawn");
    let (a, b) = (&rendered.glyphs[0], &rendered.glyphs[1]);
    assert!(
        (b.x - a.x).abs() < 0.5,
        "vertical: same x: {:?}",
        (a.x, b.x)
    );
    assert!(
        (a.y - b.y - 100.0).abs() < 0.5,
        "vertical: B is one /DW2 em (100 pt) below A: {:?}",
        (a.y, b.y)
    );
}

#[test]
fn a_vertical_glyph_advance_follows_a_sheared_text_matrix_axis() {
    // The vertical advance is down the text matrix's second column (`c`/`d`),
    // not along its horizontal axis. Under `Tm 4 0 0 1` a 100-unit vertical
    // advance is still 100 pixels downward, while `GlyphBox.advance` used to
    // report 400 by applying `(advance, 0)` through the matrix.
    let rendered = traced(pdf_with_content(
        "BT /F1 100 Tf 4 0 0 1 40 160 Tm <00010002> Tj ET",
        "/Identity-H",
        1,
        "[1 [600 600]]",
    ));
    assert_eq!(rendered.glyphs.len(), 2, "two glyphs drawn");
    let (a, b) = (&rendered.glyphs[0], &rendered.glyphs[1]);
    assert!(
        (a.advance - 100.0).abs() < 0.01,
        "vertical advance ignores the horizontal scale: {:?}",
        a.advance
    );
    assert!(
        (b.x - a.x).abs() < 0.5,
        "vertical: same x under anisotropic Tm: {:?}",
        (a.x, b.x)
    );
    assert!(
        (a.y - b.y - 100.0).abs() < 0.5,
        "vertical: B is one /DW2 em below A: {:?}",
        (a.y, b.y)
    );
}

#[test]
fn identity_v_encoding_advances_down_without_descendant_wmode() {
    // /Identity-V is itself the vertical CMap (9.7.5.2, Table 116), so a font
    // whose descendant omits /WMode 1 still writes down the column.
    let rendered = traced(pdf_with_encoding(
        "/Identity-V",
        0,
        &[1, 2],
        "[1 [600 600]]",
    ));
    assert_eq!(rendered.glyphs.len(), 2, "two glyphs drawn");
    let (a, b) = (&rendered.glyphs[0], &rendered.glyphs[1]);
    assert!(
        (b.x - a.x).abs() < 0.5,
        "Identity-V: same x: {:?}",
        (a.x, b.x)
    );
    assert!(
        (a.y - b.y - 100.0).abs() < 0.5,
        "Identity-V: B is the /DW2 em (100 pt) below A: {:?}",
        (a.y, b.y)
    );
}

#[test]
fn horizontal_scaling_does_not_change_a_vertical_advance() {
    // `Tz` scales horizontal advances only (9.4.4); a vertical font still moves
    // one /DW2 em (100 pt at 100 pt) down the column when `Tz` is 50.
    let document = Document::open(pdf_with_content(
        "BT 50 Tz /F1 100 Tf 40 160 Td <00010002> Tj ET",
        "/Identity-H",
        1,
        "[1 [600 600]]",
    ))
    .expect("open");
    let rendered = pdf2_render::render_page_number_traced(&document, 0, &RenderOptions::default())
        .expect("render");
    assert_eq!(rendered.glyphs.len(), 2, "two glyphs drawn");
    let (a, b) = (&rendered.glyphs[0], &rendered.glyphs[1]);
    assert!(
        (b.x - a.x).abs() < 0.5,
        "vertical: same x under Tz 50: {:?}",
        (a.x, b.x)
    );
    assert!(
        (a.y - b.y - 100.0).abs() < 0.5,
        "vertical: B is one /DW2 em below A regardless of Tz: {:?}",
        (a.y, b.y)
    );
}

#[test]
fn a_vertical_tj_adjustment_moves_along_the_column() {
    // `[<0001> -500 <0002>] TJ`: A advances 50 pt down (DW2 -1000 at 50 pt),
    // then -500 moves 25 pt back up the column (9.4.4: ty = -Tj/1000 * Tfs,
    // not scaled by Tz), so B sits 25 pt below A at the same x.
    let document = Document::open(pdf_with_content(
        "BT /F1 50 Tf 40 160 Td [<0001> -500 <0002>] TJ ET",
        "/Identity-H",
        1,
        "[1 [600 600]]",
    ))
    .expect("open");
    let rendered = pdf2_render::render_page_number_traced(&document, 0, &RenderOptions::default())
        .expect("render");
    assert_eq!(rendered.glyphs.len(), 2, "two glyphs drawn");
    let (a, b) = (&rendered.glyphs[0], &rendered.glyphs[1]);
    assert!(
        (b.x - a.x).abs() < 0.5,
        "vertical TJ adjustment stays on the column: {:?}",
        (a.x, b.x)
    );
    assert!(
        (a.y - b.y - 25.0).abs() < 0.5,
        "B sits 25 pt below A after the adjustment: {:?}",
        (a.y, b.y)
    );
}

#[test]
fn indirect_w_widths_in_an_array_advance_the_pen() {
    // /W [1 [9 0 R 9 0 R]] names each width indirectly; both entries resolve
    // to 600/1000 em, so B sits one 60 pt advance right of A.
    let rendered = traced(pdf_with_encoding(
        "/Identity-H",
        0,
        &[1, 2],
        "[1 [9 0 R 9 0 R]]",
    ));
    assert_eq!(rendered.glyphs.len(), 2, "two glyphs drawn");
    let (a, b) = (&rendered.glyphs[0], &rendered.glyphs[1]);
    assert!(
        (b.x - a.x - 60.0).abs() < 0.5,
        "indirect /W entries: B is 60 pt right of A: {:?}",
        (a.x, b.x)
    );
}

#[test]
fn a_non_identity_cmap_name_is_reported_not_drawn_as_identity() {
    // Only /Identity-H and /Identity-V are the identity CMaps; another name
    // must not silently decode as two-byte identity.
    let document = Document::open(pdf_with_encoding(
        "/Identity-X",
        0,
        &[1, 2],
        "[1 [600 600]]",
    ))
    .expect("open");
    let page =
        pdf2_render::render_page_number(&document, 0, &RenderOptions::default()).expect("render");
    assert!(
        page.report.to_string().contains("font:Type0-cmap"),
        "unknown CMap name is reported: {}",
        page.report
    );
}

/// A Type 0 font with a single-byte embedded vertical CMap, so code 32 is a
/// one-byte code and both `Tc` and `Tw` apply (`9.3.2`, `9.3.3`).
fn pdf_with_vertical_cmap(content: &str) -> Vec<u8> {
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets: std::collections::BTreeMap<usize, usize> = std::collections::BTreeMap::new();
    let mut object = |number: usize, body: &[u8], out: &mut Vec<u8>| {
        offsets.insert(number, out.len());
        out.extend_from_slice(format!("{number} 0 obj\n").as_bytes());
        out.extend_from_slice(body);
        out.extend_from_slice(b"\nendobj\n");
    };
    object(1, b"<< /Type /Catalog /Pages 2 0 R >>", &mut out);
    object(2, b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>", &mut out);
    object(
        3,
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 400] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>",
        &mut out,
    );
    object(
        4,
        format!(
            "<< /Length {} >>\nstream\n{content}\nendstream",
            content.len()
        )
        .as_bytes(),
        &mut out,
    );
    object(
        5,
        b"<< /Type /Font /Subtype /Type0 /BaseFont /Pdf2Fixture /Encoding 9 0 R /DescendantFonts [6 0 R] >>",
        &mut out,
    );
    object(
        6,
        b"<< /Type /Font /Subtype /CIDFontType2 /BaseFont /Pdf2Fixture /CIDSystemInfo << /Registry (Adobe) /Ordering (Identity) /Supplement 0 >> /FontDescriptor 7 0 R /CIDToGIDMap /Identity /DW 1000 /DW2 [880 -1000] /WMode 1 >>",
        &mut out,
    );
    object(
        7,
        b"<< /Type /FontDescriptor /FontName /Pdf2Fixture /Flags 4 /FontBBox [0 -200 600 750] /ItalicAngle 0 /Ascent 800 /Descent -200 /CapHeight 700 /StemV 80 /MissingWidth 600 /FontFile2 8 0 R >>",
        &mut out,
    );
    offsets.insert(8, out.len());
    out.extend_from_slice(
        format!(
            "8 0 obj\n<< /Length1 {} /Length {} >>\nstream\n",
            FONT_PROGRAM.len(),
            FONT_PROGRAM.len()
        )
        .as_bytes(),
    );
    out.extend_from_slice(FONT_PROGRAM);
    out.extend_from_slice(b"\nendstream\nendobj\n");
    let cmap = "\
/CIDInit /ProcSet findresource begin\n12 dict begin\nbegincmap\n\
/WMode 1 def\n1 begincodespacerange\n<00> <FF>\nendcodespacerange\n\
3 begincidchar\n<41> 1\n<20> 2\n<42> 1\nendcidchar\n\
endcmap\nend\nend\n";
    offsets.insert(9, out.len());
    out.extend_from_slice(
        format!(
            "9 0 obj\n<< /Length {} >>\nstream\n{}\nendstream\nendobj\n",
            cmap.len(),
            cmap
        )
        .as_bytes(),
    );
    let xref = out.len();
    out.extend_from_slice(b"xref\n0 10\n0000000000 65535 f \n");
    for number in 1..10_usize {
        match offsets.get(&number) {
            Some(offset) => out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes()),
            None => out.extend_from_slice(b"0000000000 00000 f \n"),
        }
    }
    out.extend_from_slice(
        format!("trailer\n<< /Size 10 /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n").as_bytes(),
    );
    out
}

#[test]
fn vertical_character_and_word_spacing_follow_the_text_direction() {
    // 9.3.2/9.3.3: in vertical writing a positive Tc or Tw is added to the
    // negative vertical displacement, so it moves glyphs closer together.
    // At 100 pt: A advances 100 - 20 = 80 pt, the code-32 space advances
    // 100 - 20 - 30 = 50 pt, then B.
    let document = Document::open(pdf_with_vertical_cmap(
        "BT /F1 100 Tf 40 380 Td 20 Tc 30 Tw (A B) Tj ET",
    ))
    .expect("open");
    let rendered = pdf2_render::render_page_number_traced(&document, 0, &RenderOptions::default())
        .expect("render");
    assert_eq!(rendered.glyphs.len(), 3, "three glyphs drawn");
    let (a, space, b) = (
        &rendered.glyphs[0],
        &rendered.glyphs[1],
        &rendered.glyphs[2],
    );
    assert!(
        (a.y - space.y - 80.0).abs() < 0.5,
        "Tc 20 shortens the 100 pt advance to 80: {:?}",
        (a.y, space.y)
    );
    assert!(
        (space.y - b.y - 50.0).abs() < 0.5,
        "Tw 30 shortens the space advance to 50: {:?}",
        (space.y, b.y)
    );
}

#[test]
fn unsorted_w_runs_are_indexed_by_cid() {
    let rendered = traced(pdf_with_widths(0, &[1, 2, 1], "[2 [700] 1 [300]]"));
    assert_eq!(rendered.glyphs.len(), 3);
    let (a, b, c) = (
        &rendered.glyphs[0],
        &rendered.glyphs[1],
        &rendered.glyphs[2],
    );
    assert!(
        (b.x - a.x - 30.0).abs() < 0.5,
        "CID 1 uses 300: {a:?} {b:?}"
    );
    assert!(
        (c.x - b.x - 70.0).abs() < 0.5,
        "CID 2 uses 700: {b:?} {c:?}"
    );
}

#[test]
fn unsorted_w2_runs_are_indexed_by_cid() {
    let document = Document::open(pdf_with_metrics(
        "BT /F1 100 Tf 40 160 Td <000100020001> Tj ET",
        "/Identity-H",
        1,
        "[1 [600]]",
        " /W2 [2 2 -700 0 880 1 1 -900 0 880]",
    ))
    .expect("open");
    let rendered = pdf2_render::render_page_number_traced(&document, 0, &RenderOptions::default())
        .expect("render");
    assert_eq!(rendered.glyphs.len(), 3);
    let (a, b, c) = (
        &rendered.glyphs[0],
        &rendered.glyphs[1],
        &rendered.glyphs[2],
    );
    assert!(
        (a.y - b.y - 90.0).abs() < 0.5,
        "CID 1 uses -900: {a:?} {b:?}"
    );
    assert!(
        (b.y - c.y - 70.0).abs() < 0.5,
        "CID 2 uses -700: {b:?} {c:?}"
    );
    assert!((a.x - b.x).abs() < 0.5 && (b.x - c.x).abs() < 0.5);
}
