//! Optional-content rendering (8.11): default configuration, named property
//! lists, direct groups, membership dictionaries and Form XObject `/OC`.

use std::path::{Path, PathBuf};

use pdf2::Document;
use pdf2_render::{RenderOptions, RenderedPage, render_page_number};

fn repo(relative: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(relative)
}

fn render_fixture(name: &str) -> RenderedPage {
    let bytes = std::fs::read(repo(&format!("tests/fixtures/{name}"))).expect("fixture");
    let document = Document::open(bytes).expect("open");
    render_page_number(&document, 0, &RenderOptions::default()).expect("render")
}

fn pdf(catalog_extra: &str, page_extra: &str, content: &str, extras: &[&str]) -> Vec<u8> {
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

fn render(bytes: Vec<u8>) -> RenderedPage {
    let document = Document::open(bytes).expect("open");
    render_page_number(&document, 0, &RenderOptions::default()).expect("render")
}

fn pixel(rendered: &RenderedPage, x: u32, y: u32) -> [u8; 3] {
    let [r, g, b, a] = rendered.canvas.pixel(x, y).expect("in bounds");
    assert_eq!(a, 255);
    [r, g, b]
}

const WHITE: [u8; 3] = [255, 255, 255];
const RED: [u8; 3] = [255, 0, 0];
const BLUE: [u8; 3] = [0, 0, 255];
const GREEN: [u8; 3] = [0, 255, 0];

#[test]
fn fixture_paints_visible_layers_and_skips_hidden_ones() {
    let rendered = render_fixture("optional-content.pdf");
    assert_eq!(
        rendered.report.to_string(),
        "all operators supported",
        "{}",
        rendered.report
    );
    // Red square in the visible group through a named property list.
    assert_eq!(pixel(&rendered, 50, 150), RED);
    // Blue square in the hidden group through a named direct OCG reference.
    assert_eq!(pixel(&rendered, 130, 150), WHITE);
    // Green Form XObject with `/OC` naming the visible group.
    assert_eq!(pixel(&rendered, 50, 60), GREEN);
    // Yellow Form XObject with `/OC` naming the hidden group.
    assert_eq!(pixel(&rendered, 130, 60), WHITE);
}

#[test]
fn named_properties_direct_groups_and_missing_references() {
    let catalog = "/OCProperties << /OCGs [5 0 R 6 0 R] \
        /D << /BaseState /ON /ON [5 0 R] /OFF [6 0 R] >> >>";
    let page = " /Resources << /Properties \
        << /Visible << /OC 5 0 R >> /Hidden 6 0 R >> >>";
    let content = "/P /Visible BDC\n1 0 0 rg 0 80 20 20 re f EMC\n\
        /P /Hidden BDC\n0 0 1 rg 20 80 20 20 re f EMC\n\
        /P /Missing BDC\n0 1 0 rg 40 80 20 20 re f EMC\n\
        /Dangling << /OC 99 0 R >> BDC\n1 1 0 rg 60 80 20 20 re f EMC";
    let extras = [
        "<< /Type /OCG /Name (Visible Layer) >>",
        "<< /Type /OCG /Name (Hidden Layer) >>",
    ];
    let rendered = render(pdf(catalog, page, content, &extras));
    assert_eq!(pixel(&rendered, 10, 10), RED, "visible property list");
    assert_eq!(pixel(&rendered, 30, 10), WHITE, "hidden direct OCG");
    assert_eq!(pixel(&rendered, 50, 10), GREEN, "missing property name");
    assert_eq!(pixel(&rendered, 70, 10), [255, 255, 0], "missing OCG ref");
}

#[test]
fn direct_ocg_dictionaries_membership_and_arrays() {
    let catalog = "/OCProperties << /OCGs [5 0 R 6 0 R] \
        /D << /BaseState /ON /ON [5 0 R] /OFF [6 0 R] >> >>";
    let content = "/P << /OC << /Type /OCG /Name (Visible Layer) >> >> BDC\n\
        1 0 0 rg 0 80 20 20 re f EMC\n\
        /P << /OC << /Type /OCG /Name (Hidden Layer) >> >> BDC\n\
        0 0 1 rg 20 80 20 20 re f EMC\n\
        /P << /OC << /Type /OCMD /OCGs [5 0 R 6 0 R] /P /AllOn >> >> BDC\n\
        0 1 0 rg 40 80 20 20 re f EMC\n\
        /P << /OC << /Type /OCMD /OCGs [5 0 R 6 0 R] /P /AnyOn >> >> BDC\n\
        1 0 0 rg 60 80 20 20 re f EMC\n\
        /P << /OC [5 0 R 6 0 R] >> BDC\n\
        0 0 1 rg 80 80 20 20 re f EMC";
    let extras = [
        "<< /Type /OCG /Name (Visible Layer) >>",
        "<< /Type /OCG /Name (Hidden Layer) >>",
    ];
    let rendered = render(pdf(catalog, "", content, &extras));
    assert_eq!(pixel(&rendered, 10, 10), RED, "direct visible OCG");
    assert_eq!(pixel(&rendered, 30, 10), WHITE, "direct hidden OCG");
    assert_eq!(pixel(&rendered, 50, 10), WHITE, "AllOn with one off");
    assert_eq!(pixel(&rendered, 70, 10), RED, "AnyOn with one on");
    assert_eq!(pixel(&rendered, 90, 10), WHITE, "OC array requires all on");
}

#[test]
fn nested_marked_content_and_artifact_actualtext_stay_balanced() {
    let catalog = "/OCProperties << /OCGs [5 0 R] \
        /D << /BaseState /ON /OFF [5 0 R] >> >>";
    let content = "q 0 0 1 rg\n\
        /P << /OC 5 0 R >> BDC\n\
        q 1 0 0 rg 0 0 20 20 re f Q\n\
        /Span << /ActualText (hidden) >> BDC\n\
        0 1 0 rg 0 0 20 20 re f EMC\n\
        /Artifact BMC\n1 0 0 rg 0 0 20 20 re f EMC\n\
        EMC\nQ\n\
        0 0 1 rg 10 10 20 20 re f\n\
        1 0 0 rg 40 80 20 20 re f\n\
        /Artifact << /ActualText (shown) >> BDC\n\
        0 1 0 rg 70 80 20 20 re f EMC";
    let extras = ["<< /Type /OCG /Name (Hidden) >>"];
    let rendered = render(pdf(catalog, "", content, &extras));
    assert_eq!(pixel(&rendered, 10, 90), WHITE, "hidden nested artwork");
    assert_eq!(pixel(&rendered, 20, 80), BLUE, "graphics state restored");
    assert_eq!(pixel(&rendered, 50, 10), RED, "content after EMC");
    assert_eq!(
        pixel(&rendered, 80, 10),
        GREEN,
        "visible Artifact/ActualText"
    );
}

#[test]
fn form_xobject_oc_hides_and_direct_dict_shows() {
    let catalog = "/OCProperties << /OCGs [5 0 R 6 0 R] \
        /D << /BaseState /ON /ON [5 0 R] /OFF [6 0 R] >> >>";
    let page = " /Resources << /XObject \
        << /Hidden 7 0 R /Direct 8 0 R /Dangling 9 0 R >> >>";
    let content = "q 1 0 0 1 0 80 cm /Hidden Do Q\n\
        q 1 0 0 1 30 80 cm /Direct Do Q\n\
        q 1 0 0 1 60 80 cm /Dangling Do Q";
    let extras = [
        "<< /Type /OCG /Name (Visible Layer) >>",
        "<< /Type /OCG /Name (Hidden Layer) >>",
        "<< /Type /XObject /Subtype /Form /BBox [0 0 20 20] /OC 6 0 R \
            /Resources << >> /Length 23 >>\nstream\n0 0 1 rg 0 0 20 20 re f\nendstream",
        "<< /Type /XObject /Subtype /Form /BBox [0 0 20 20] \
            /OC << /Type /OCG /Name (Visible Layer) >> \
            /Resources << >> /Length 23 >>\nstream\n0 1 0 rg 0 0 20 20 re f\nendstream",
        "<< /Type /XObject /Subtype /Form /BBox [0 0 20 20] /OC 99 0 R \
            /Resources << >> /Length 23 >>\nstream\n1 1 0 rg 0 0 20 20 re f\nendstream",
    ];
    let rendered = render(pdf(catalog, page, content, &extras));
    assert_eq!(pixel(&rendered, 10, 10), WHITE, "hidden form /OC ref");
    assert_eq!(pixel(&rendered, 40, 10), GREEN, "direct OCG dict on form");
    assert_eq!(pixel(&rendered, 70, 10), [255, 255, 0], "missing form OCG");
}

#[test]
fn annotation_oc_hides_under_the_default_configuration() {
    // 12.5.2: the annotation dictionary's `/OC` is consulted before drawing,
    // using the same default configuration as marked content (8.11). Hidden
    // groups and hidden membership dictionaries skip the annotation; a
    // dangling reference leaves it visible.
    let catalog = "/OCProperties << /OCGs [5 0 R 6 0 R] \
        /D << /BaseState /ON /ON [5 0 R] /OFF [6 0 R] >> >>";
    let page = " /Annots [10 0 R 11 0 R 12 0 R 13 0 R]";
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
        "<< /Type /OCG /Name (Visible Layer) >>",
        "<< /Type /OCG /Name (Hidden Layer) >>",
        blue_form.as_str(),
        red_form.as_str(),
        green_form.as_str(),
        "<< /Type /Annot /Subtype /Square /Rect [10 10 40 40] /OC 6 0 R /AP << /N 7 0 R >> >>",
        "<< /Type /Annot /Subtype /Square /Rect [55 10 85 40] /OC 5 0 R /AP << /N 8 0 R >> >>",
        "<< /Type /Annot /Subtype /Square /Rect [10 55 40 85] \
            /OC << /Type /OCMD /OCGs [5 0 R 6 0 R] /P /AllOn >> /AP << /N 9 0 R >> >>",
        "<< /Type /Annot /Subtype /Square /Rect [55 55 85 85] /OC 99 0 R /AP << /N 7 0 R >> >>",
    ];
    let rendered = render(pdf(catalog, page, "", &extras));
    assert_eq!(pixel(&rendered, 25, 75), WHITE, "hidden OCG annotation");
    assert_eq!(pixel(&rendered, 70, 75), RED, "visible OCG annotation");
    assert_eq!(pixel(&rendered, 25, 30), WHITE, "hidden OCMD annotation");
    assert_eq!(pixel(&rendered, 70, 30), BLUE, "dangling OC stays visible");
}
