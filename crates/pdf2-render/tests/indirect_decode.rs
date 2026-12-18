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
fn indirect_decode_on_an_image_mask_is_resolved() {
    let content = "q 1 0 0 rg /Im Do Q";
    let objects = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 20 20] /Resources << /XObject << /Im 4 0 R >> >> /Contents 5 0 R >>".into(),
        "<< /Type /XObject /Subtype /Image /Width 1 /Height 1 /ImageMask true /BitsPerComponent 1 /Decode 6 0 R /Length 1 >>\nstream\n\u{0000}\nendstream".into(),
        format!("<< /Length {} >>\nstream\n{content}\nendstream", content.len()),
        "[1 0]".into(),
    ];
    let rendered = render(&objects);
    // Sample 0 with /Decode [1 0] maps to 1, so the mask paints nothing;
    // the page remains white instead of the current red fill.
    assert_eq!(
        rendered.canvas.pixel(10, 10).expect("pixel"),
        [255, 255, 255, 255]
    );
}
