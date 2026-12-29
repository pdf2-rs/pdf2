//! Inline images (`8.9.7`): `BI` … `ID` … `EI` in a content stream.
//!
//! The tests build their own one-page PDFs so the inline dictionary can use the
//! abbreviations of Table 93 and the payload can carry bytes that look like an
//! `EI` operator.

use pdf2::Document;
use pdf2_render::{RenderOptions, RenderedPage, render_page_number};

const PAGE: u32 = 20;

fn build_pdf(content: &[u8], resources: &[u8], extra: Option<Vec<u8>>) -> Vec<u8> {
    let mut objects: Vec<Vec<u8>> = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {PAGE} {PAGE}] /Contents 4 0 R {} >>",
            String::from_utf8_lossy(resources)
        )
        .into_bytes(),
        [
            format!("<< /Length {} >>\nstream\n", content.len()).as_bytes(),
            content,
            b"\nendstream",
        ]
        .concat(),
    ];
    if let Some(extra) = extra {
        objects.push(extra);
    }
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n", index + 1).as_bytes());
        out.extend_from_slice(body);
        out.extend_from_slice(b"\nendobj\n");
    }
    let xref = out.len();
    out.extend_from_slice(
        format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).as_bytes(),
    );
    for offset in offsets {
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

fn pdf(content: &[u8]) -> Vec<u8> {
    build_pdf(content, b"", None)
}

fn render_bytes(bytes: &[u8]) -> RenderedPage {
    let document = Document::open(bytes.to_vec()).expect("open");
    render_page_number(&document, 0, &RenderOptions::default()).expect("render")
}

fn render(content: &[u8]) -> RenderedPage {
    render_bytes(&pdf(content))
}

#[cfg(any(feature = "jpx", feature = "jbig2"))]
fn xobject_pdf(
    content: &[u8],
    width: u32,
    height: u32,
    entries: &str,
    filter: &str,
    payload: &[u8],
) -> Vec<u8> {
    let dict = format!(
        "<< /Type /XObject /Subtype /Image /Width {width} /Height {height} {entries} \
         /Filter /{filter} /Length {} >>\nstream\n",
        payload.len()
    );
    let image = [dict.as_bytes(), payload, b"\nendstream"].concat();
    build_pdf(
        content,
        b"/Resources << /XObject << /Im 5 0 R >> >>",
        Some(image),
    )
}

#[cfg(any(feature = "jpx", feature = "jbig2"))]
fn corpus_codestream(name: &str, filter: &[u8]) -> Vec<u8> {
    use std::path::{Path, PathBuf};
    let path: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../corpus/tier-a")
        .join(name);
    let bytes = std::fs::read(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
    let document = Document::open(bytes).expect("open corpus");
    for number in 1..=512_u32 {
        let Ok(object) = document.get_object_by_number(number) else {
            continue;
        };
        let Some(stream) = object.as_stream() else {
            continue;
        };
        let matches = match stream.dict().get(b"Filter") {
            Some(pdf2::Object::Name(name)) => name.as_slice() == filter,
            Some(pdf2::Object::Array(items)) => {
                items.last().and_then(pdf2::Object::as_name) == Some(filter)
            }
            _ => false,
        };
        if matches {
            return document
                .image_stream_data(pdf2::ObjectId::new(number, 0))
                .expect("image stream data");
        }
    }
    panic!("{name} has a /{} image", String::from_utf8_lossy(filter));
}

fn pixel(rendered: &RenderedPage, x: u32, y: u32) -> [u8; 4] {
    rendered.canvas.pixel(x, y).expect("in bounds")
}

#[cfg(any(feature = "jpx", feature = "jbig2"))]
fn has_ink(rendered: &RenderedPage) -> bool {
    rendered
        .canvas
        .pixels()
        .as_chunks::<4>()
        .0
        .iter()
        .any(|pixel| *pixel != [255, 255, 255, 255])
}

fn image_content(prefix: &[u8], payload: &[u8], suffix: &[u8]) -> Vec<u8> {
    [prefix, payload, suffix].concat()
}

#[test]
fn unfiltered_rgb_image_paints_at_scale() {
    let pixels = [
        255, 0, 0, 0, 255, 0, // red, green
        0, 0, 255, 255, 255, 255, // blue, white
    ];
    let content = image_content(
        b"q 8 0 0 8 0 12 cm\nBI /W 2 /H 2 /BPC 8 /CS /RGB ID ",
        &pixels,
        b"\nEI Q\n",
    );
    let rendered = render(&content);
    assert_eq!(rendered.report.to_string(), "all operators supported");
    assert!(rendered.report.painted >= 1);
    // Image space's first row is the top one; 2 pixels drawn 8x8 are 4x4 each.
    assert_eq!(pixel(&rendered, 2, 2), [255, 0, 0, 255], "top-left red");
    assert_eq!(pixel(&rendered, 6, 2), [0, 255, 0, 255], "top-right green");
    assert_eq!(pixel(&rendered, 2, 6), [0, 0, 255, 255], "bottom-left blue");
    assert_eq!(
        pixel(&rendered, 6, 6),
        [255, 255, 255, 255],
        "bottom-right white"
    );
    assert_eq!(
        pixel(&rendered, 12, 12),
        [255, 255, 255, 255],
        "outside stays blank"
    );
}

#[test]
fn flate_compressed_rgb_image_paints() {
    let pixels = [
        255, 0, 0, 0, 255, 0, // red, green
        0, 0, 255, 255, 255, 255, // blue, white
    ];
    let compressed = miniz_oxide::deflate::compress_to_vec_zlib(&pixels, 6);
    let content = image_content(
        b"q 8 0 0 8 0 12 cm\nBI /W 2 /H 2 /BPC 8 /CS /RGB /F /Fl ID ",
        &compressed,
        b"\nEI Q\n",
    );
    let rendered = render(&content);
    assert_eq!(rendered.report.to_string(), "all operators supported");
    assert_eq!(pixel(&rendered, 2, 2), [255, 0, 0, 255]);
    assert_eq!(pixel(&rendered, 6, 2), [0, 255, 0, 255]);
    assert_eq!(pixel(&rendered, 2, 6), [0, 0, 255, 255]);
    assert_eq!(pixel(&rendered, 6, 6), [255, 255, 255, 255]);
}

#[test]
fn ascii_hex_compressed_image_accepts_full_names() {
    let content = b"q 20 0 0 20 0 0 cm\nBI \
        /Width 1 /Height 1 /BitsPerComponent 8 /ColorSpace /DeviceRGB \
        /Filter /ASCIIHexDecode ID FF0000> EI Q\n";
    let rendered = render(content);
    assert_eq!(rendered.report.to_string(), "all operators supported");
    assert_eq!(pixel(&rendered, 10, 10), [255, 0, 0, 255]);
}

#[test]
fn image_mask_paints_its_zero_samples_in_the_fill_colour() {
    // 2×1 one-bit stencil: sample 0 paints, sample 1 is transparent (8.9.6.1).
    let content = image_content(
        b"1 0 0 rg q 8 0 0 8 0 12 cm\nBI /W 2 /H 1 /BPC 1 /IM true ID ",
        &[0x40],
        b"\nEI Q\n",
    );
    let rendered = render(&content);
    assert_eq!(rendered.report.to_string(), "all operators supported");
    assert_eq!(
        pixel(&rendered, 2, 2),
        [255, 0, 0, 255],
        "sample 0 paints red"
    );
    assert_eq!(
        pixel(&rendered, 6, 2),
        [255, 255, 255, 255],
        "sample 1 leaves the page"
    );
}

#[test]
fn decode_inverts_a_one_bit_gray_inline_image() {
    // 2×1 one-bit gray: sample 0 maps to 1 (white), sample 1 to 0 (black).
    let content = image_content(
        b"q 8 0 0 8 0 12 cm\nBI /W 2 /H 1 /BPC 1 /CS /G /D [1 0] ID ",
        &[0x40],
        b"\nEI Q\n",
    );
    let rendered = render(&content);
    assert_eq!(rendered.report.to_string(), "all operators supported");
    assert_eq!(
        pixel(&rendered, 2, 2),
        [255, 255, 255, 255],
        "sample 0 is white"
    );
    assert_eq!(pixel(&rendered, 6, 2), [0, 0, 0, 255], "sample 1 is black");
}

#[test]
fn ei_like_bytes_inside_the_payload_do_not_end_the_image() {
    // Each pixel is the byte sequence `" EI "` without the closing quote: the
    // raw data contains ` EI ` three times, and only the operator after the
    // declared 12 bytes ends the image.
    let pixels = [
        0x20, b'E', b'I', 0x20, b'E', b'I', 0x20, b'E', b'I', 0x20, b'E', b'I',
    ];
    let content = image_content(
        b"q 16 0 0 8 0 12 cm\nBI /W 4 /H 1 /BPC 8 /CS /RGB ID ",
        &pixels,
        b"\nEI Q\n1 0 0 rg 16 0 4 8 re f\n",
    );
    let rendered = render(&content);
    assert_eq!(rendered.report.to_string(), "all operators supported");
    assert_eq!(pixel(&rendered, 2, 2), [0x20, 0x45, 0x49, 255]);
    assert_eq!(pixel(&rendered, 14, 6), [0x20, 0x45, 0x49, 255]);
    assert_eq!(
        pixel(&rendered, 18, 14),
        [255, 0, 0, 255],
        "the operator after EI ran"
    );
}

#[test]
fn unsupported_inline_filter_reports_a_note_and_keeps_painting() {
    let content = image_content(
        b"q 8 0 0 8 0 12 cm\nBI /W 1 /H 1 /BPC 8 /CS /RGB /F /FooDecode ID ",
        b"notjpx",
        b" EI Q\n1 0 0 rg 0 0 20 20 re f\n",
    );
    let rendered = render(&content);
    assert_eq!(
        rendered.report.unsupported.get("BI:filter"),
        Some(&1),
        "the unsupported codec is named: {}",
        rendered.report
    );
    assert_eq!(
        pixel(&rendered, 10, 10),
        [255, 0, 0, 255],
        "content continues after EI"
    );
}

#[cfg(feature = "jpx")]
fn inline_jpx_content(payload: &[u8]) -> Vec<u8> {
    [
        b"q 20 0 0 20 0 0 cm\nBI /W 128 /H 64 /F /JPXDecode ID ".as_slice(),
        payload,
        b"\nEI Q\n".as_slice(),
    ]
    .concat()
}

#[cfg(feature = "jpx")]
#[test]
fn inline_jpx_matches_the_xobject_render_and_contains_an_ei_like_comment() {
    let original = corpus_codestream("bug_jpx.pdf", b"JPXDecode");
    let siz_length = usize::from(u16::from_be_bytes([original[4], original[5]]));
    let at = 4 + siz_length;
    let comment = b"\xFF\x64\x00\x09\x00\x01 EI X";
    let mut codestream = original[..at].to_vec();
    codestream.extend_from_slice(comment);
    codestream.extend_from_slice(&original[at..]);
    assert!(
        codestream.windows(4).any(|window| window == b" EI "),
        "the payload carries an EI-like pair inside a COM segment"
    );

    let inline = render(&inline_jpx_content(&codestream));
    assert_eq!(
        inline.report.to_string(),
        "all operators supported",
        "the inline image draws instead of being reported: {}",
        inline.report
    );
    let xobject = render_bytes(&xobject_pdf(
        b"q 20 0 0 20 0 0 cm\n/Im Do Q\n",
        128,
        64,
        "",
        "JPXDecode",
        &codestream,
    ));
    assert_eq!(
        xobject.report.to_string(),
        "all operators supported",
        "the XObject draws: {}",
        xobject.report
    );
    assert_eq!(inline.canvas.pixels(), xobject.canvas.pixels());
    assert!(has_ink(&inline), "the image drew a non-blank block");
}

#[cfg(feature = "jpx")]
#[test]
fn inline_jpx_refuses_malformed_and_truncated_payloads() {
    let codestream = corpus_codestream("bug_jpx.pdf", b"JPXDecode");
    let truncated = &codestream[..codestream.len() - 2];
    for (label, payload) in [
        ("malformed", b"notjpx".as_slice()),
        ("truncated", truncated),
    ] {
        let content = image_content(
            b"q 8 0 0 8 0 12 cm\nBI /W 128 /H 64 /F /JPXDecode ID ",
            payload,
            b" EI Q\n1 0 0 rg 0 0 20 20 re f\n",
        );
        let rendered = render(&content);
        assert_eq!(
            rendered.report.unsupported.get("BI:filter"),
            None,
            "{label}: a supported codec is not reported as an unsupported filter: {}",
            rendered.report
        );
        assert_eq!(
            rendered.report.unsupported.get("BI"),
            Some(&1),
            "{label}: the image is refused: {}",
            rendered.report
        );
        assert_eq!(
            pixel(&rendered, 10, 10),
            [255, 0, 0, 255],
            "{label}: content continues after EI"
        );
    }
}

#[cfg(feature = "jbig2")]
fn inline_jbig2_content(payload: &[u8]) -> Vec<u8> {
    [
        b"q 20 0 0 20 0 0 cm\nBI /W 399 /H 400 /BPC 1 /CS /G /F /JBIG2Decode ID ".as_slice(),
        payload,
        b"\nEI Q\n".as_slice(),
    ]
    .concat()
}

#[cfg(feature = "jbig2")]
#[test]
fn inline_jbig2_matches_the_xobject_render_and_contains_an_ei_like_segment() {
    let mut codestream = corpus_codestream("bitmap-composite-and-xnor.pdf", b"JBIG2Decode");
    // Segment 6 is a type-62 extension segment whose data holds an ` EI X`
    // sequence, so only a real structural end check keeps the inline image from
    // ending inside the payload.
    codestream.extend_from_slice(b"\x00\x00\x00\x06\x3E\x00\x01\x00\x00\x00\x05 EI X");
    assert!(
        codestream.windows(4).any(|window| window == b" EI "),
        "the payload carries an EI-like pair inside a segment"
    );

    let inline = render(&inline_jbig2_content(&codestream));
    assert_eq!(
        inline.report.to_string(),
        "all operators supported",
        "the inline image draws instead of being reported: {}",
        inline.report
    );
    let xobject = render_bytes(&xobject_pdf(
        b"q 20 0 0 20 0 0 cm\n/Im Do Q\n",
        399,
        400,
        "/BitsPerComponent 1 /ColorSpace /DeviceGray",
        "JBIG2Decode",
        &codestream,
    ));
    assert_eq!(
        xobject.report.to_string(),
        "all operators supported",
        "the XObject draws: {}",
        xobject.report
    );
    assert_eq!(inline.canvas.pixels(), xobject.canvas.pixels());
    assert!(has_ink(&inline), "the image drew its ink");
}

#[cfg(feature = "jbig2")]
#[test]
fn inline_jbig2_refuses_malformed_and_truncated_payloads() {
    let codestream = corpus_codestream("bitmap-composite-and-xnor.pdf", b"JBIG2Decode");
    let truncated = &codestream[..codestream.len() - 2];
    for (label, payload) in [
        ("malformed", b"notjbig2".as_slice()),
        ("truncated", truncated),
    ] {
        let content = image_content(
            b"q 8 0 0 8 0 12 cm\nBI /W 399 /H 400 /BPC 1 /CS /G /F /JBIG2Decode ID ",
            payload,
            b" EI Q\n1 0 0 rg 0 0 20 20 re f\n",
        );
        let rendered = render(&content);
        assert_eq!(
            rendered.report.unsupported.get("BI:filter"),
            None,
            "{label}: a supported codec is not reported as an unsupported filter: {}",
            rendered.report
        );
        assert_eq!(
            rendered.report.unsupported.get("BI"),
            Some(&1),
            "{label}: the image is refused: {}",
            rendered.report
        );
        assert_eq!(
            pixel(&rendered, 10, 10),
            [255, 0, 0, 255],
            "{label}: content continues after EI"
        );
    }
}

#[cfg(not(feature = "jpx"))]
#[test]
fn inline_jpx_without_the_feature_reports_bi_filter() {
    let content = image_content(
        b"q 8 0 0 8 0 12 cm\nBI /W 1 /H 1 /BPC 8 /CS /RGB /F /JPXDecode ID ",
        b"notjpx",
        b" EI Q\n1 0 0 rg 0 0 20 20 re f\n",
    );
    let rendered = render(&content);
    assert_eq!(
        rendered.report.unsupported.get("BI:filter"),
        Some(&1),
        "the feature-off codec is reported as an unsupported filter: {}",
        rendered.report
    );
    assert_eq!(
        pixel(&rendered, 10, 10),
        [255, 0, 0, 255],
        "content continues after EI"
    );
}

#[cfg(not(feature = "jbig2"))]
#[test]
fn inline_jbig2_without_the_feature_reports_bi_filter() {
    let content = image_content(
        b"q 8 0 0 8 0 12 cm\nBI /W 1 /H 1 /BPC 1 /CS /G /F /JBIG2Decode ID ",
        b"notjbig2",
        b" EI Q\n1 0 0 rg 0 0 20 20 re f\n",
    );
    let rendered = render(&content);
    assert_eq!(
        rendered.report.unsupported.get("BI:filter"),
        Some(&1),
        "the feature-off codec is reported as an unsupported filter: {}",
        rendered.report
    );
    assert_eq!(
        pixel(&rendered, 10, 10),
        [255, 0, 0, 255],
        "content continues after EI"
    );
}
