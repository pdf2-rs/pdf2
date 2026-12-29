//! Screen visibility with optional-content `/Usage` dictionaries (8.11.4.4):
//! `/View /ViewState /OFF` hides a group, while `/Print` and `/Export` states
//! do not affect viewing.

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
fn usage_view_off_hides_and_print_export_off_do_not() {
    let content =
        "/OC /Red BDC 1 0 0 rg 10 10 30 30 re f EMC /OC /Green BDC 0 1 0 rg 40 10 30 30 re f EMC";
    let pdf = build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /OCProperties << /OCGs [4 0 R 5 0 R] /D << /BaseState /ON /ON [4 0 R 5 0 R] >> >> >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Resources << /Properties << /Red 4 0 R /Green 5 0 R >> >> /Contents 6 0 R >>".into(),
        "<< /Type /OCG /Name (ViewOff) /Usage << /View << /ViewState /OFF >> /Print << /PrintState /ON >> >> >>".into(),
        "<< /Type /OCG /Name (PrintOff) /Usage << /View << /ViewState /ON >> /Print << /PrintState /OFF >> /Export << /ExportState /OFF >> >> >>".into(),
        format!("<< /Length {} >>\nstream\n{content}\nendstream", content.len()),
    ]);
    let document = Document::open(pdf).expect("opens");
    let content = document
        .optional_content()
        .expect("read")
        .expect("properties");
    assert!(!content.groups[0].visible_by_default, "View OFF hides");
    assert!(
        content.groups[1].visible_by_default,
        "Print and Export OFF do not hide for viewing"
    );

    let rendered = render_page_number(&document, 0, &RenderOptions::default()).expect("render");
    assert_eq!(
        rendered.report.to_string(),
        "all operators supported",
        "{}",
        rendered.report
    );
    assert_eq!(
        rendered.canvas.pixel(25, 75),
        Some([255, 255, 255, 255]),
        "View OFF group is not drawn"
    );
    assert_eq!(
        rendered.canvas.pixel(55, 75),
        Some([0, 255, 0, 255]),
        "Print/Export OFF group still draws for viewing"
    );
}
