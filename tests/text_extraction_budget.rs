//! A compressed content stream within the decode budget can still amplify
//! into far more extracted text than it carries.

use pdf2::{Document, Error};
use std::assert_matches;

/// A one-page PDF with `content` as a Flate-compressed content stream.
fn pdf_with_flate_content(content: &[u8]) -> Vec<u8> {
    let compressed = miniz_oxide::deflate::compress_to_vec_zlib(content, 1);
    let objects = [
        (1, b"<< /Type /Catalog /Pages 2 0 R >>".to_vec()),
        (2, b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec()),
        (
            3,
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Contents 4 0 R \
              /Resources << /Font << /F1 5 0 R >> >> >>"
                .to_vec(),
        ),
        (4, {
            let mut body = format!(
                "<< /Length {} /Filter /FlateDecode >>\nstream\n",
                compressed.len()
            )
            .into_bytes();
            body.extend_from_slice(&compressed);
            body.extend_from_slice(b"\nendstream");
            body
        }),
        (
            5,
            b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_vec(),
        ),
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
    for (number, offset) in &offsets {
        out.extend_from_slice(format!("{number} 1\n{offset:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(
        format!("trailer\n<< /Size 6 /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n").as_bytes(),
    );
    out
}

#[test]
fn a_long_flate_tj_string_is_refused_by_extract_and_search() {
    // The content stream compresses to a few kilobytes but shows 9 MiB of `a`
    // through one `Tj`: more than the 8 MiB per-page text budget.
    let mut content = b"BT /F1 12 Tf 10 50 Td (".to_vec();
    content.resize(content.len() + (9 << 20), b'a');
    content.extend_from_slice(b") Tj ET");
    let bytes = pdf_with_flate_content(&content);
    assert!(
        bytes.len() < 64 * 1024,
        "the compressed file stays small: {} bytes",
        bytes.len()
    );
    let document = Document::open(&bytes[..]).expect("opens");
    let page = document.page(0).expect("page");
    let started = std::time::Instant::now();
    let error = document
        .extract_text(&page)
        .expect_err("long Tj string is refused");
    assert_matches!(
        error,
        Error::TooMany { limit, .. } if limit == 8 << 20,
        "{error:?}"
    );
    assert!(error.to_string().contains("8388608"), "{error}");
    for error in [
        document.search("a").expect_err("search is refused"),
        document
            .search_matches("a")
            .expect_err("search_matches is refused"),
    ] {
        assert_matches!(
            error,
            Error::TooMany { limit, .. } if limit == 8 << 20,
            "{error:?}"
        );
    }
    assert!(
        started.elapsed().as_secs_f64() < 5.0,
        "refused in bounded time: {:?}",
        started.elapsed()
    );
}

#[test]
fn normal_fixture_text_is_unchanged() {
    let bytes = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/text.pdf"
    ))
    .expect("read text.pdf");
    let document = Document::open(&bytes[..]).expect("opens");
    let page = document.page(0).expect("page");
    assert_eq!(
        document.extract_text(&page).expect("text"),
        "Hello, PDF 2.0\nSecond line\nspaced out\nfourth line\n\u{2022} dot\ncaf\u{e9} ok"
    );
}
