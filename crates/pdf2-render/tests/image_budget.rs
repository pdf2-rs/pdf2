//! Whole-image decodes must be measured against the document's decoded-byte
//! budget before their output raster is allocated.

use pdf2::{Document, Error, ObjectId};
use pdf2_render::{Image, RenderOptions, render_page_number};
use std::assert_matches;
use std::path::Path;

fn pdf_with_image(width: u32, height: u32, extra: &str, data: &[u8]) -> Vec<u8> {
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets: Vec<(usize, usize)> = Vec::new();
    let mut object = |number: usize, body: &[u8], out: &mut Vec<u8>| {
        offsets.push((number, out.len()));
        out.extend_from_slice(format!("{number} 0 obj\n").as_bytes());
        out.extend_from_slice(body);
        out.extend_from_slice(b"\nendobj\n");
    };
    object(1, b"<< /Type /Catalog /Pages 2 0 R >>", &mut out);
    object(2, b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>", &mut out);
    object(
        3,
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Resources << /XObject << /Im1 4 0 R >> >> >>",
        &mut out,
    );
    let mut body = format!(
        "<< /Type /XObject /Subtype /Image /Width {width} /Height {height} {extra} /Length {} >>\nstream\n",
        data.len()
    )
    .into_bytes();
    body.extend_from_slice(data);
    body.extend_from_slice(b"\nendstream");
    object(4, &body, &mut out);
    let xref = out.len();
    out.extend_from_slice(
        format!("xref\n0 {}\n0000000000 65535 f \n", offsets.len() + 1).as_bytes(),
    );
    for (_, offset) in &offsets {
        out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
            offsets.len() + 1
        )
        .as_bytes(),
    );
    out
}

#[test]
fn a_whole_image_output_raster_is_budgeted_before_decoding() {
    // 1024×1024 one-bit gray is 1 MiB of declared samples — exactly a 1 MiB
    // budget — so the early sample-count check passes. Widening gives 1 MiB of
    // samples and the RGB raster another 3 MiB. The payload is invalid Flate:
    // getting Limit (not Malformed) proves the refusal precedes decoding.
    let bytes = pdf_with_image(
        1024,
        1024,
        "/ColorSpace /DeviceGray /BitsPerComponent 1 /Filter /FlateDecode",
        b"not deflate at all",
    );
    let document = Document::open(bytes).expect("open");
    document.set_decoded_limit(1 << 20);
    let stream = document.stream(ObjectId::new(4, 0)).expect("stream");
    let error = Image::from_stream(&document, &stream, Some(ObjectId::new(4, 0)))
        .expect_err("over-budget output raster");
    assert_matches!(error, Error::Limit { limit, .. } if limit == 1 << 20, "{error}");
    assert!(error.to_string().contains("decoded pixels"), "{error}");
}

#[cfg(feature = "dct")]
#[test]
fn a_dct_output_raster_is_budgeted_before_decoding() {
    // The 16×16 CMYK JPEG declares 1024 sample bytes and produces 1024 sample
    // bytes plus a 768-byte RGB raster. A 1536-byte budget admits the declared
    // samples alone, so the refusal must come from the output-raster budget
    // before the decoder runs.
    let bytes = std::fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/cmyk-jpeg.pdf"),
    )
    .expect("fixture");
    let document = Document::open(bytes).expect("open");
    document.set_decoded_limit(1536);
    let stream = document.stream(ObjectId::new(5, 0)).expect("stream");
    let error = Image::from_stream(&document, &stream, Some(ObjectId::new(5, 0)))
        .expect_err("over-budget DCT raster");
    assert_matches!(error, Error::Limit { limit, .. } if limit == 1536, "{error}");
    assert!(error.to_string().contains("decoded pixels"), "{error}");
}

#[test]
fn a_whole_image_under_budget_still_renders() {
    let bytes = pdf_with_image(
        16,
        16,
        "/ColorSpace /DeviceGray /BitsPerComponent 1",
        &[0u8; 16 * 16 / 8],
    );
    let document = Document::open(bytes).expect("open");
    let rendered = render_page_number(&document, 0, &RenderOptions::default()).expect("render");
    assert!(!rendered.canvas.is_blank() || rendered.canvas.pixel(0, 0).is_some());
}
