use pdf2::Document;
use pdf2_render::{RenderOptions, render_page_number};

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

#[test]
fn self_referential_image_mask_is_refused() {
    let content = "q /Im Do Q";
    let pdf = build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 20 20] /Resources << /XObject << /Im 4 0 R >> >> /Contents 5 0 R >>".into(),
        "<< /Type /XObject /Subtype /Image /Width 1 /Height 1 /BitsPerComponent 8 /ColorSpace /DeviceGray /Mask 4 0 R /Length 1 >>\nstream\n\u{0000}endstream".into(),
        format!("<< /Length {} >>\nstream\n{content}endstream", content.len()),
    ]);
    let document = Document::open(pdf).expect("open");
    let rendered = render_page_number(&document, 0, &RenderOptions::default()).expect("render");
    assert!(
        rendered.report.to_string().contains("Do"),
        "the depth cap stops the chain and reports the form: {}",
        rendered.report
    );
}
