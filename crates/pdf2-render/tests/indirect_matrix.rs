//! `/Matrix` entries may be indirect references; both appearance streams and
//! form XObjects must resolve them before painting.

use pdf2::Document;
use pdf2_render::{RenderOptions, RenderedPage, render_page_number};

fn build_pdf(objects: &[String]) -> Vec<u8> {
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

fn render(objects: &[String]) -> RenderedPage {
    let document = Document::open(build_pdf(objects)).expect("open");
    render_page_number(&document, 0, &RenderOptions::default()).expect("render")
}

fn pixel(rendered: &RenderedPage, x: u32, y: u32) -> [u8; 4] {
    rendered.canvas.pixel(x, y).expect("inside canvas")
}

#[test]
fn indirect_annotation_appearance_matrix_is_resolved() {
    let appearance = "1 0 0 rg 0 0 10 10 re f";
    let objects = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R] >>".into(),
        "<< /Type /Annot /Subtype /Square /Rect [50 50 100 100] /AP << /N 5 0 R >> >>".into(),
        format!(
            "<< /Type /XObject /Subtype /Form /BBox [0 0 10 10] /Matrix 6 0 R /Length {} >>\nstream\n{appearance}\nendstream",
            appearance.len()
        ),
        "[2 0 0 2 0 0]".into(),
    ];
    let rendered = render(&objects);
    // Matrix 2 maps the 10×10 box to 20×20, then onto Rect [50 50 100 100];
    // the square occupies the lower-left quarter, at user (50,50)–(75,75).
    assert_eq!(pixel(&rendered, 62, 137), [255, 0, 0, 255]);
}

#[test]
fn indirect_form_xobject_matrix_is_resolved() {
    let form = "1 0 0 rg 0 0 10 10 re f";
    let content = "q /F Do Q";
    let objects = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << /XObject << /F 4 0 R >> >> /Contents 5 0 R >>".into(),
        format!(
            "<< /Type /XObject /Subtype /Form /BBox [0 0 10 10] /Matrix 6 0 R /Length {} >>\nstream\n{form}\nendstream",
            form.len()
        ),
        format!(
            "<< /Length {} >>\nstream\n{content}\nendstream",
            content.len()
        ),
        "[2 0 0 2 20 20]".into(),
    ];
    let rendered = render(&objects);
    assert_eq!(pixel(&rendered, 30, 170), [255, 0, 0, 255]);
}
