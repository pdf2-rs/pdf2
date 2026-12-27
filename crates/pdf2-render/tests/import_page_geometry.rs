//! Imported pages materialise their effective geometry (`ISO 32000-2` Table 30).
//!
//! `MutableDocument::import_page` promises inherited boxes, rotation and
//! resources are materialised on the copy. An imported page whose source has
//! media `[0 0 100 200]` and no crop box or rotation must not inherit the
//! target page tree's `/CropBox [0 0 10 20]` and `/Rotate 90`.

use pdf2::{Document, MutableDocument, Rect};
use pdf2_render::{RenderOptions, render_page_number};

fn pdf(objects: &[Vec<u8>]) -> Vec<u8> {
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n", index + 1).as_bytes());
        out.extend_from_slice(body);
        out.extend_from_slice(b"\nendobj\n");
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

fn stream(content: &str) -> Vec<u8> {
    let mut out = format!("<< /Length {} >>\nstream\n", content.len()).into_bytes();
    out.extend_from_slice(content.as_bytes());
    out.extend_from_slice(b"endstream");
    out
}

fn source_pdf() -> Vec<u8> {
    pdf(&[
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 /MediaBox [0 0 100 200] >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /Contents 4 0 R >>".to_vec(),
        stream("0 0 1 rg 0 0 100 200 re f\n"),
    ])
}

fn target_pdf() -> Vec<u8> {
    pdf(&[
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 /MediaBox [0 0 300 200] \
          /CropBox [0 0 10 20] /Rotate 90 >>"
            .to_vec(),
        b"<< /Type /Page /Parent 2 0 R /Contents 4 0 R >>".to_vec(),
        stream("0 1 0 rg 0 0 10 10 re f\n"),
    ])
}

#[test]
fn imported_page_materialises_geometry_against_target_inheritance() {
    let source = Document::open(source_pdf()).expect("source opens");
    let source_render =
        render_page_number(&source, 0, &RenderOptions::default()).expect("source renders");

    let mut edit = MutableDocument::new(Document::open(target_pdf()).expect("target opens"));
    edit.import_page(&source, 0).expect("imports page");
    let document = Document::open(edit.save_incremental().expect("saves")).expect("reopens");
    let page = document.page(1).expect("imported page");
    assert_eq!(page.rotate, 0, "the source page is not rotated");
    assert_eq!(page.media_box, Some(Rect::new(0.0, 0.0, 100.0, 200.0)));
    assert_eq!(
        page.crop_box, page.media_box,
        "the source crop box defaults to its media box"
    );

    let imported_render =
        render_page_number(&document, 1, &RenderOptions::default()).expect("imported renders");
    assert_eq!(
        (
            imported_render.canvas.width(),
            imported_render.canvas.height()
        ),
        (source_render.canvas.width(), source_render.canvas.height())
    );
    assert_eq!(
        imported_render.canvas.pixels(),
        source_render.canvas.pixels()
    );
}
