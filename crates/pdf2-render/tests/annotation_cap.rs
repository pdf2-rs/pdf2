use pdf2::Document;
use pdf2_render::{RenderOptions, render_page_number};

#[test]
fn renderer_caps_page_annotation_entries() {
    let refs = vec!["5 0 R"; 4097].join(" ");
    let page = format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Annots [{refs}] >>");
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        page.as_str(),
        "<< /Type /Annot /Subtype /Square /Rect [0 0 1 1] >>",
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
    let document = Document::open(out).expect("open");
    let error =
        render_page_number(&document, 0, &RenderOptions::default()).expect_err("over the cap");
    assert!(
        matches!(error, pdf2::Error::TooMany { what, limit: 4096 } if what.contains("annotation")),
        "{error:?}"
    );
}
