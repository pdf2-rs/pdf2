//! A type-5 mesh row is bounded before the decoder buffers or pads it.
//!
//! `/VerticesPerRow` is a dictionary integer, so a tiny stream can claim a
//! billion vertices per row and the clause's short-row padding would clone the
//! last vertex a billion times. The decoder refuses such a row up front, while
//! a grid that still fits the triangle budget decodes and paints as before.

use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use pdf2::Document;
use pdf2_render::{RenderOptions, RenderedPage, render_page_number};

/// Mirrors `MAX_TRIANGLES / 2 + 1` in `mesh.rs`.
const MAX_VERTICES_PER_ROW: usize = 32_769;

fn pdf(shading: &str, data: &[u8]) -> Vec<u8> {
    let content = b"/S sh";
    let objects = [
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 4 0 R \
          /Resources << /Shading << /S 5 0 R >> >> >>"
            .to_vec(),
        {
            let mut body = format!("<< /Length {} >>\nstream\n", content.len()).into_bytes();
            body.extend_from_slice(content);
            body.extend_from_slice(b"\nendstream");
            body
        },
        {
            let mut body = format!("<< {shading} /Length {} >>\nstream\n", data.len()).into_bytes();
            body.extend_from_slice(data);
            body.extend_from_slice(b"\nendstream");
            body
        },
    ];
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

fn render(bytes: Vec<u8>) -> RenderedPage {
    let document = Document::open(bytes).expect("open");
    render_page_number(&document, 0, &RenderOptions::default()).expect("render")
}

fn render_with_timeout(bytes: Vec<u8>) -> RenderedPage {
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || {
        let _ = sender.send(render(bytes));
    });
    receiver
        .recv_timeout(Duration::from_secs(10))
        .expect("a huge /VerticesPerRow must not hang or pad an unbounded row")
}

#[test]
fn a_huge_type_5_row_is_refused_before_padding() {
    // One complete vertex (40 bits in 8 bytes) followed by a short row: the old
    // padding loop cloned it `per_row - 1` times, near a billion allocations.
    let data = [0_u8; 8];
    let bytes = pdf(
        "/ShadingType 5 /ColorSpace /DeviceRGB /VerticesPerRow 1000000000 \
         /BitsPerCoordinate 8 /BitsPerComponent 8 /Matrix [200 0 0 200 0 0]",
        &data,
    );
    let rendered = render_with_timeout(bytes);
    assert!(
        rendered.report.to_string().contains("sh"),
        "the malformed mesh is reported: {}",
        rendered.report
    );
    assert!(rendered.canvas.is_blank(), "nothing is painted");
}

#[test]
fn a_type_7_mesh_with_a_huge_vertices_per_row_is_bounded_too() {
    // Type 7 ignores `/VerticesPerRow`; it must neither pad nor hang. The tiny
    // stream is one continuation patch (37 bits in 5 bytes) with no previous.
    let data = [0x80_u8, 0, 0, 0, 0];
    let bytes = pdf(
        "/ShadingType 7 /ColorSpace /DeviceGray /VerticesPerRow 1000000000 \
         /BitsPerCoordinate 1 /BitsPerComponent 1 /BitsPerFlag 1 \
         /Matrix [200 0 0 200 0 0]",
        &data,
    );
    let rendered = render_with_timeout(bytes);
    assert!(
        rendered.report.to_string().contains("sh"),
        "the malformed patch mesh is reported: {}",
        rendered.report
    );
    assert!(rendered.canvas.is_blank(), "nothing is painted");
}

#[test]
fn bits_per_flag_outside_the_bit_reader_range_is_refused() {
    for flag_bits in ["4294967295", "33"] {
        let bytes = pdf(
            &format!(
                "/ShadingType 6 /ColorSpace /DeviceRGB /BitsPerCoordinate 8 \
                 /BitsPerComponent 8 /BitsPerFlag {flag_bits} \
                 /Matrix [200 0 0 200 0 0]"
            ),
            &[0_u8; 8],
        );
        let rendered = render_with_timeout(bytes);
        assert!(
            rendered.report.to_string().contains("sh"),
            "/BitsPerFlag {flag_bits} is reported: {}",
            rendered.report
        );
        assert!(rendered.canvas.is_blank(), "nothing is painted");
    }
}

#[test]
fn a_valid_small_lattice_still_decodes_and_paints() {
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
    let bytes = pdf(
        "/ShadingType 5 /ColorSpace /DeviceRGB /VerticesPerRow 2 \
         /BitsPerCoordinate 8 /BitsPerComponent 8 /Matrix [200 0 0 200 0 0]",
        &data,
    );
    let rendered = render(bytes);
    assert_eq!(
        rendered.report.to_string(),
        "all operators supported",
        "the lattice is painted: {}",
        rendered.report
    );
    // The page flips y: red is bottom-left, green bottom-right, blue top-left
    // and yellow top-right, each dominant just inside its corner.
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
                "corner ({x}, {y}) should have {high:?}: {pixel:?}"
            );
        }
    }
}

#[test]
fn the_vertices_per_row_boundary_decodes() {
    // Two rows at the cap form exactly `MAX_TRIANGLES` degenerate triangles.
    let per_row = MAX_VERTICES_PER_ROW;
    let bits = 2 * per_row * 3;
    let data = vec![0_u8; bits.div_ceil(8)];
    let bytes = pdf(
        "/ShadingType 5 /ColorSpace /DeviceGray /VerticesPerRow 32769 \
         /BitsPerCoordinate 1 /BitsPerComponent 1 /Matrix [200 0 0 200 0 0]",
        &data,
    );
    let rendered = render(bytes);
    assert_eq!(
        rendered.report.to_string(),
        "all operators supported",
        "the cap itself is accepted: {}",
        rendered.report
    );

    // One more column exceeds the triangle budget before any row is allocated.
    let bytes = pdf(
        "/ShadingType 5 /ColorSpace /DeviceGray /VerticesPerRow 32770 \
         /BitsPerCoordinate 1 /BitsPerComponent 1 /Matrix [200 0 0 200 0 0]",
        &[0_u8; 2],
    );
    let rendered = render_with_timeout(bytes);
    assert!(
        rendered.report.to_string().contains("sh"),
        "past the cap is reported: {}",
        rendered.report
    );
}
