//! Shading, function, and mesh dictionary entries that are indirect objects.
//!
//! Scalar entries, array objects, and individual array numbers may all be
//! references (7.3.9). These pages exercise those forms through actual gradient
//! and mesh pixels rather than only testing dictionary conversion helpers.

use pdf2::Document;
use pdf2_render::{RenderOptions, RenderedPage, render_page_number};

fn pdf(objects: &[Vec<u8>]) -> Vec<u8> {
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::with_capacity(objects.len());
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

fn stream(dict: &str, data: &[u8]) -> Vec<u8> {
    let mut out = format!("<< {dict} /Length {} >>\nstream\n", data.len()).into_bytes();
    out.extend_from_slice(data);
    out.extend_from_slice(b"\nendstream");
    out
}

fn page() -> Vec<Vec<u8>> {
    vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 4 0 R /Resources << /Shading << /S 5 0 R >> >> >>".to_vec(),
        stream("", b"/S sh"),
    ]
}

fn render(objects: &[Vec<u8>]) -> RenderedPage {
    let document = Document::open(pdf(objects)).expect("open");
    render_page_number(&document, 0, &RenderOptions::default()).expect("render")
}

fn stitching_axial() -> Vec<Vec<u8>> {
    let mut objects = page();
    objects.extend([
        b"<< /ShadingType 12 0 R /ColorSpace /DeviceRGB /Coords 6 0 R /Domain 7 0 R /Function 8 0 R /Extend 9 0 R >>".to_vec(),
        b"[10 0 R 0 11 0 R 0]".to_vec(),
        b"[13 0 R 14 0 R]".to_vec(),
        b"<< /FunctionType 15 0 R /Domain 7 0 R /Functions 16 0 R /Bounds 17 0 R /Encode 18 0 R /Range [0 1 0 1 0 1] >>".to_vec(),
        b"[19 0 R 20 0 R]".to_vec(),
        b"0".to_vec(),
        b"200".to_vec(),
        b"2".to_vec(),
        b"0".to_vec(),
        b"1".to_vec(),
        b"3".to_vec(),
        b"[21 0 R 22 0 R]".to_vec(),
        b"[26 0 R]".to_vec(),
        b"[13 0 R 14 0 R 13 0 R 14 0 R 13 0 R 14 0 R]".to_vec(),
        b"false".to_vec(),
        b"false".to_vec(),
        b"<< /FunctionType 12 0 R /Domain 7 0 R /C0 23 0 R /C1 23 0 R /N 25 0 R /Range [0 1 0 1 0 1] >>".to_vec(),
        b"<< /FunctionType 12 0 R /Domain 7 0 R /C0 24 0 R /C1 24 0 R /N 25 0 R /Range [0 1 0 1 0 1] >>".to_vec(),
        b"[1 0 0]".to_vec(),
        b"[0 0 1]".to_vec(),
        b"1".to_vec(),
        b"0.5".to_vec(),
    ]);
    objects
}

fn sampled_axial() -> Vec<Vec<u8>> {
    let mut objects = page();
    objects.extend([
        b"<< /ShadingType 2 /ColorSpace /DeviceRGB /Coords [0 0 200 0] /Function 6 0 R >>".to_vec(),
        stream("/FunctionType 7 0 R /Domain 8 0 R /Range 9 0 R /Size 10 0 R /BitsPerSample 11 0 R /Encode 12 0 R /Decode 13 0 R", &[255, 0, 0, 0, 0, 255]),
        b"0".to_vec(),
        b"[0 1]".to_vec(),
        b"[0 1 0 1 0 1]".to_vec(),
        b"[14 0 R]".to_vec(),
        b"8".to_vec(),
        b"[0 1]".to_vec(),
        b"[0 1 0 1 0 1]".to_vec(),
        b"2".to_vec(),
    ]);
    objects
}

fn indirect_mesh() -> Vec<Vec<u8>> {
    let mut data = Vec::new();
    for (x, y, colour) in [
        (0_u8, 0_u8, [255_u8, 0, 0]),
        (255, 0, [0, 255, 0]),
        (0, 255, [0, 0, 255]),
        (255, 255, [255, 255, 0]),
    ] {
        data.extend_from_slice(&[x, y]);
        data.extend_from_slice(&colour);
    }
    let mut objects = page();
    objects.extend([
        stream("/ShadingType 6 0 R /ColorSpace /DeviceRGB /VerticesPerRow 7 0 R /BitsPerCoordinate 8 0 R /BitsPerComponent 9 0 R /Decode 10 0 R /Matrix [200 0 0 200 0 0]", &data),
        b"5".to_vec(),
        b"2".to_vec(),
        b"8".to_vec(),
        b"8".to_vec(),
        b"[11 0 R 12 0 R 0 1 0 1 0 1 0 1 0 1]".to_vec(),
        b"0".to_vec(),
        b"1".to_vec(),
    ]);
    objects
}

#[test]
fn indirect_axial_and_stitching_entries_paint_the_gradient() {
    let rendered = render(&stitching_axial());
    assert_eq!(
        rendered.report.to_string(),
        "all operators supported",
        "the indirect axial and function entries paint: {}",
        rendered.report
    );
    let left = rendered.canvas.pixel(50, 100).expect("left probe");
    let right = rendered.canvas.pixel(150, 100).expect("right probe");
    assert!(
        left[0] > 240 && left[1] < 15 && left[2] < 15,
        "red left: {left:?}"
    );
    assert!(
        right[0] < 15 && right[1] < 15 && right[2] > 240,
        "blue right: {right:?}"
    );
}

#[test]
fn indirect_sampled_function_size_and_arrays_paint_the_gradient() {
    let rendered = render(&sampled_axial());
    assert_eq!(rendered.report.to_string(), "all operators supported");
    let left = rendered.canvas.pixel(50, 100).expect("left probe");
    let right = rendered.canvas.pixel(150, 100).expect("right probe");
    assert!(left[0] > 150 && left[2] < 100, "sampled red left: {left:?}");
    assert!(
        right[0] < 100 && right[2] > 150,
        "sampled blue right: {right:?}"
    );
}

#[test]
fn indirect_mesh_scalars_and_decode_array_paint_and_report_cleanly() {
    let rendered = render(&indirect_mesh());
    assert_eq!(
        rendered.report.to_string(),
        "all operators supported",
        "the indirect mesh decodes: {}",
        rendered.report
    );
    for (x, y, high) in [
        (10, 190, [true, false, false]),
        (190, 190, [false, true, false]),
        (10, 10, [false, false, true]),
        (190, 10, [true, true, false]),
    ] {
        let pixel = rendered.canvas.pixel(x, y).expect("inside");
        for channel in 0..3 {
            assert!(
                if high[channel] {
                    pixel[channel] > 200
                } else {
                    pixel[channel] < 50
                },
                "corner ({x}, {y}) channel {channel}: {pixel:?}"
            );
        }
    }
}
