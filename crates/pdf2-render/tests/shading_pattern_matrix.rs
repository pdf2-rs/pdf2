//! A `/PatternType 2` shading pattern carries its own `/Matrix`.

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

#[test]
fn shading_pattern_matrix_shifts_the_gradient() {
    let content = "/P scn 0 0 100 100 re f";
    let objects = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 4 0 R \
         /Resources << /Pattern << /P 5 0 R >> >> >>"
            .into(),
        format!(
            "<< /Length {} >>\nstream\n{content}\nendstream",
            content.len()
        ),
        "<< /PatternType 2 /Matrix [1 0 0 1 50 0] /Shading 6 0 R >>".into(),
        "<< /ShadingType 2 /ColorSpace /DeviceRGB /Coords [0 0 100 0] \
         /Extend [true true] /Function 7 0 R >>"
            .into(),
        "<< /FunctionType 2 /Domain [0 1] /Range [0 1 0 0 0 0] /C0 [0 0 0] /C1 [1 0 0] /N 1 >>"
            .into(),
    ];
    let rendered = render(&objects);
    assert_eq!(rendered.report.to_string(), "all operators supported");
    // The pattern translates shading space 50 units right, so x=75 maps to
    // t=0.25, not t=0.75: the red channel is about 64 rather than 191.
    let pixel = rendered.canvas.pixel(75, 50).expect("inside canvas");
    assert!((pixel[0] as i32 - 64).abs() <= 8, "red at x=75: {pixel:?}");
    assert_eq!(&pixel[1..], &[0, 0, 255], "gradient is red only: {pixel:?}");
}
