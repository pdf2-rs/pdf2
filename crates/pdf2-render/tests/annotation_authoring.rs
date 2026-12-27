//! Rendering and flattening tests for authored annotations.

use pdf2::{Document, MutableDocument, Object, ObjectId, Rect};
use pdf2_render::{RenderOptions, RenderedPage, render_page_number};

#[derive(Default)]
struct Pdf {
    objects: Vec<String>,
}

impl Pdf {
    fn obj(&mut self, body: impl Into<String>) -> ObjectId {
        let id = self.objects.len() as u32 + 1;
        self.objects.push(body.into());
        ObjectId::new(id, 0)
    }

    fn stream(&mut self, dict: &str, content: &str) -> ObjectId {
        self.obj(format!(
            "<< {dict} /Length {} >>\nstream\n{content}\nendstream",
            content.len()
        ))
    }

    fn finish(self) -> Vec<u8> {
        let mut out = b"%PDF-2.0\n".to_vec();
        let mut offsets = Vec::with_capacity(self.objects.len());
        for (index, body) in self.objects.iter().enumerate() {
            offsets.push(out.len());
            out.extend_from_slice(format!("{} 0 obj\n{body}\nendobj\n", index + 1).as_bytes());
        }
        let xref = out.len();
        out.extend_from_slice(
            format!("xref\n0 {}\n0000000000 65535 f \n", self.objects.len() + 1).as_bytes(),
        );
        for offset in offsets {
            out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
        }
        out.extend_from_slice(
            format!(
                "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
                self.objects.len() + 1
            )
            .as_bytes(),
        );
        out
    }
}

fn blank_pdf() -> Vec<u8> {
    let mut pdf = Pdf::default();
    pdf.obj("<< /Type /Catalog /Pages 2 0 R >>");
    pdf.obj("<< /Type /Pages /Kids [3 0 R] /Count 1 >>");
    pdf.obj("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 320 320] /Resources << >> >>");
    pdf.finish()
}

fn authored_pdf() -> Vec<u8> {
    let mut edit = MutableDocument::new(Document::open(blank_pdf()).expect("blank pdf"));
    edit.add_highlight_annotation(
        0,
        Rect::new(10.0, 250.0, 80.0, 280.0),
        [1.0, 0.0, 0.0],
        Some("highlight"),
    )
    .expect("highlight");
    edit.add_underline_annotation(
        0,
        Rect::new(100.0, 250.0, 180.0, 280.0),
        [0.0, 0.0, 1.0],
        None,
    )
    .expect("underline");
    edit.add_strikeout_annotation(
        0,
        Rect::new(200.0, 250.0, 280.0, 280.0),
        [0.0, 0.5, 0.0],
        None,
    )
    .expect("strikeout");
    edit.add_text_annotation(
        0,
        Rect::new(10.0, 190.0, 50.0, 230.0),
        "sticky",
        [1.0, 0.8, 0.0],
    )
    .expect("text");
    edit.add_free_text_annotation(
        0,
        Rect::new(80.0, 190.0, 220.0, 230.0),
        "Hello PDF",
        12.0,
        [0.1, 0.2, 0.3],
    )
    .expect("free text");
    edit.add_square_annotation(
        0,
        Rect::new(230.0, 190.0, 290.0, 230.0),
        [0.0, 0.0, 1.0],
        None,
        2.0,
    )
    .expect("square");
    edit.add_circle_annotation(
        0,
        Rect::new(10.0, 120.0, 80.0, 180.0),
        [0.0, 1.0, 0.0],
        Some([1.0, 1.0, 0.0]),
        2.0,
    )
    .expect("circle");
    edit.add_line_annotation(0, (100.0, 120.0), (200.0, 160.0), [0.5, 0.0, 0.5], 3.0)
        .expect("line");
    edit.save_incremental().expect("save")
}

fn render(bytes: &[u8]) -> RenderedPage {
    let document = Document::open(bytes).expect("open");
    render_page_number(&document, 0, &RenderOptions::default()).expect("render")
}

fn has_ink_in(rendered: &RenderedPage, rect: Rect, page_height: f64) -> bool {
    let x0 = rect.x0.floor().max(0.0) as u32;
    let x1 = rect.x1.ceil().min(rendered.canvas.width() as f64) as u32;
    let y0 = (page_height - rect.y1).floor().max(0.0) as u32;
    let y1 = (page_height - rect.y0)
        .ceil()
        .min(rendered.canvas.height() as f64) as u32;
    for y in y0..y1 {
        for x in x0..x1 {
            if let Some(pixel) = rendered.canvas.pixel(x, y)
                && pixel != [255, 255, 255, 255]
            {
                return true;
            }
        }
    }
    false
}

#[test]
fn authored_annotations_paint_inside_their_rectangles() {
    let saved = authored_pdf();
    let rendered = render(&saved);
    assert_eq!(
        rendered.report.unsupported_total(),
        0,
        "generated appearances use only supported operators: {}",
        rendered.report
    );
    let regions = [
        ("highlight", Rect::new(10.0, 250.0, 80.0, 280.0)),
        ("underline", Rect::new(100.0, 250.0, 180.0, 280.0)),
        ("strikeout", Rect::new(200.0, 250.0, 280.0, 280.0)),
        ("text", Rect::new(10.0, 190.0, 50.0, 230.0)),
        ("free text", Rect::new(80.0, 190.0, 220.0, 230.0)),
        ("square", Rect::new(230.0, 190.0, 290.0, 230.0)),
        ("circle", Rect::new(10.0, 120.0, 80.0, 180.0)),
        ("line", Rect::new(90.0, 110.0, 210.0, 170.0)),
    ];
    for (name, rect) in regions {
        assert!(has_ink_in(&rendered, rect, 320.0), "{name} drew no ink");
    }
    assert!(
        !has_ink_in(&rendered, Rect::new(0.0, 0.0, 320.0, 100.0), 320.0),
        "blank area stayed blank"
    );
}

#[test]
fn flatten_is_pixel_identical_and_empties_annots() {
    let authored = authored_pdf();
    let before = render(&authored);
    let mut edit = MutableDocument::new(Document::open(&authored[..]).expect("open"));
    assert_eq!(edit.flatten_page_annotations(0).expect("flatten"), 8);
    let flattened = edit.save_incremental().expect("save");
    let reopened = Document::open(&flattened[..]).expect("reopen");
    let page = reopened.page(0).expect("page");
    assert_eq!(reopened.annotations_on(&page).expect("annots").len(), 0);
    let page_dict = reopened
        .get_object(page.id.expect("page id"))
        .expect("page object");
    assert!(
        page_dict
            .as_dict()
            .expect("page dict")
            .get(b"Annots")
            .is_none(),
        "/Annots removed when every entry was flattened"
    );
    let after = render(&flattened);
    assert_eq!(before.canvas.pixels(), after.canvas.pixels());
    let mut again = MutableDocument::new(reopened);
    assert_eq!(again.flatten_all_annotations().expect("flatten all"), 0);
}

#[test]
fn hidden_and_appearance_less_annotations_stay() {
    let mut pdf = Pdf::default();
    pdf.obj("<< /Type /Catalog /Pages 2 0 R >>");
    pdf.obj("<< /Type /Pages /Kids [3 0 R] /Count 1 >>");
    pdf.obj(
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 8 0 R \
         /Annots [4 0 R 5 0 R 6 0 R] >>",
    );
    pdf.obj(
        "<< /Type /Annot /Subtype /Square /Rect [10 10 30 30] /F 4 \
         /AP << /N 7 0 R >> >>",
    );
    pdf.obj(
        "<< /Type /Annot /Subtype /Square /Rect [40 10 60 30] /F 2 \
         /AP << /N 7 0 R >> >>",
    );
    pdf.obj(
        "<< /Type /Annot /Subtype /Link /Rect [70 10 90 30] \
         /A << /S /URI /URI (https://example.com) >> >>",
    );
    pdf.stream(
        "/Type /XObject /Subtype /Form /BBox [0 0 20 20]",
        "1 0 0 rg 0 0 20 20 re f",
    );
    pdf.stream("", "");
    let source = pdf.finish();
    let before = render(&source);
    let mut edit = MutableDocument::new(Document::open(&source[..]).expect("open"));
    assert_eq!(edit.flatten_page_annotations(0).expect("flatten"), 1);
    let flattened = edit.save_incremental().expect("save");
    let reopened = Document::open(&flattened[..]).expect("reopen");
    let annotations = reopened.annotations().expect("annotations");
    assert_eq!(annotations.len(), 2);
    let subtypes: Vec<&str> = annotations
        .iter()
        .map(|(_, annotation)| annotation.subtype.as_str())
        .collect();
    assert_eq!(subtypes, vec!["Square", "Link"]);
    assert_eq!(
        annotations[0].1.flags, 2,
        "hidden annotation was not flattened"
    );
    let after = render(&flattened);
    assert_eq!(before.canvas.pixels(), after.canvas.pixels());
}

#[test]
fn flatten_removes_direct_annotations_and_updates_indirect_resources() {
    let mut pdf = Pdf::default();
    pdf.obj("<< /Type /Catalog /Pages 2 0 R >>");
    pdf.obj("<< /Type /Pages /Kids [3 0 R] /Count 1 >>");
    pdf.obj(
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 4 0 R \
         /Resources 5 0 R /Annots [<< /Type /Annot /Subtype /Square \
         /Rect [40 40 80 80] /F 4 /AP << /N 7 0 R >> >>] >>",
    );
    pdf.stream("", "/Existing Do");
    pdf.obj("<< /XObject 8 0 R >>");
    pdf.stream(
        "/Type /XObject /Subtype /Form /BBox [0 0 30 30]",
        "0 0 1 rg 0 0 30 30 re f",
    );
    pdf.stream(
        "/Type /XObject /Subtype /Form /BBox [0 0 40 40]",
        "1 0 0 rg 0 0 40 40 re f",
    );
    pdf.obj("<< /Existing 6 0 R >>");
    let source = pdf.finish();
    let before = render(&source);
    let mut edit = MutableDocument::new(Document::open(&source[..]).expect("open"));
    assert_eq!(edit.flatten_page_annotations(0).expect("flatten"), 1);
    let flattened = edit.save_incremental().expect("save");
    let reopened = Document::open(&flattened[..]).expect("reopen");
    assert_eq!(reopened.annotations().expect("annotations").len(), 0);
    let xobjects = reopened
        .get_object(ObjectId::new(8, 0))
        .expect("indirect /XObject dictionary");
    let xobjects = xobjects.as_dict().expect("dictionary");
    assert!(xobjects.contains_key(b"Existing"));
    assert!(xobjects.contains_key(b"Pdf2Flat0"));
    let after = render(&flattened);
    assert_eq!(before.canvas.pixels(), after.canvas.pixels());
}

#[test]
fn flatten_all_visits_every_page() {
    let mut edit = MutableDocument::new(Document::open(blank_pdf()).expect("blank pdf"));
    edit.add_highlight_annotation(
        0,
        Rect::new(10.0, 250.0, 80.0, 280.0),
        [1.0, 0.0, 0.0],
        None,
    )
    .expect("page 0 annotation");
    edit.add_page(b"").expect("second page");
    edit.add_highlight_annotation(
        1,
        Rect::new(10.0, 250.0, 80.0, 280.0),
        [0.0, 1.0, 0.0],
        None,
    )
    .expect("page 1 annotation");
    let saved = edit.save_incremental().expect("save");
    let mut flatten = MutableDocument::new(Document::open(&saved[..]).expect("open"));
    assert_eq!(flatten.flatten_all_annotations().expect("flatten all"), 2);
    let flattened = flatten.save_incremental().expect("save flattened");
    let reopened = Document::open(&flattened[..]).expect("reopen");
    assert_eq!(reopened.annotations().expect("annotations").len(), 0);
}

#[test]
fn a_widget_appearance_is_flattened_and_its_form_entry_pruned() {
    let mut pdf = Pdf::default();
    pdf.obj("<< /Type /Catalog /Pages 2 0 R /AcroForm 5 0 R >>");
    pdf.obj("<< /Type /Pages /Kids [3 0 R] /Count 1 >>");
    pdf.obj(
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Annots [4 0 R] \
         /Contents 8 0 R >>",
    );
    pdf.obj(
        "<< /Type /Annot /Subtype /Widget /T /Agree /FT /Btn /Rect [20 20 60 60] \
         /F 4 /AS /On /AP << /N << /On 6 0 R /Off 7 0 R >> >> >>",
    );
    pdf.obj("<< /Fields [4 0 R] >>");
    pdf.stream(
        "/Type /XObject /Subtype /Form /BBox [0 0 40 40]",
        "0 1 0 rg 0 0 40 40 re f",
    );
    pdf.stream(
        "/Type /XObject /Subtype /Form /BBox [0 0 40 40]",
        "0.5 0.5 0.5 rg 0 0 40 40 re f",
    );
    pdf.stream("", "");
    let source = pdf.finish();
    let before = render(&source);
    assert_eq!(
        before.canvas.pixel(40, 60),
        Some([0, 255, 0, 255]),
        "the /On appearance is selected"
    );
    let mut edit = MutableDocument::new(Document::open(&source[..]).expect("open"));
    assert_eq!(edit.flatten_page_annotations(0).expect("flatten"), 1);
    let flattened = edit.save_incremental().expect("save");
    let reopened = Document::open(&flattened[..]).expect("reopen");
    assert_eq!(reopened.annotations().expect("annotations").len(), 0);
    let acro = reopened
        .get_object(ObjectId::new(5, 0))
        .expect("AcroForm object");
    let fields = acro
        .as_dict()
        .and_then(|dict| dict.get(b"Fields"))
        .and_then(Object::as_array)
        .expect("/Fields array");
    assert!(fields.is_empty(), "the flattened leaf widget was pruned");
    let after = render(&flattened);
    assert_eq!(before.canvas.pixels(), after.canvas.pixels());
}

#[test]
fn flatten_uses_first_recognized_annotation_blend_mode() {
    let source = std::fs::read(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../tests/fixtures/annotation-bm-array.pdf"),
    )
    .expect("fixture");
    let before = render(&source);
    assert_eq!(
        before.canvas.pixel(100, 100),
        Some([0, 255, 0, 255]),
        "rendered /BM [/Bogus /Multiply] is green over yellow"
    );
    let mut edit = MutableDocument::new(Document::open(source).expect("open"));
    assert_eq!(edit.flatten_page_annotations(0).expect("flatten"), 1);
    let flattened = edit.save_incremental().expect("save");
    let reopened = Document::open(&flattened[..]).expect("reopen");
    assert_eq!(reopened.annotations().expect("annotations").len(), 0);
    let after = render(&flattened);
    assert_eq!(
        after.canvas.pixel(100, 100),
        Some([0, 255, 0, 255]),
        "flattened annotation keeps Multiply green"
    );
    assert_eq!(before.canvas.pixels(), after.canvas.pixels());
}

#[test]
fn flatten_resolves_indirect_bm_array_entries_and_unknown_modes() {
    let cyan = "0 1 1 rg 0 0 10 10 re f";
    let mut pdf = Pdf::default();
    pdf.obj("<< /Type /Catalog /Pages 2 0 R >>");
    pdf.obj("<< /Type /Pages /Kids [3 0 R] /Count 1 >>");
    pdf.obj(
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Contents 4 0 R \
         /Annots [6 0 R 7 0 R 8 0 R] >>",
    );
    pdf.stream("", "1 1 0 rg 0 0 200 100 re f");
    pdf.stream("/Type /XObject /Subtype /Form /BBox [0 0 10 10]", cyan);
    pdf.obj(
        "<< /Type /Annot /Subtype /Square /Rect [10 20 40 80] \
         /BM [9 0 R 10 0 R] /AP << /N 5 0 R >> >>",
    );
    pdf.obj(
        "<< /Type /Annot /Subtype /Square /Rect [80 20 110 80] \
         /BM [/Normal /Multiply] /AP << /N 5 0 R >> >>",
    );
    pdf.obj(
        "<< /Type /Annot /Subtype /Square /Rect [150 20 180 80] \
         /BM [/Bogus] /AP << /N 5 0 R >> >>",
    );
    pdf.obj("/Bogus");
    pdf.obj("/Multiply");
    let source = pdf.finish();
    let before = render(&source);
    assert_eq!(
        before.canvas.pixel(25, 50),
        Some([0, 255, 0, 255]),
        "indirect array entry /Multiply is recognized"
    );
    assert_eq!(
        before.canvas.pixel(95, 50),
        Some([0, 255, 255, 255]),
        "first recognized mode /Normal stops the scan"
    );
    assert_eq!(
        before.canvas.pixel(165, 50),
        Some([0, 255, 255, 255]),
        "an all-unknown array falls back to Normal"
    );
    let mut edit = MutableDocument::new(Document::open(source).expect("open"));
    assert_eq!(edit.flatten_page_annotations(0).expect("flatten"), 3);
    let flattened = edit.save_incremental().expect("save");
    let after = render(&flattened);
    assert_eq!(
        after.canvas.pixel(25, 50),
        Some([0, 255, 0, 255]),
        "flattened indirect /Multiply stays green"
    );
    assert_eq!(after.canvas.pixels(), before.canvas.pixels());
}

#[test]
fn flatten_preserves_annotation_opacity_and_blend_mode() {
    let red = "1 0 0 rg 0 0 10 10 re f";
    let cyan = "0 1 1 rg 0 0 10 10 re f";
    let mut pdf = Pdf::default();
    pdf.obj("<< /Type /Catalog /Pages 2 0 R >>");
    pdf.obj("<< /Type /Pages /Kids [3 0 R] /Count 1 >>");
    pdf.obj(
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 4 0 R \
         /Annots [5 0 R 6 0 R] >>",
    );
    pdf.stream("", "1 1 0 rg 0 0 100 200 re f");
    pdf.obj(
        "<< /Type /Annot /Subtype /Square /Rect [120 60 180 140] /CA 0.5 \
         /AP << /N 7 0 R >> >>",
    );
    pdf.obj(
        "<< /Type /Annot /Subtype /Square /Rect [20 60 80 140] /BM /Multiply \
         /AP << /N 8 0 R >> >>",
    );
    pdf.stream("/Type /XObject /Subtype /Form /BBox [0 0 10 10]", red);
    pdf.stream("/Type /XObject /Subtype /Form /BBox [0 0 10 10]", cyan);
    let source = pdf.finish();
    let before = render(&source);
    assert_eq!(
        before.canvas.pixel(150, 100),
        Some([255, 128, 128, 255]),
        "the /CA 0.5 red appearance is half transparent"
    );
    assert_eq!(
        before.canvas.pixel(50, 100),
        Some([0, 255, 0, 255]),
        "the /BM /Multiply cyan appearance blends with the yellow page"
    );

    let mut edit = MutableDocument::new(Document::open(source).expect("open"));
    assert_eq!(edit.flatten_page_annotations(0).expect("flatten"), 2);
    let flattened = edit.save_incremental().expect("save");
    let after = render(&flattened);
    assert_eq!(
        after.canvas.pixels(),
        before.canvas.pixels(),
        "flattening preserves annotation opacity and blend mode"
    );
}
