//! Per-layer optional-content overrides (8.11): the public override API on top
//! of the document's default `/D` configuration, threaded through marked
//! content, membership dictionaries, XObjects and annotations.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use pdf2::{Document, ObjectId};
use pdf2_render::{
    IMAGE_CACHE_BUDGET_BYTES, ImageCache, OptionalContentOverride, RenderOptions, RenderedPage,
    render_page, render_page_number_traced, render_page_number_with_override,
    render_page_number_with_override_cached, render_page_traced,
};

const WHITE: [u8; 3] = [255, 255, 255];
const RED: [u8; 3] = [255, 0, 0];
const GREEN: [u8; 3] = [0, 255, 0];
const BLUE: [u8; 3] = [0, 0, 255];
const YELLOW: [u8; 3] = [255, 255, 0];
const MAGENTA: [u8; 3] = [255, 0, 255];

fn repo(relative: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(relative)
}

fn fixture_document() -> Document {
    let bytes = std::fs::read(repo("tests/fixtures/optional-content.pdf")).expect("fixture");
    Document::open(bytes).expect("open")
}

fn render_fixture(overrides: Option<&OptionalContentOverride>) -> RenderedPage {
    let document = fixture_document();
    let options = RenderOptions::default();
    match overrides {
        Some(overrides) => {
            render_page_number_with_override(&document, 0, &options, overrides).expect("render")
        }
        None => pdf2_render::render_page_number(&document, 0, &options).expect("render"),
    }
}

fn pdf(catalog_extra: &str, page_extra: &str, content: &str, extras: &[String]) -> Vec<u8> {
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::new();
    let mut object = |number: usize, body: &[u8], out: &mut Vec<u8>| {
        offsets.push((number, out.len()));
        out.extend_from_slice(format!("{number} 0 obj\n").as_bytes());
        out.extend_from_slice(body);
        out.extend_from_slice(b"\nendobj\n");
    };
    object(
        1,
        format!("<< /Type /Catalog /Pages 2 0 R {catalog_extra} >>").as_bytes(),
        &mut out,
    );
    object(2, b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>", &mut out);
    let page = format!(
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 4 0 R{page_extra} >>"
    );
    object(3, page.as_bytes(), &mut out);
    object(
        4,
        format!(
            "<< /Length {} >>\nstream\n{}\nendstream",
            content.len(),
            content
        )
        .as_bytes(),
        &mut out,
    );
    for (index, body) in extras.iter().enumerate() {
        object(5 + index, body.as_bytes(), &mut out);
    }
    let xref = out.len();
    let size = 5 + extras.len();
    out.extend_from_slice(format!("xref\n0 {size}\n0000000000 65535 f \n").as_bytes());
    for number in 1..size {
        match offsets.iter().find(|(n, _)| *n == number) {
            Some((_, offset)) => {
                out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
            }
            None => out.extend_from_slice(b"0000000000 00000 f \n"),
        }
    }
    out.extend_from_slice(
        format!("trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n").as_bytes(),
    );
    out
}

fn render_pdf(
    catalog_extra: &str,
    page_extra: &str,
    content: &str,
    extras: &[String],
    overrides: Option<&OptionalContentOverride>,
) -> RenderedPage {
    let document = Document::open(pdf(catalog_extra, page_extra, content, extras)).expect("open");
    let options = RenderOptions::default();
    match overrides {
        Some(overrides) => {
            render_page_number_with_override(&document, 0, &options, overrides).expect("render")
        }
        None => pdf2_render::render_page_number(&document, 0, &options).expect("render"),
    }
}

fn pixel(rendered: &RenderedPage, x: u32, y: u32) -> [u8; 3] {
    let [r, g, b, a] = rendered.canvas.pixel(x, y).expect("in bounds");
    assert_eq!(a, 255);
    [r, g, b]
}

#[test]
fn default_configuration_and_empty_override_are_byte_identical() {
    let document = fixture_document();
    let page = document.page(0).expect("page");
    let options = RenderOptions::default();
    let default = pdf2_render::render_page_number(&document, 0, &options).expect("render");
    let empty =
        render_page_number_with_override(&document, 0, &options, &OptionalContentOverride::new())
            .expect("render");
    let page_render = render_page(&document, &page, &options).expect("render");
    let traced = render_page_number_traced(&document, 0, &options).expect("traced");
    let page_traced = render_page_traced(&document, &page, &options).expect("traced");
    assert_eq!(default.canvas.pixels(), empty.canvas.pixels());
    assert_eq!(default.canvas.pixels(), page_render.canvas.pixels());
    assert_eq!(default.canvas.pixels(), traced.page.canvas.pixels());
    assert_eq!(default.canvas.pixels(), page_traced.page.canvas.pixels());
    assert_eq!(default.report.to_string(), "all operators supported");
    assert_eq!(
        pixel(&default, 50, 150),
        RED,
        "visible layer marked content"
    );
    assert_eq!(
        pixel(&default, 130, 150),
        WHITE,
        "hidden layer marked content"
    );
    assert_eq!(pixel(&default, 50, 60), GREEN, "visible Form XObject");
    assert_eq!(pixel(&default, 130, 60), WHITE, "hidden Form XObject");
}

#[test]
fn forcing_hidden_layer_visible_shows_its_content_and_form() {
    let by_id = OptionalContentOverride::new().show_group(ObjectId::new(6, 0));
    let rendered = render_fixture(Some(&by_id));
    assert_eq!(pixel(&rendered, 50, 150), RED);
    assert_eq!(
        pixel(&rendered, 130, 150),
        BLUE,
        "hidden marked content shown"
    );
    assert_eq!(pixel(&rendered, 50, 60), GREEN);
    assert_eq!(
        pixel(&rendered, 130, 60),
        YELLOW,
        "hidden Form XObject shown"
    );

    let by_name = OptionalContentOverride::new().show_name("Hidden Layer");
    let named = render_fixture(Some(&by_name));
    assert_eq!(rendered.canvas.pixels(), named.canvas.pixels());
}

#[test]
fn hiding_visible_layer_hides_its_content_and_form() {
    let by_id = OptionalContentOverride::new().hide_group(ObjectId::new(5, 0));
    let rendered = render_fixture(Some(&by_id));
    for (x, y, what) in [
        (50, 150, "visible marked content"),
        (130, 150, "default hidden marked content"),
        (50, 60, "visible Form XObject"),
        (130, 60, "default hidden Form XObject"),
    ] {
        assert_eq!(pixel(&rendered, x, y), WHITE, "{what}");
    }

    let by_name = OptionalContentOverride::new().hide_name("Visible Layer");
    let named = render_fixture(Some(&by_name));
    assert_eq!(rendered.canvas.pixels(), named.canvas.pixels());
}

#[test]
fn multiple_overrides_apply_in_order_and_show_both_layers() {
    let swapped = OptionalContentOverride::new()
        .hide_group(ObjectId::new(5, 0))
        .show_group(ObjectId::new(6, 0));
    let rendered = render_fixture(Some(&swapped));
    assert_eq!(pixel(&rendered, 50, 150), WHITE);
    assert_eq!(pixel(&rendered, 130, 150), BLUE);
    assert_eq!(pixel(&rendered, 50, 60), WHITE);
    assert_eq!(pixel(&rendered, 130, 60), YELLOW);

    let both = OptionalContentOverride::new()
        .show_name("Visible Layer")
        .show_name("Hidden Layer");
    let rendered = render_fixture(Some(&both));
    assert_eq!(pixel(&rendered, 50, 150), RED);
    assert_eq!(pixel(&rendered, 130, 150), BLUE);
    assert_eq!(pixel(&rendered, 50, 60), GREEN);
    assert_eq!(pixel(&rendered, 130, 60), YELLOW);

    // A later rule for the same group wins.
    let later_hides = OptionalContentOverride::new()
        .show_group(ObjectId::new(6, 0))
        .hide_name("Hidden Layer");
    let rendered = render_fixture(Some(&later_hides));
    assert_eq!(pixel(&rendered, 130, 150), WHITE);
    assert_eq!(pixel(&rendered, 130, 60), WHITE);

    let later_shows = OptionalContentOverride::new()
        .hide_name("Hidden Layer")
        .show_group(ObjectId::new(6, 0));
    let rendered = render_fixture(Some(&later_shows));
    assert_eq!(pixel(&rendered, 130, 150), BLUE);
    assert_eq!(pixel(&rendered, 130, 60), YELLOW);
}

#[test]
fn cached_override_render_is_byte_identical_to_the_uncached_one() {
    let document = fixture_document();
    let options = RenderOptions::default();
    let overrides = OptionalContentOverride::new()
        .hide_name("Visible Layer")
        .show_name("Hidden Layer");
    let uncached = render_page_number_with_override(&document, 0, &options, &overrides)
        .expect("uncached render");
    let cache = Rc::new(RefCell::new(ImageCache::new(IMAGE_CACHE_BUDGET_BYTES)));
    let cached =
        render_page_number_with_override_cached(&document, 0, &options, &overrides, &cache)
            .expect("cached render");
    assert_eq!(uncached.canvas.pixels(), cached.canvas.pixels());
    assert_eq!(pixel(&cached, 130, 150), BLUE);
    assert_eq!(pixel(&cached, 50, 150), WHITE);
}

#[test]
fn membership_arrays_and_direct_groups_follow_member_overrides() {
    let catalog = "/OCProperties << /OCGs [5 0 R 6 0 R] \
        /D << /BaseState /ON /ON [5 0 R] /OFF [6 0 R] >> >>";
    let content = "/P << /OC << /Type /OCMD /OCGs [5 0 R 6 0 R] /P /AllOn >> >> BDC\n\
        1 0 0 rg 0 80 20 20 re f EMC\n\
        /P << /OC << /Type /OCMD /OCGs [5 0 R 6 0 R] /P /AllOff >> >> BDC\n\
        0 0 1 rg 20 80 20 20 re f EMC\n\
        /P << /OC [5 0 R 6 0 R] >> BDC\n\
        0 1 0 rg 40 80 20 20 re f EMC\n\
        /P << /OC << /Type /OCG /Name (Hidden Layer) >> >> BDC\n\
        1 1 0 rg 60 80 20 20 re f EMC\n\
        /P << /OC << /Type /OCG /Name (Visible Layer) >> >> BDC\n\
        1 0 1 rg 80 80 20 20 re f EMC";
    let extras = [
        "<< /Type /OCG /Name (Visible Layer) >>".to_owned(),
        "<< /Type /OCG /Name (Hidden Layer) >>".to_owned(),
    ];
    let probe = |rendered: &RenderedPage| {
        [
            pixel(rendered, 10, 10),
            pixel(rendered, 30, 10),
            pixel(rendered, 50, 10),
            pixel(rendered, 70, 10),
            pixel(rendered, 90, 10),
        ]
    };

    let default = render_pdf(catalog, "", content, &extras, None);
    assert_eq!(probe(&default), [WHITE, WHITE, WHITE, WHITE, MAGENTA]);

    let show_hidden = OptionalContentOverride::new().show_group(ObjectId::new(6, 0));
    let rendered = render_pdf(catalog, "", content, &extras, Some(&show_hidden));
    assert_eq!(probe(&rendered), [RED, WHITE, GREEN, YELLOW, MAGENTA]);

    let hide_visible = OptionalContentOverride::new().hide_group(ObjectId::new(5, 0));
    let rendered = render_pdf(catalog, "", content, &extras, Some(&hide_visible));
    assert_eq!(probe(&rendered), [WHITE, BLUE, WHITE, WHITE, WHITE]);

    let both = OptionalContentOverride::new()
        .hide_group(ObjectId::new(5, 0))
        .show_group(ObjectId::new(6, 0));
    let rendered = render_pdf(catalog, "", content, &extras, Some(&both));
    assert_eq!(probe(&rendered), [WHITE, WHITE, WHITE, YELLOW, WHITE]);
}

#[test]
fn forms_images_and_annotations_follow_overrides() {
    let catalog = "/OCProperties << /OCGs [5 0 R 6 0 R] \
        /D << /BaseState /ON /ON [5 0 R] /OFF [6 0 R] >> >>";
    let page = " /Resources << /XObject << /VisibleForm 8 0 R /HiddenForm 7 0 R \
        /HiddenImage 12 0 R >> >> /Annots [9 0 R 10 0 R]";
    let content = "q 1 0 0 1 0 70 cm /VisibleForm Do Q\n\
        q 1 0 0 1 30 70 cm /HiddenForm Do Q\n\
        q 20 0 0 20 70 70 cm /HiddenImage Do Q";
    let hidden_form = "0 0 1 rg 0 0 20 20 re f";
    let visible_form = "1 0 0 rg 0 0 20 20 re f";
    let extras = [
        "<< /Type /OCG /Name (Visible Layer) >>".to_owned(),
        "<< /Type /OCG /Name (Hidden Layer) >>".to_owned(),
        format!(
            "<< /Type /XObject /Subtype /Form /BBox [0 0 20 20] /OC 6 0 R \
             /Resources << >> /Length {} >>\nstream\n{hidden_form}\nendstream",
            hidden_form.len()
        ),
        format!(
            "<< /Type /XObject /Subtype /Form /BBox [0 0 20 20] /OC 5 0 R \
             /Resources << >> /Length {} >>\nstream\n{visible_form}\nendstream",
            visible_form.len()
        ),
        "<< /Type /Annot /Subtype /Square /Rect [10 10 30 30] /OC 6 0 R \
            /AP << /N 11 0 R >> >>"
            .to_owned(),
        "<< /Type /Annot /Subtype /Square /Rect [40 10 60 30] /OC 5 0 R \
            /AP << /N 11 0 R >> >>"
            .to_owned(),
        format!(
            "<< /Type /XObject /Subtype /Form /BBox [0 0 20 20] \
             /Resources << >> /Length {} >>\nstream\n{visible_form}\nendstream",
            visible_form.len()
        ),
        "<< /Type /XObject /Subtype /Image /Width 2 /Height 2 /ColorSpace /DeviceRGB \
            /BitsPerComponent 8 /Filter /ASCIIHexDecode /OC 6 0 R /Length 25 >>\n\
            stream\n00ff0000ff0000ff0000ff00>\nendstream"
            .to_owned(),
    ];
    let probe = |rendered: &RenderedPage| {
        [
            pixel(rendered, 10, 20),
            pixel(rendered, 40, 20),
            pixel(rendered, 80, 20),
            pixel(rendered, 20, 80),
            pixel(rendered, 50, 80),
        ]
    };

    let default = render_pdf(catalog, page, content, &extras, None);
    assert_eq!(default.report.to_string(), "all operators supported");
    assert_eq!(probe(&default), [RED, WHITE, WHITE, WHITE, RED]);

    let show_hidden = OptionalContentOverride::new().show_name("Hidden Layer");
    let rendered = render_pdf(catalog, page, content, &extras, Some(&show_hidden));
    assert_eq!(probe(&rendered), [RED, BLUE, GREEN, RED, RED]);

    let hide_visible = OptionalContentOverride::new().hide_group(ObjectId::new(5, 0));
    let rendered = render_pdf(catalog, page, content, &extras, Some(&hide_visible));
    assert_eq!(probe(&rendered), [WHITE, WHITE, WHITE, WHITE, WHITE]);

    let both = OptionalContentOverride::new()
        .hide_group(ObjectId::new(5, 0))
        .show_group(ObjectId::new(6, 0));
    let rendered = render_pdf(catalog, page, content, &extras, Some(&both));
    assert_eq!(probe(&rendered), [WHITE, BLUE, GREEN, RED, WHITE]);
}

#[test]
fn dangling_references_stay_visible_with_overrides() {
    let catalog = "/OCProperties << /OCGs [5 0 R] /D << /BaseState /ON /OFF [5 0 R] >> >>";
    let page = " /Resources << /Properties << /Dangling 99 0 R >> >>";
    let content = "/P /Dangling BDC\n1 0 0 rg 0 80 20 20 re f EMC\n\
        /P << /OC 99 0 R >> BDC\n0 1 0 rg 20 80 20 20 re f EMC";
    let extras = ["<< /Type /OCG /Name (Hidden) >>".to_owned()];
    let override_hidden = OptionalContentOverride::new()
        .hide_group(ObjectId::new(99, 0))
        .hide_name("Missing");
    let rendered = render_pdf(catalog, page, content, &extras, Some(&override_hidden));
    assert_eq!(pixel(&rendered, 10, 10), RED, "missing property object");
    assert_eq!(pixel(&rendered, 30, 10), GREEN, "missing OCG reference");
}

#[test]
fn shared_names_are_overridden_together() {
    let catalog = "/OCProperties << /OCGs [5 0 R 6 0 R] \
        /D << /BaseState /ON /OFF [6 0 R] >> >>";
    let content = "/P << /OC << /Type /OCG /Name (Shared) >> >> BDC\n\
        1 0 0 rg 0 80 20 20 re f EMC\n\
        /P << /OC 5 0 R >> BDC\n0 1 0 rg 20 80 20 20 re f EMC\n\
        /P << /OC 6 0 R >> BDC\n0 0 1 rg 40 80 20 20 re f EMC";
    let extras = [
        "<< /Type /OCG /Name (Shared) >>".to_owned(),
        "<< /Type /OCG /Name (Shared) >>".to_owned(),
    ];
    let hide = OptionalContentOverride::new().hide_name("Shared");
    let rendered = render_pdf(catalog, "", content, &extras, Some(&hide));
    assert_eq!(pixel(&rendered, 10, 10), WHITE, "direct group");
    assert_eq!(pixel(&rendered, 30, 10), WHITE, "first group");
    assert_eq!(pixel(&rendered, 50, 10), WHITE, "second group");

    let show = OptionalContentOverride::new().show_name("Shared");
    let rendered = render_pdf(catalog, "", content, &extras, Some(&show));
    assert_eq!(pixel(&rendered, 10, 10), RED);
    assert_eq!(pixel(&rendered, 30, 10), GREEN);
    assert_eq!(pixel(&rendered, 50, 10), BLUE);
}

#[test]
fn direct_group_names_outside_the_declaration_follow_name_overrides() {
    let catalog = "/OCProperties << /OCGs [5 0 R] /D << /BaseState /ON >> >>";
    let content = "/P << /OC << /Type /OCG /Name (Loose) >> >> BDC\n\
        1 0 0 rg 0 80 20 20 re f EMC";
    let extras = ["<< /Type /OCG /Name (Declared) >>".to_owned()];
    let default = render_pdf(catalog, "", content, &extras, None);
    assert_eq!(pixel(&default, 10, 10), RED, "base state shows the group");

    let hide = OptionalContentOverride::new().hide_name("Loose");
    let rendered = render_pdf(catalog, "", content, &extras, Some(&hide));
    assert_eq!(pixel(&rendered, 10, 10), WHITE);

    let show = OptionalContentOverride::new()
        .hide_name("Loose")
        .show_name("Loose");
    let rendered = render_pdf(catalog, "", content, &extras, Some(&show));
    assert_eq!(pixel(&rendered, 10, 10), RED);
}
