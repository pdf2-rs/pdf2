//! A `/CropBox` extending past `/MediaBox` is reduced to its intersection with
//! the media box (`14.11.2.1`).

use pdf2::{Document, Rect};
use pdf2_render::{RenderOptions, render_page_number};

fn pdf_with_content(content: &str) -> Vec<u8> {
    let objects: Vec<Vec<u8>> = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] \
          /CropBox [50 50 200 200] /Contents 4 0 R >>"
            .to_vec(),
        [
            format!("<< /Length {} >>\nstream\n", content.len()).as_bytes(),
            content.as_bytes(),
            b"\nendstream",
        ]
        .concat(),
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
    out.extend_from_slice(format!("xref\n0 {}\n", objects.len() + 1).as_bytes());
    out.extend_from_slice(b"0000000000 65535 f \n");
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

#[test]
fn a_crop_box_is_clipped_to_the_media_box() {
    let document = Document::open(pdf_with_content("1 0 0 rg 0 0 200 200 re f")).expect("open");
    let page = document.page(0).expect("page");
    assert_eq!(
        page.crop_box,
        Some(Rect::new(50.0, 50.0, 100.0, 100.0)),
        "CropBox intersected with MediaBox"
    );
    let rendered = render_page_number(&document, 0, &RenderOptions::default()).expect("render");
    assert_eq!(
        (rendered.canvas.width(), rendered.canvas.height()),
        (50, 50)
    );
    assert_eq!(rendered.canvas.pixel(25, 25), Some([255, 0, 0, 255]));
}
