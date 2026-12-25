//! The object ceiling applies to the whole `/Prev` / `/XRefStm` chain, not to
//! each section independently. Each section below is valid on its own; only
//! their aggregate is one entry over `DEFAULT_OBJECT_LIMIT`.

use pdf2::{DEFAULT_OBJECT_LIMIT, Document, Error};

fn append_xref_stream(
    out: &mut Vec<u8>,
    number: u32,
    first: u32,
    count: usize,
    size: usize,
    extra_trailer: &str,
) -> usize {
    // Seven zero bytes per row are a valid free entry for /W [1 4 2].
    let rows = vec![0_u8; count * 7];
    let compressed = miniz_oxide::deflate::compress_to_vec_zlib(&rows, 6);
    let offset = out.len();
    // A tab before `obj` keeps the recovery scanner from hiding the normal
    // chain error by rebuilding these synthetic, all-free documents.
    out.extend_from_slice(
        format!(
            "{number} 0\tobj\n<< /Type /XRef /Size {size} /W [1 4 2] /Root 1 0 R \
             /Index [{first} {count}] {extra_trailer} /Filter /FlateDecode /Length {} >>\nstream\n",
            compressed.len()
        )
        .as_bytes(),
    );
    out.extend_from_slice(&compressed);
    out.extend_from_slice(b"\nendstream\nendobj\n");
    offset
}

fn finish(out: &mut Vec<u8>, xref: usize) -> Vec<u8> {
    out.extend_from_slice(format!("startxref\n{xref}\n%%EOF\n").as_bytes());
    std::mem::take(out)
}

fn compressed_prev_chain() -> Vec<u8> {
    let mut out = b"%PDF-2.0\n".to_vec();
    let previous = append_xref_stream(
        &mut out,
        1,
        0,
        DEFAULT_OBJECT_LIMIT,
        DEFAULT_OBJECT_LIMIT,
        "",
    );
    let newest = append_xref_stream(
        &mut out,
        2,
        DEFAULT_OBJECT_LIMIT as u32,
        1,
        DEFAULT_OBJECT_LIMIT + 1,
        &format!("/Prev {previous}"),
    );
    finish(&mut out, newest)
}

fn compressed_hybrid_chain() -> Vec<u8> {
    let mut out = b"%PDF-2.0\n".to_vec();
    let stream = append_xref_stream(
        &mut out,
        1,
        0,
        DEFAULT_OBJECT_LIMIT,
        DEFAULT_OBJECT_LIMIT + 1,
        "",
    );
    let classic = out.len();
    out.extend_from_slice(
        format!(
            "xref\n{} 1\n0000000000 00000 f \n\
             trailer\n<< /Size {} /Root 1 0 R /XRefStm {stream} >>\n",
            DEFAULT_OBJECT_LIMIT,
            DEFAULT_OBJECT_LIMIT + 1
        )
        .as_bytes(),
    );
    finish(&mut out, classic)
}

fn open_error(pdf: Vec<u8>) -> Error {
    assert!(
        pdf.len() < 64 * 1024,
        "compressed PDF is {} bytes",
        pdf.len()
    );
    match Document::open(pdf) {
        Ok(document) => panic!(
            "chain opened with {} aggregate entries",
            document.xref().len()
        ),
        Err(error) => error,
    }
}

fn assert_aggregate_cap(pdf: Vec<u8>) {
    let error = open_error(pdf);
    assert!(
        matches!(
            error,
            Error::TooMany {
                what: "cross-reference entries",
                limit
            } if limit == DEFAULT_OBJECT_LIMIT
        ),
        "{error:?}"
    );
}

#[test]
fn compressed_prev_sections_cannot_exceed_the_aggregate_ceiling() {
    assert_aggregate_cap(compressed_prev_chain());
}

#[test]
fn a_hybrid_xref_stream_cannot_exceed_the_aggregate_ceiling() {
    assert_aggregate_cap(compressed_hybrid_chain());
}
