use pdf2::{Document, MutableDocument};
use pdf2_render::{RenderOptions, render_page_number};

fn blank_pdf() -> Vec<u8> {
    let content = "1 1 1 rg 0 0 100 100 re f\n";
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 4 0 R >>".to_owned(),
        format!(
            "<< /Length {} >>\nstream\n{content}endstream",
            content.len()
        ),
    ];
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n{body}\nendobj\n", index + 1).as_bytes());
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
fn authored_polygon_and_ink_appearances_paint() {
    let mut edit = MutableDocument::new(Document::open(blank_pdf()).expect("opens"));
    edit.add_polygon_annotation(
        0,
        &[(20.0, 20.0), (80.0, 20.0), (80.0, 80.0), (20.0, 80.0)],
        Some([0.0, 0.0, 0.0]),
        Some([1.0, 0.0, 0.0]),
        1.0,
    )
    .expect("polygon");
    edit.add_ink_annotation(0, &[vec![(5.0, 95.0), (95.0, 95.0)]], [0.0, 0.0, 1.0], 4.0)
        .expect("ink");
    let bytes = edit.save_incremental().expect("saves");
    let document = Document::open(bytes).expect("opens");
    let rendered = render_page_number(&document, 0, &RenderOptions::default()).expect("renders");
    let center = rendered.canvas.pixel(50, 50).expect("in bounds");
    assert!(
        center[0] > 200 && center[1] < 60 && center[2] < 60,
        "{center:?}"
    );
    let corner = rendered.canvas.pixel(1, 1).expect("in bounds");
    assert!(
        corner[0] > 240 && corner[1] > 240 && corner[2] > 240,
        "{corner:?}"
    );
}
