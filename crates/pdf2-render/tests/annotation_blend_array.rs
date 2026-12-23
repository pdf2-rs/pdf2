//! An annotation's `/BM` array may hold indirect blend-mode names; the first
//! recognized mode in the array applies (11.3.5, Table 164).

use pdf2::Document;
use pdf2_render::{RenderOptions, RenderedPage, render_page_number};

fn build_pdf(blend: &str) -> Vec<u8> {
    let appearance = "1 0 0 rg 0 0 10 10 re f";
    let page_content = "0.5 0.5 0.5 rg 0 0 200 200 re f";
    let objects = [
        String::from("<< /Type /Catalog /Pages 2 0 R >>"),
        String::from("<< /Type /Pages /Kids [3 0 R] /Count 1 >>"),
        String::from(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] \
             /Contents 7 0 R /Annots [4 0 R] >>",
        ),
        format!(
            "<< /Type /Annot /Subtype /Square /Rect [50 50 100 100] /BM {blend} /AP << /N 5 0 R >> >>"
        ),
        format!(
            "<< /Type /XObject /Subtype /Form /BBox [0 0 10 10] /Length {} >>\n\
             stream\n{appearance}\nendstream",
            appearance.len()
        ),
        String::from("/Multiply"),
        format!(
            "<</Length {}>>\nstream\n{page_content}\nendstream",
            page_content.len()
        ),
    ];
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::new();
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

fn render(blend: &str) -> RenderedPage {
    let document = Document::open(build_pdf(blend)).expect("open");
    render_page_number(&document, 0, &RenderOptions::default()).expect("render")
}

#[test]
fn an_indirect_blend_name_in_the_array_is_applied() {
    let direct = render("[/Multiply]");
    let indirect = render("[/Unrecognised 6 0 R]");
    assert_eq!(direct.canvas.pixels(), indirect.canvas.pixels());
    // Red multiplied over 50% grey is (128, 0, 0) at the centre of /Rect.
    let pixel = indirect.canvas.pixel(75, 125).expect("pixel");
    assert!(
        (i32::from(pixel[0]) - 128).abs() <= 2 && pixel[1] == 0 && pixel[2] == 0,
        "Multiply via an indirect array entry: {pixel:?}"
    );
}
