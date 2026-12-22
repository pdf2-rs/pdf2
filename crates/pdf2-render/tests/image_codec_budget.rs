//! Codec-decoded images (`/DCTDecode`, `/JPXDecode`, `/JBIG2Decode`) must be
//! charged for their sample buffer plus the RGB output raster before decoding.

use pdf2::{Document, Error, ObjectId};
use std::assert_matches;
use std::path::{Path, PathBuf};

fn read(relative: &str) -> Vec<u8> {
    let path: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR")).join(relative);
    std::fs::read(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

fn image_with_filter(document: &Document, filter: &[u8]) -> ObjectId {
    for number in 1..=512u32 {
        let Ok(object) = document.get_object_by_number(number) else {
            continue;
        };
        if let Some(stream) = object.as_stream()
            && stream
                .dict()
                .get(b"Filter")
                .and_then(|value| value.as_name())
                .is_some_and(|name| name == filter)
        {
            return ObjectId::new(number, 0);
        }
    }
    panic!("no /{} image found", String::from_utf8_lossy(filter));
}

#[cfg(feature = "dct")]
#[test]
fn a_dct_output_raster_is_budgeted_before_decoding() {
    // 16×16 CMYK JPEG: 1024 decoded sample bytes pass a 1024-byte budget, but
    // the 768-byte RGB raster makes the total 1792 once decoded.
    let document = Document::open(read("../../tests/fixtures/cmyk-jpeg.pdf")).expect("open");
    document.set_decoded_limit(16 * 16 * 4);
    let id = image_with_filter(&document, b"DCTDecode");
    let stream = document.stream(id).expect("stream");
    let error = pdf2_render::Image::from_stream(&document, &stream, Some(id))
        .expect_err("over-budget DCT raster");
    assert_matches!(error, Error::Limit { limit, .. } if limit == 16 * 16 * 4, "{error}");
    assert!(error.to_string().contains("decoded pixels"), "{error}");
}

#[cfg(feature = "jpx")]
#[test]
fn a_jpx_output_raster_is_budgeted_before_decoding() {
    // 128×64 codestream: its decoded samples are within 24 KiB, but the RGB
    // raster plus samples exceed it.
    let document = Document::open(read("../../corpus/tier-a/bug_jpx.pdf")).expect("open");
    document.set_decoded_limit(128 * 64 * 3);
    let id = image_with_filter(&document, b"JPXDecode");
    let stream = document.stream(id).expect("stream");
    let error = pdf2_render::Image::from_stream(&document, &stream, Some(id))
        .expect_err("over-budget JPX raster");
    assert_matches!(error, Error::Limit { limit, .. } if limit == 128 * 64 * 3, "{error}");
    assert!(error.to_string().contains("decoded pixels"), "{error}");
}

#[cfg(feature = "jbig2")]
#[test]
fn a_jbig2_output_raster_is_budgeted_before_decoding() {
    // 399×400 bi-level page information: the declared sample count fits 159 600
    // bytes, but the packed rows, widened samples and RGB raster do not.
    let document =
        Document::open(read("../../corpus/tier-a/bitmap-composite-and-xnor.pdf")).expect("open");
    document.set_decoded_limit(399 * 400);
    let id = image_with_filter(&document, b"JBIG2Decode");
    let stream = document.stream(id).expect("stream");
    let error = pdf2_render::Image::from_stream(&document, &stream, Some(id))
        .expect_err("over-budget JBIG2 raster");
    assert_matches!(error, Error::Limit { limit, .. } if limit == 399 * 400, "{error}");
    assert!(error.to_string().contains("decoded pixels"), "{error}");
}
