//! Indirect tiling-pattern entries (8.7.3, Table 73).
//!
//! The generated page makes every parsed entry observable: an indirect
//! `/PatternType` selects the tile, `/PaintType 2` pours red through the stencil,
//! and `/TilingType 2` keeps the exact 2.5-device-pixel lattice at scale 1.25.
//! The indirect `/BBox` array and its numbers, and both steps, define that cell.

use pdf2::Document;
use pdf2_render::{RenderOptions, render_page_number};

fn pdf() -> Vec<u8> {
    let content = b"/CsPattern cs 1 0 0 /P1 scn 0 0 20 20 re f";
    let cell = b"0 0 0.5 2 re f";
    let objects = [
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 20 20] /Contents 4 0 R /Resources << /Pattern << /P1 5 0 R >> /ColorSpace << /CsPattern [/Pattern /DeviceRGB] >> >> >>".to_vec(),
        stream("", content),
        stream("/Type /Pattern /PatternType 6 0 R /PaintType 7 0 R /TilingType 8 0 R /BBox 9 0 R /XStep 10 0 R /YStep 11 0 R", cell),
        b"1".to_vec(),
        b"2".to_vec(),
        b"2".to_vec(),
        b"[12 0 R 12 0 R 13 0 R 13 0 R]".to_vec(),
        b"2".to_vec(),
        b"2".to_vec(),
        b"0".to_vec(),
        b"2".to_vec(),
    ];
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

#[test]
fn indirect_tiling_entries_paint_exact_cells_with_a_clean_report() {
    let document = Document::open(pdf()).expect("open generated fixture");
    let options = RenderOptions {
        scale: 1.25,
        ..RenderOptions::default()
    };
    let rendered = render_page_number(&document, 0, &options).expect("render");
    assert_eq!(
        rendered.report.to_string(),
        "all operators supported",
        "the indirect tile and stencil paint: {}",
        rendered.report
    );
    // Bars start at 2.5k device pixels and are 0.625 px wide. Pixel 2 is half
    // covered by the second bar; pixel 3 has only its remaining 1/8 coverage.
    assert_eq!(
        rendered.canvas.pixel(2, 4),
        Some([255, 128, 128, 255]),
        "exact rather than snapped lattice at pixel 2"
    );
    assert_eq!(
        rendered.canvas.pixel(3, 4),
        Some([255, 223, 223, 255]),
        "remaining cell coverage at pixel 3"
    );
}
