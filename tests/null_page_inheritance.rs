//! Null inherited page-tree attributes behave as absent (7.3.7).

use pdf2::{Document, Rect};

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
fn null_page_attributes_inherit_from_the_parent() {
    let objects = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 /MediaBox [0 0 100 200] \
         /CropBox [0 0 80 180] /Rotate 90 /Resources << /Font << >> >> >>"
            .into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox null /CropBox null \
         /Rotate null /Resources null >>"
            .into(),
    ];
    let document = Document::open(build_pdf(&objects)).expect("open");
    let page = document.page(0).expect("page");
    assert_eq!(page.media_box, Some(Rect::new(0.0, 0.0, 100.0, 200.0)));
    assert_eq!(page.crop_box, Some(Rect::new(0.0, 0.0, 80.0, 180.0)));
    assert_eq!(page.rotate, 90);
    assert!(page.resources.is_some(), "inherited resources survive");
}
