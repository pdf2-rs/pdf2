//! Type0 extraction recovered from CID orderings and embedded font programs.

use std::path::{Path, PathBuf};

use pdf2::{Document, Error};

fn repo(relative: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(relative)
}

fn open(relative: &str) -> Document {
    let bytes = std::fs::read(repo(relative)).expect("read fixture");
    Document::open(bytes).expect("open fixture")
}

#[cfg(any(feature = "gbk-core", feature = "cns", feature = "korean"))]
fn ordering_document(ordering: &str, cid: u16) -> Document {
    let content = format!("BT /F1 12 Tf 10 50 Td <{cid:04X}> Tj ET");
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>".to_string(),
        format!("<< /Length {} >>\nstream\n{content}\nendstream", content.len()),
        "<< /Type /Font /Subtype /Type0 /BaseFont /X /Encoding /Identity-H /DescendantFonts [6 0 R] >>".to_string(),
        format!("<< /Type /Font /Subtype /CIDFontType2 /BaseFont /X /CIDSystemInfo << /Registry (Adobe) /Ordering ({ordering}) /Supplement 0 >> /DW 1000 >>"),
    ];
    let mut pdf = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(pdf.len());
        pdf.extend_from_slice(format!("{} 0 obj\n{body}\nendobj\n", index + 1).as_bytes());
    }
    let xref = pdf.len();
    pdf.extend_from_slice(
        format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).as_bytes(),
    );
    for offset in offsets {
        pdf.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    pdf.extend_from_slice(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
            objects.len() + 1
        )
        .as_bytes(),
    );
    Document::open(pdf).expect("ordering document opens")
}

fn close(actual: f64, expected: f64, what: &str) {
    assert!(
        (actual - expected).abs() < 0.01,
        "{what}: got {actual}, expected {expected}"
    );
}

#[test]
fn identity_h_recovers_cmap_text_and_honours_cid_to_gid_streams() {
    let document = open("tests/fixtures/calibration.pdf");
    // Page 10 uses CID → GID identity and draws A B A. Page 11's stream swaps
    // glyphs 1 and 2, so the same CIDs must extract as B A B, not as their CIDs.
    for (page_index, expected) in [(9, "ABA"), (10, "BAB")] {
        let page = document.page(page_index).expect("page");
        assert_eq!(document.extract_text(&page).expect("text"), expected);
        let spans = document.spans(&page).expect("spans");
        assert_eq!(spans.len(), 1);
        let bounds = spans[0].bounds;
        // Three 600/1000-em advances at 40 pt are 24 pt each.
        close(bounds.x0, 20.0, "span x0");
        close(bounds.x1, 92.0, "span x1");
        close(bounds.y0, 150.0, "span y0");
        close(bounds.y1, 190.0, "span y1");
    }
}

#[test]
fn identity_v_recovers_text_and_uses_w2_and_dw2_advances() {
    let document = open("tests/fixtures/vertical-w2.pdf");
    let page = document.page(0).expect("page");
    assert_eq!(document.extract_text(&page).expect("text"), "ABA");
    let spans = document.spans(&page).expect("spans");
    assert_eq!(spans.len(), 1);
    let bounds = spans[0].bounds;
    // At 100 pt: A takes DW2 -1200, B takes W2 -1500, then A takes -1200.
    close(bounds.x0, -10.0, "column x0");
    close(bounds.x1, 90.0, "column x1");
    close(bounds.y0, -30.0, "column y0");
    close(bounds.y1, 360.0, "column y1");

    let matches = document.search_matches("B").expect("matches");
    let hit = &matches[0].matches[0];
    close(hit.bounds.y0, 90.0, "B y0");
    close(hit.bounds.y1, 240.0, "B y1");
}

#[test]
fn embedded_cmap_uses_its_cids_with_the_embedded_program() {
    let document = open("tests/fixtures/composite-word-spacing.pdf");
    let page = document.page(0).expect("page");
    assert_eq!(document.extract_text(&page).expect("text"), "BAA\nBBA");
}

#[test]
fn adobe_ordering_recovers_cids_without_a_font_cmap_or_post_table() {
    // Committed Tier A evidence: this font has neither a cmap nor a post table.
    // Its Adobe-Japan1 CIDSystemInfo and the shipped UniJIS-UCS2-H inverse map
    // recover the text; the separate space show operation leaves a trailing space.
    let document = open("corpus/tier-a/arial_unicode_en_cidfont.pdf");
    let page = document.page(0).expect("page");
    assert_eq!(
        document.extract_text(&page).expect("text"),
        "This is an Arial Unicode PDF \nfrom OpenOffice."
    );
}

#[cfg(feature = "gbk-core")]
#[test]
fn gb1_ordering_uses_the_generated_inverse_unicode_cmap() {
    let document = ordering_document("GB1", 940);
    let page = document.page(0).expect("page");
    assert_eq!(document.extract_text(&page).expect("text"), "啊");
}

#[cfg(feature = "cns")]
#[test]
fn cns1_ordering_uses_the_generated_inverse_unicode_cmap() {
    let document = ordering_document("CNS1", 661);
    let page = document.page(0).expect("page");
    assert_eq!(document.extract_text(&page).expect("text"), "中");
}

#[cfg(feature = "korean")]
#[test]
fn korea1_ordering_uses_the_generated_inverse_unicode_cmap() {
    let document = ordering_document("Korea1", 3296);
    let page = document.page(0).expect("page");
    assert_eq!(document.extract_text(&page).expect("text"), "한");
}

#[test]
fn no_recoverable_mapping_keeps_the_named_unsupported_error() {
    let document = open("tests/fixtures/calibration.pdf");
    let page = document.page(7).expect("page");
    let error = document
        .extract_text(&page)
        .expect_err("no ToUnicode, ordering map, or font program");
    match error {
        Error::Unsupported { what } => {
            assert_eq!(what, "composite (Type0) fonts without a /ToUnicode map")
        }
        other => panic!("wrong error: {other}"),
    }
}
