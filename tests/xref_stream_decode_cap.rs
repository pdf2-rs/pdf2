//! A cross-reference stream may not inflate past the rows `/Index` declares.
//!
//! Without the bound a tiny Flate payload in `/Type /XRef` expanded to the
//! whole 256 MiB decode budget during `Document::open`, before the first entry
//! was examined.

use pdf2::{Document, Error, XrefEntry};
use std::assert_matches;

fn deflate(data: &[u8]) -> Vec<u8> {
    miniz_oxide::deflate::compress_to_vec_zlib(data, 6)
}

/// A one-entry xref stream at offset 9. The object header uses a tab before
/// `obj`, so the rebuild scanner's `" obj"` search cannot recover the document
/// and hide an error from the normal xref path.
fn pdf_with_xref_stream(decoded: &[u8], entries: u32) -> Vec<u8> {
    let compressed = deflate(decoded);
    let mut out = b"%PDF-2.0\n".to_vec();
    let xref_offset = out.len();
    out.extend_from_slice(
        format!(
            "1 0\tobj\n<< /Type /XRef /Size {entries} /W [1 2 1] /Root 1 0 R \
             /Filter /FlateDecode /Length {} >>\nstream\n",
            compressed.len()
        )
        .as_bytes(),
    );
    out.extend_from_slice(&compressed);
    out.extend_from_slice(b"\nendstream\nendobj\n");
    out.extend_from_slice(format!("startxref\n{xref_offset}\n%%EOF\n").as_bytes());
    out
}

#[test]
fn a_compressed_xref_stream_decodes_and_opens() {
    // Four bytes for one /W [1 2 1] entry: type 0 (free), generation 0.
    // Compressed zlib is larger than the four decoded bytes, which must remain
    // acceptable: the payload's own length is part of the budget.
    let pdf = pdf_with_xref_stream(&[0, 0, 0, 0], 1);
    let document = Document::open(pdf).expect("small compressed xref stream opens");
    assert_eq!(
        document.xref().get(&0),
        Some(&XrefEntry::Free { generation: 0 })
    );
}

#[test]
fn an_xref_stream_inflating_past_its_declared_rows_is_refused() {
    // 1 MiB of zero bytes compresses to about a kilobyte. The first four bytes
    // are a valid entry row; everything after it is padding the decoder has no
    // reason to materialise for a /Size 1 table.
    let mut decoded = vec![0_u8; 1 << 20];
    decoded[..4].copy_from_slice(&[0, 0, 0, 0]);
    let pdf = pdf_with_xref_stream(&decoded, 1);
    assert!(
        pdf.len() < 16 * 1024,
        "the crafted file is small: {}",
        pdf.len()
    );
    let started = std::time::Instant::now();
    let error = Document::open(pdf).expect_err("oversized xref stream is refused");
    assert_matches!(
        error,
        Error::Limit { what: "a Flate stream", limit } if limit < 1 << 20,
        "{error}"
    );
    assert!(
        started.elapsed().as_secs_f64() < 1.0,
        "refused without decoding the padding: {:?}",
        started.elapsed()
    );
}
