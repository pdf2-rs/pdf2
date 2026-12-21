//! An image is measured against the budget *before* its stream is decoded.
//!
//! The order matters: `/Width`, `/Height` and the colour space are dictionary
//! entries, so the decoded size is known without touching the data. A reader
//! that decodes first pays for whatever the file claims — `image.rs` used to do
//! exactly that (`docs/RENDERING-QUALITY.md`, F5) — which is how a lying
//! `/Width` becomes a memory bomb with a ten-byte stream behind it.

use pdf2::{Document, Error};
use pdf2_render::{ClipMask, Image, RenderOptions, render_page_number};
use std::assert_matches;

/// A document with one image XObject (object 4) whose stream is `data`.
fn pdf_with_image(width: u32, height: u32, data: &[u8], filter: Option<&str>) -> Vec<u8> {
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
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Resources << /XObject << /I1 4 0 R >> >> >>",
        &mut out,
    );
    let filter = filter
        .map(|name| format!(" /Filter /{name}"))
        .unwrap_or_default();
    offsets.push((4, out.len()));
    out.extend_from_slice(b"4 0 obj\n");
    out.extend_from_slice(
        format!(
            "<< /Type /XObject /Subtype /Image /Width {width} /Height {height} \
             /ColorSpace /DeviceRGB /BitsPerComponent 8 /Length {}{filter} >>\nstream\n",
            data.len()
        )
        .as_bytes(),
    );
    out.extend_from_slice(data);
    out.extend_from_slice(b"\nendstream\nendobj\n");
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

/// A one-page document whose content draws a 1-bit `/ImageMask` (object 5).
fn pdf_with_image_mask(width: u32, height: u32, data: &[u8]) -> Vec<u8> {
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets: Vec<(usize, usize)> = Vec::new();
    let content = b"q 100 0 0 100 0 0 cm /Im1 Do Q";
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
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 4 0 R \
          /Resources << /XObject << /Im1 5 0 R >> >> >>",
        &mut out,
    );
    let mut content_body = format!("<< /Length {} >>\nstream\n", content.len()).into_bytes();
    content_body.extend_from_slice(content);
    content_body.extend_from_slice(b"\nendstream");
    object(4, &content_body, &mut out);
    let mut image_body = format!(
        "<< /Type /XObject /Subtype /Image /Width {width} /Height {height} \
         /ImageMask true /BitsPerComponent 1 /Length {} >>\nstream\n",
        data.len()
    )
    .into_bytes();
    image_body.extend_from_slice(data);
    image_body.extend_from_slice(b"\nendstream");
    object(5, &image_body, &mut out);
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

/// A one-page document drawing image XObject 5 at `draw`×`draw` device points.
fn pdf_with_drawn_image(width: u32, height: u32, extra: &str, data: &[u8], draw: u32) -> Vec<u8> {
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets: Vec<(usize, usize)> = Vec::new();
    let content = format!("q {draw} 0 0 {draw} 0 0 cm /Im1 Do Q");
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
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {draw} {draw}] /Contents 4 0 R \
             /Resources << /XObject << /Im1 5 0 R >> >> >>"
        )
        .as_bytes(),
        &mut out,
    );
    let mut content_body = format!("<< /Length {} >>\nstream\n", content.len()).into_bytes();
    content_body.extend_from_slice(content.as_bytes());
    content_body.extend_from_slice(b"\nendstream");
    object(4, &content_body, &mut out);
    let mut image_body = format!(
        "<< /Type /XObject /Subtype /Image /Width {width} /Height {height} {extra} \
         /Length {} >>\nstream\n",
        data.len()
    )
    .into_bytes();
    image_body.extend_from_slice(data);
    image_body.extend_from_slice(b"\nendstream");
    object(5, &image_body, &mut out);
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
fn a_bit_image_downscale_accumulator_is_refused_before_allocation() {
    // 1024×1024 one-bit gray samples widen to exactly the 1 MiB budget, so the
    // native-size check passes; the 1000×1000 target grid would add 40 bytes
    // per cell (~40 MiB) of accumulators, which the budget refuses first.
    let data = vec![0_u8; 1024 * 1024 / 8];
    let bytes = pdf_with_drawn_image(
        1024,
        1024,
        "/ColorSpace /DeviceGray /BitsPerComponent 1",
        &data,
        1000,
    );
    let document = Document::open(bytes).expect("open");
    document.set_decoded_limit(1 << 20);
    let rendered = render_page_number(&document, 0, &RenderOptions::default()).expect("render");
    assert_eq!(
        rendered.report.unsupported.get("Do"),
        Some(&1),
        "over-budget downscale accumulators reported: {}",
        rendered.report
    );
    assert_eq!(rendered.canvas.pixel(500, 500), Some([255, 255, 255, 255]));
}

#[test]
fn a_streaming_accumulator_is_refused_before_allocation() {
    // 512×512 RGB is 786 432 decoded bytes — exactly the budget — while the
    // 511×511 target grid needs ~3 MiB of u32 accumulators, refused first.
    let data = vec![0_u8; 512 * 512 * 3];
    let bytes = pdf_with_drawn_image(
        512,
        512,
        "/ColorSpace /DeviceRGB /BitsPerComponent 8",
        &data,
        511,
    );
    let document = Document::open(bytes).expect("open");
    document.set_decoded_limit(512 * 512 * 3);
    let rendered = render_page_number(&document, 0, &RenderOptions::default()).expect("render");
    assert_eq!(
        rendered.report.unsupported.get("Do"),
        Some(&1),
        "over-budget streaming accumulators reported: {}",
        rendered.report
    );
}

#[test]
fn an_image_mask_downscale_accumulator_is_refused_before_allocation() {
    // The mask's 1024×1024 pixels are within the 1 MiB pixel budget, but its
    // samples, painted bitmap and target grid together exceed it; the refusal
    // precedes the multi-megabyte allocation.
    let data = vec![0_u8; 1024 * 1024 / 8];
    let bytes = pdf_with_drawn_image(
        1024,
        1024,
        "/ImageMask true /BitsPerComponent 1",
        &data,
        1000,
    );
    let document = Document::open(bytes).expect("open");
    document.set_decoded_limit(1 << 20);
    let rendered = render_page_number(&document, 0, &RenderOptions::default()).expect("render");
    assert_eq!(
        rendered.report.unsupported.get("Do"),
        Some(&1),
        "over-budget image-mask accumulators reported: {}",
        rendered.report
    );
    assert_eq!(rendered.canvas.pixel(500, 500), Some([255, 255, 255, 255]));
}

#[test]
fn an_image_mask_is_measured_against_the_budget_before_decoding() {
    // 400 × 400 one-bit samples pack into 20 000 bytes, but widening makes
    // 160 000 samples (plus a same-sized stencil). A 64 KiB budget admits the
    // packed stream and must still refuse the expanded mask before decoding,
    // as the colour image path already does.
    let data = vec![0_u8; 400 * 400 / 8];
    let bytes = pdf_with_image_mask(400, 400, &data);
    let document = Document::open(bytes).expect("open");
    document.set_decoded_limit(64 << 10);
    let rendered = render_page_number(&document, 0, &RenderOptions::default()).expect("render");
    assert!(
        rendered.report.unsupported.contains_key("Do"),
        "over-budget image mask reported: {}",
        rendered.report
    );
    assert_eq!(rendered.canvas.pixel(50, 50), Some([255, 255, 255, 255]));
}

fn image_stream(document: &Document) -> pdf2::Stream {
    document
        .stream(pdf2::ObjectId::new(4, 0))
        .expect("the image stream")
}

#[test]
fn a_lying_width_is_refused_before_the_stream_is_decoded() {
    // 10 000 × 10 000 × 3 bytes is 300 MB, past the 256 MiB default — and the
    // stream is not even valid Flate. If the code decoded first, the error would
    // be about the payload; it is about the budget, which proves the order.
    let bytes = pdf_with_image(10_000, 10_000, b"not deflate at all", Some("FlateDecode"));
    let document = Document::open(bytes).expect("open");
    let stream = image_stream(&document);
    let error = Image::from_stream(&document, &stream, Some(pdf2::ObjectId::new(4, 0)))
        .expect_err("past the budget");
    assert_matches!(error, Error::Limit { limit, .. } if limit == 256 << 20, "{error}");
    assert!(error.to_string().contains("268435456"), "{error}");
    assert!(
        !error.to_string().contains("Flate"),
        "not a decode failure: {error}"
    );
}

#[test]
fn the_budget_bounds_a_real_image_too_and_the_setter_moves_it() {
    // 400 × 400 × 3 = 480 000 bytes: refused under a 256 KiB budget, drawn under
    // a 1 MiB one.
    let data = vec![0x40_u8; 400 * 400 * 3];
    let bytes = pdf_with_image(400, 400, &data, None);
    let document = Document::open(bytes).expect("open");
    let stream = image_stream(&document);

    document.set_decoded_limit(256 << 10);
    assert_matches!(
        Image::from_stream(&document, &stream, Some(pdf2::ObjectId::new(4, 0))),
        Err(Error::Limit { limit, .. }) if limit == 256 << 10
    );

    document.set_decoded_limit(1 << 20);
    let image = Image::from_stream(&document, &stream, Some(pdf2::ObjectId::new(4, 0)))
        .expect("480 kB fits");
    assert_eq!((image.width(), image.height()), (400, 400));
}

#[test]
fn an_image_shorter_than_its_dimensions_still_says_so() {
    // Under the budget, the existing length check still owns the verdict: the
    // new limit must not swallow the honest "too short" case.
    let bytes = pdf_with_image(100, 100, &[0u8; 10], None);
    let document = Document::open(bytes).expect("open");
    let stream = image_stream(&document);
    let error =
        Image::from_stream(&document, &stream, Some(pdf2::ObjectId::new(4, 0))).expect_err("short");
    assert!(error.to_string().contains("shorter than width"), "{error}");
    assert!(!matches!(error, Error::Limit { .. }), "{error}");
}

/// A one-page document with the given `/MediaBox` and one content stream.
fn pdf_with_page(media: &str, content: &[u8]) -> Vec<u8> {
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
        format!("<< /Type /Page /Parent 2 0 R /MediaBox [{media}] /Contents 4 0 R >>").as_bytes(),
        &mut out,
    );
    let mut body = format!("<< /Length {} >>\nstream\n", content.len()).into_bytes();
    body.extend_from_slice(content);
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
fn a_huge_media_box_cannot_outgrow_the_canvas_or_panic() {
    // 16384² points demands a 1 GiB RGBA canvas; Canvas::new scales it to the
    // 64 MiB cap. The walker's initial full clip mask must follow the same
    // bound: at 16384² bytes it was 256 MiB and its rows did not match the
    // canvas, so a plain fill indexed past the pixel buffer.
    let content = b"0 g 0 0 16384 16384 re f";
    let bytes = pdf_with_page("0 0 16384 16384", content);
    let document = Document::open(bytes).expect("open");
    let rendered = render_page_number(&document, 0, &RenderOptions::default()).expect("render");
    let canvas = &rendered.canvas;
    assert!(canvas.width() <= 16384 && canvas.height() <= 16384);
    assert!(
        (canvas.width() as usize) * (canvas.height() as usize) * 4 <= 64 << 20,
        "canvas stays within the 64 MiB cap: {}x{}",
        canvas.width(),
        canvas.height()
    );
    assert_eq!(canvas.pixel(0, 0), Some([0, 0, 0, 255]));
}

#[test]
fn a_huge_page_shading_cannot_paint_past_the_bounded_canvas() {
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
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 16384 16384] /Contents 4 0 R /Resources << /Shading << /S1 5 0 R >> >> >>",
        &mut out,
    );
    object(4, b"<< /Length 6 >>\nstream\n/S1 sh\nendstream", &mut out);
    object(
        5,
        b"<< /ShadingType 2 /ColorSpace /DeviceRGB /Coords [0 0 1 0] /Function << /FunctionType 2 /Domain [0 1] /C0 [1 0 0] /C1 [1 0 0] /N 1 >> /Extend [true true] >>",
        &mut out,
    );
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
    let document = Document::open(out).expect("open");
    let rendered = render_page_number(&document, 0, &RenderOptions::default()).expect("render");
    assert!(rendered.canvas.width() <= 16384 && rendered.canvas.height() <= 16384);
    assert!(
        (rendered.canvas.width() as usize) * (rendered.canvas.height() as usize) * 4 <= 64 << 20
    );
}

#[test]
fn public_clip_masks_are_bounded_like_canvases() {
    let all = ClipMask::all(u32::MAX, u32::MAX);
    assert!(all.count() <= 64 << 20, "full mask count {}", all.count());
    assert_eq!(all.alpha(0, 0), 1.0);
    let none = ClipMask::none(u32::MAX, u32::MAX);
    assert_eq!(none.count(), 0);
    assert_eq!(none.alpha(0, 0), 0.0);
}
