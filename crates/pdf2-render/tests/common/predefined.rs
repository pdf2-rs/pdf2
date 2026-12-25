//! Generated Type 0 pages for predefined-CMap rendering tests.

use pdf2::Document;
use pdf2_render::{RenderOptions, TracedPage, render_page_number_traced};

use super::FONT_PROGRAM;

/// Prove a horizontal predefined encoding against Identity-H over the same CIDs.
#[allow(dead_code)] // Each integration-test crate uses one direction of the oracle.
pub fn assert_horizontal(
    encoding: &str,
    content: &str,
    identity_content: &str,
    entries: &str,
    cid_to_gid: &[(u32, u16)],
    first_advance: f64,
) {
    let actual = render(pdf(encoding, content, entries, cid_to_gid));
    let expected = render(pdf("/Identity-H", identity_content, entries, cid_to_gid));
    assert_eq!(
        actual.page.report.to_string(),
        "all operators supported",
        "encoding: {encoding}"
    );
    assert!(
        actual
            .page
            .canvas
            .pixels()
            .as_chunks::<4>()
            .0
            .iter()
            .any(|pixel| *pixel != [255, 255, 255, 255]),
        "{encoding}: the mapped glyph outlines paint ink"
    );
    assert_eq!(
        actual.page.canvas.pixels(),
        expected.page.canvas.pixels(),
        "encoding: {encoding}"
    );
    assert_eq!(actual.glyphs, expected.glyphs, "encoding: {encoding}");
    assert_eq!(actual.glyphs.len(), 2, "encoding: {encoding}");
    let (a, b) = (&actual.glyphs[0], &actual.glyphs[1]);
    assert!(
        (b.x - a.x - first_advance).abs() < 0.5,
        "{encoding}: first CID advance: {a:?} {b:?}"
    );
    assert!(
        (b.y - a.y).abs() < 0.5,
        "{encoding}: horizontal baseline: {a:?} {b:?}"
    );
}

/// Prove a vertical predefined alias against Identity-V over the same CIDs.
#[allow(dead_code)] // Each integration-test crate uses one direction of the oracle.
pub fn assert_vertical(
    encoding: &str,
    content: &str,
    identity_content: &str,
    entries: &str,
    cid_to_gid: &[(u32, u16)],
    first_advance: f64,
) {
    let actual = render(pdf(encoding, content, entries, cid_to_gid));
    let expected = render(pdf("/Identity-V", identity_content, entries, cid_to_gid));
    assert_eq!(actual.page.report.to_string(), "all operators supported");
    assert_eq!(actual.page.canvas.pixels(), expected.page.canvas.pixels());
    assert_eq!(actual.glyphs, expected.glyphs);
    assert_eq!(actual.glyphs.len(), 2);
    let (a, b) = (&actual.glyphs[0], &actual.glyphs[1]);
    assert!((b.x - a.x).abs() < 0.5, "vertical column: {a:?} {b:?}");
    assert!(
        (a.y - b.y - first_advance).abs() < 0.5,
        "first CID vertical advance: {a:?} {b:?}"
    );
}

fn render(bytes: Vec<u8>) -> TracedPage {
    let document = Document::open(bytes).expect("open");
    render_page_number_traced(&document, 0, &RenderOptions::default()).expect("render")
}

/// Build a one-page font fixture with an explicit CID → GID stream.
///
/// `entries` is appended to the descendant dictionary, so each test states the
/// exact `/W`, `/DW`, `/W2`, `/DW2` and `/WMode` metrics it intends to prove.
pub fn pdf(encoding: &str, content: &str, entries: &str, cid_to_gid: &[(u32, u16)]) -> Vec<u8> {
    let stream = |dict: String, data: &[u8]| {
        let mut out = format!("{dict}\nstream\n").into_bytes();
        out.extend_from_slice(data);
        out.extend_from_slice(b"\nendstream");
        out
    };
    let max_cid = cid_to_gid.iter().map(|(cid, _)| *cid).max().unwrap_or(0);
    let mut gids = vec![0_u8; (max_cid as usize + 1) * 2];
    for (cid, gid) in cid_to_gid {
        let at = *cid as usize * 2;
        gids[at..at + 2].copy_from_slice(&gid.to_be_bytes());
    }
    let objects: Vec<(u32, Vec<u8>)> = vec![
        (1, b"<< /Type /Catalog /Pages 2 0 R >>".to_vec()),
        (2, b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec()),
        (
            3,
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] /Contents 4 0 R \
              /Resources << /Font << /F1 5 0 R >> >> >>"
                .to_vec(),
        ),
        (
            4,
            stream(
                format!("<< /Length {} >>", content.len()),
                content.as_bytes(),
            ),
        ),
        (
            5,
            format!(
                "<< /Type /Font /Subtype /Type0 /BaseFont /Pdf2Fixture /Encoding {encoding} \
                 /DescendantFonts [6 0 R] >>"
            )
            .into_bytes(),
        ),
        (
            6,
            format!(
                "<< /Type /Font /Subtype /CIDFontType2 /BaseFont /Pdf2Fixture \
                 /CIDSystemInfo << /Registry (Adobe) /Ordering (Identity) /Supplement 0 >> \
                 /FontDescriptor 7 0 R /CIDToGIDMap 9 0 R {entries} >>"
            )
            .into_bytes(),
        ),
        (
            7,
            b"<< /Type /FontDescriptor /FontName /Pdf2Fixture /Flags 4 \
              /FontBBox [0 -200 600 750] /ItalicAngle 0 /Ascent 800 /Descent -200 \
              /CapHeight 700 /StemV 80 /MissingWidth 600 /FontFile2 8 0 R >>"
                .to_vec(),
        ),
        (
            8,
            stream(
                format!(
                    "<< /Length1 {} /Length {} >>",
                    FONT_PROGRAM.len(),
                    FONT_PROGRAM.len()
                ),
                FONT_PROGRAM,
            ),
        ),
        (9, stream(format!("<< /Length {} >>", gids.len()), &gids)),
    ];
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::new();
    for (number, body) in &objects {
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
    let size = objects.len() + 1;
    out.extend_from_slice(format!("trailer\n<< /Size {size} /Root 1 0 R >>\n").as_bytes());
    out.extend_from_slice(format!("startxref\n{xref}\n%%EOF\n").as_bytes());
    out
}
