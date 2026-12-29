//! Flattening annotation appearance states: `/AS` naming an absent state
//! leaves the annotation unflattened, while absent/non-name `/AS` still falls
//! back to the first state.

use pdf2::{Document, MutableDocument, Object, ObjectId};
use pdf2_render::{RenderOptions, RenderedPage, render_page_number};

fn fixture(name: &str) -> Vec<u8> {
    std::fs::read(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../tests/fixtures")
            .join(name),
    )
    .expect("fixture")
}

fn render(bytes: &[u8]) -> RenderedPage {
    let document = Document::open(bytes).expect("open");
    render_page_number(&document, 0, &RenderOptions::default()).expect("render")
}

fn stream(dict: &str, content: &str) -> String {
    format!(
        "<< {dict} /Length {} >>\nstream\n{content}\nendstream",
        content.len()
    )
}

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
fn flatten_keeps_annotation_whose_as_names_no_state() {
    let source = fixture("annotation-missing-state.pdf");
    let before = render(&source);
    assert_eq!(
        before.canvas.pixel(40, 160),
        Some([255, 255, 255, 255]),
        "/AS /Missing draws nothing"
    );
    let mut edit = MutableDocument::new(Document::open(source).expect("open"));
    assert_eq!(
        edit.flatten_page_annotations(0).expect("flatten"),
        2,
        "only /AS /On and /AS /Off have selected appearances to flatten"
    );
    let flattened = edit.save_incremental().expect("save");
    let reopened = Document::open(&flattened[..]).expect("reopen");
    assert_eq!(
        reopened
            .page_annotation_appearance_states(0)
            .expect("states"),
        vec![Some("Missing".to_owned())],
        "the /AS /Missing annotation remains in /Annots"
    );
    let page = reopened.page(0).expect("page");
    let page_dict = reopened
        .get_object(page.id.expect("page id"))
        .expect("page object");
    let annots = page_dict
        .as_dict()
        .and_then(|dict| dict.get(b"Annots"))
        .and_then(Object::as_array)
        .expect("/Annots array");
    assert_eq!(annots, &[Object::Reference(ObjectId::new(7, 0))]);
    let after = render(&flattened);
    assert_eq!(
        after.canvas.pixel(40, 160),
        Some([255, 255, 255, 255]),
        "flattening did not bake an appearance for /AS /Missing"
    );
    assert_eq!(before.canvas.pixels(), after.canvas.pixels());
}

#[test]
fn flatten_falls_back_to_first_state_only_when_as_is_absent_or_not_a_name() {
    let states = "/AP << /N << /On 8 0 R /Off 9 0 R >> >>";
    let source = build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 150 100] /Contents 7 0 R \
         /Annots [4 0 R 5 0 R 6 0 R] >>"
            .to_owned(),
        format!("<< /Type /Annot /Subtype /Square /Rect [10 20 40 70] {states} >>"),
        format!("<< /Type /Annot /Subtype /Square /Rect [50 20 80 70] /AS (On) {states} >>"),
        format!("<< /Type /Annot /Subtype /Square /Rect [90 20 120 70] /AS /Missing {states} >>"),
        stream("", ""),
        stream(
            "/Type /XObject /Subtype /Form /BBox [0 0 10 10]",
            "0 1 0 rg 0 0 10 10 re f",
        ),
        stream(
            "/Type /XObject /Subtype /Form /BBox [0 0 10 10]",
            "1 0 0 rg 0 0 10 10 re f",
        ),
    ]);
    let before = render(&source);
    assert_eq!(before.canvas.pixel(25, 55), Some([0, 255, 0, 255]));
    assert_eq!(before.canvas.pixel(65, 55), Some([0, 255, 0, 255]));
    assert_eq!(
        before.canvas.pixel(105, 55),
        Some([255, 255, 255, 255]),
        "/AS /Missing draws nothing"
    );
    let mut edit = MutableDocument::new(Document::open(source).expect("open"));
    assert_eq!(
        edit.flatten_page_annotations(0).expect("flatten"),
        2,
        "absent and non-name /AS entries flatten using the first state"
    );
    let flattened = edit.save_incremental().expect("save");
    let reopened = Document::open(&flattened[..]).expect("reopen");
    assert_eq!(
        reopened
            .page_annotation_appearance_states(0)
            .expect("states"),
        vec![Some("Missing".to_owned())]
    );
    let after = render(&flattened);
    assert_eq!(before.canvas.pixels(), after.canvas.pixels());
}
