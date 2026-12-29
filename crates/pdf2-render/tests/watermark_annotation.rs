//! Rendering and pixel checks for an authored `/Watermark` annotation.

use pdf2::{Document, MutableDocument, Rect, WatermarkProperties};
use pdf2_render::{RenderOptions, RenderedPage, render_page_number};

fn blank_pdf() -> Vec<u8> {
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] >>".to_owned(),
    ];
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::with_capacity(objects.len());
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n{body}\nendobj\n", index + 1).as_bytes());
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

fn render(bytes: &[u8]) -> RenderedPage {
    let document = Document::open(bytes).expect("open");
    render_page_number(&document, 0, &RenderOptions::default()).expect("render")
}

fn has_ink_in(rendered: &RenderedPage, rect: Rect, page_height: f64) -> bool {
    let x0 = rect.x0.floor().max(0.0) as u32;
    let x1 = rect.x1.ceil().min(rendered.canvas.width() as f64) as u32;
    let y0 = (page_height - rect.y1).floor().max(0.0) as u32;
    let y1 = (page_height - rect.y0)
        .ceil()
        .min(rendered.canvas.height() as f64) as u32;
    for y in y0..y1 {
        for x in x0..x1 {
            if let Some(pixel) = rendered.canvas.pixel(x, y)
                && pixel != [255, 255, 255, 255]
            {
                return true;
            }
        }
    }
    false
}

#[test]
fn authored_watermark_paints_inside_its_rectangle() {
    let rect = Rect::new(20.0, 100.0, 280.0, 200.0);
    let mut edit = MutableDocument::new(Document::open(blank_pdf()).expect("opens"));
    edit.add_watermark_annotation(
        0,
        rect,
        "DRAFT",
        [1.0, 0.0, 0.0],
        &WatermarkProperties::default(),
    )
    .expect("adds watermark");
    let saved = edit.save_incremental().expect("saves");
    let rendered = render(&saved);
    assert_eq!(
        rendered.report.unsupported_total(),
        0,
        "generated watermark appearance uses supported operators: {}",
        rendered.report
    );
    assert!(
        has_ink_in(&rendered, rect, 300.0),
        "watermark drew no ink inside its rectangle"
    );
    assert!(
        !has_ink_in(&rendered, Rect::new(0.0, 0.0, 300.0, 80.0), 300.0),
        "area outside the watermarked rectangle stayed blank"
    );
}
