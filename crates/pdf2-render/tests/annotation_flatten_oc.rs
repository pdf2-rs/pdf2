//! Flattening must skip annotations hidden by optional content (12.5.2), just
//! as rendering does: baking a hidden layer's annotation into page content
//! would make it permanently visible.

use pdf2::{Document, MutableDocument};
use pdf2_render::{RenderOptions, RenderedPage, render_page_number};

fn pdf(catalog_extra: &str, page_extra: &str, extras: &[&str]) -> Vec<u8> {
    let mut objects: Vec<String> = Vec::new();
    objects.push(format!("<< /Type /Catalog /Pages 2 0 R {catalog_extra} >>"));
    objects.push("<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned());
    objects.push(format!(
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] {page_extra} >>"
    ));
    for body in extras {
        objects.push((*body).to_owned());
    }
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

fn render(bytes: &[u8]) -> RenderedPage {
    let document = Document::open(bytes.to_vec()).expect("open");
    render_page_number(&document, 0, &RenderOptions::default()).expect("render")
}

fn pixel(rendered: &RenderedPage, x: u32, y: u32) -> [u8; 4] {
    rendered.canvas.pixel(x, y).expect("pixel")
}

#[test]
fn flatten_skips_annotations_hidden_by_optional_content() {
    let catalog = "/OCProperties << /OCGs [4 0 R 5 0 R] \
        /D << /BaseState /ON /ON [4 0 R] /OFF [5 0 R] >> >>";
    let page = "/Annots [9 0 R 10 0 R 11 0 R 12 0 R]";
    let blue = "0 0 1 rg 0 0 10 10 re f";
    let red = "1 0 0 rg 0 0 10 10 re f";
    let green = "0 1 0 rg 0 0 10 10 re f";
    let blue_form = format!(
        "<< /Type /XObject /Subtype /Form /BBox [0 0 10 10] /Length {} >>\nstream\n{blue}\nendstream",
        blue.len()
    );
    let red_form = format!(
        "<< /Type /XObject /Subtype /Form /BBox [0 0 10 10] /Length {} >>\nstream\n{red}\nendstream",
        red.len()
    );
    let green_form = format!(
        "<< /Type /XObject /Subtype /Form /BBox [0 0 10 10] /Length {} >>\nstream\n{green}\nendstream",
        green.len()
    );
    let extras = [
        "<< /Type /OCG /Name (Visible) >>",
        "<< /Type /OCG /Name (Hidden) >>",
        blue_form.as_str(),
        red_form.as_str(),
        green_form.as_str(),
        "<< /Type /Annot /Subtype /Square /Rect [10 10 40 40] /F 4 \
         /AP << /N 7 0 R >> /OC 4 0 R >>",
        "<< /Type /Annot /Subtype /Square /Rect [10 55 40 85] /F 4 \
         /AP << /N 6 0 R >> /OC 5 0 R >>",
        "<< /Type /Annot /Subtype /Square /Rect [55 55 85 85] /F 4 \
         /AP << /N 8 0 R >> /OC << /Type /OCMD /OCGs [4 0 R 5 0 R] /P /AllOn >> >>",
        "<< /Type /Annot /Subtype /Square /Rect [55 10 85 40] /F 4 \
         /AP << /N 6 0 R >> /OC 99 0 R >>",
    ];
    let source = pdf(catalog, page, &extras);
    let before = render(&source);
    assert_eq!(pixel(&before, 25, 75), [255, 0, 0, 255], "visible OCG");
    assert_eq!(pixel(&before, 25, 30), [255, 255, 255, 255], "hidden OCG");
    assert_eq!(pixel(&before, 70, 30), [255, 255, 255, 255], "hidden OCMD");
    assert_eq!(
        pixel(&before, 70, 75),
        [0, 0, 255, 255],
        "dangling OC visible"
    );

    let mut edit = MutableDocument::new(Document::open(source).expect("open"));
    assert_eq!(
        edit.flatten_page_annotations(0).expect("flatten"),
        2,
        "only the visible OCG annotation and the dangling-OC annotation flatten"
    );
    let saved = edit.save_incremental().expect("save");
    let reopened = Document::open(saved.clone()).expect("reopen");
    let annotations = reopened.annotations().expect("annotations");
    assert_eq!(
        annotations.len(),
        2,
        "hidden optional-content annotations stay in /Annots"
    );
    let after = render(&saved);
    assert_eq!(
        before.canvas.pixels(),
        after.canvas.pixels(),
        "flattening must not reveal optional-content-hidden annotations"
    );
}
