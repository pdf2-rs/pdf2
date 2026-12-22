//! `/ExtGState` (8.4.5): constant alpha, the line state, and the honesty rule for
//! the parts this round does not implement.
//!
//! `tests/fixtures/alpha.pdf` is drawn so the arithmetic is checkable: 50 % red
//! over white is `(255, 128, 128)`, because the canvas blends
//! `source·alpha + destination·(1-alpha)`. A state that asks for something the
//! renderer cannot honour — a soft mask, a non-normal blend mode — keeps its `gs`
//! note instead of disappearing: silent success is the failure mode this codebase
//! keeps having to fix.

use std::path::{Path, PathBuf};

use pdf2::Document;
use pdf2_render::{RenderOptions, RenderedPage, render_page_number};

fn repo(relative: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(relative)
}

fn render(path: &str) -> RenderedPage {
    let bytes = std::fs::read(repo(path)).expect("fixture");
    let document = Document::open(bytes).expect("open");
    render_page_number(&document, 0, &RenderOptions::default()).expect("render")
}

fn pixel(rendered: &RenderedPage, x: u32, y: u32) -> [u8; 4] {
    rendered.canvas.pixel(x, y).expect("inside the canvas")
}

const WHITE: [u8; 4] = [255, 255, 255, 255];
const BLACK: [u8; 4] = [0, 0, 0, 255];
const RED: [u8; 4] = [255, 0, 0, 255];
const PINK: [u8; 4] = [255, 128, 128, 255];
const BLUE_HALF: [u8; 4] = [128, 128, 255, 255];
const MAGENTA: [u8; 4] = [255, 0, 255, 255];

#[test]
fn constant_alpha_reaches_the_fill() {
    let rendered = render("tests/fixtures/alpha.pdf");
    // `/ca 0.5` red over white.
    assert_eq!(pixel(&rendered, 50, 150), PINK);
    // The next `q` restores alpha to 1, so the same red is solid.
    assert_eq!(pixel(&rendered, 150, 150), RED);
    assert_eq!(
        rendered.report.to_string(),
        "all operators supported",
        "every state in this fixture is honoured: {}",
        rendered.report
    );
}

#[test]
fn constant_alpha_reaches_the_stroke() {
    let rendered = render("tests/fixtures/alpha.pdf");
    assert_eq!(pixel(&rendered, 100, 80), BLUE_HALF, "`/CA 0.5` blue");
}

#[test]
fn the_line_state_comes_from_the_dictionary() {
    let rendered = render("tests/fixtures/alpha.pdf");
    // `/D [[12 12] 0]`, `/LW 6`, butt caps on the top line: ink from x = 20 to
    // 32, a gap to 44, ink again. Round caps would close a 3/3 pattern entirely,
    // which is how this fixture first read as solid.
    assert_eq!(pixel(&rendered, 25, 40), BLACK);
    assert_eq!(pixel(&rendered, 38, 40), WHITE, "the dash gap");
    assert_eq!(pixel(&rendered, 50, 40), BLACK, "the next dash");
}

#[test]
fn a_soft_mask_of_none_is_not_a_mask() {
    // `cmykjpeg.pdf`'s state says `/SMask /None` — a writer's way of stating
    // "no mask" — so honouring its alpha must clear the note, not keep it. An
    // earlier round read the key's presence as a mask and reported one that was
    // not there.
    let rendered = render("corpus/tier-a/cmykjpeg.pdf");
    assert!(
        !rendered.report.to_string().contains("gs"),
        "there is no mask to report: {}",
        rendered.report
    );
}

#[test]
fn a_luminosity_soft_mask_hides_where_the_group_is_black() {
    let rendered = render("tests/fixtures/soft-mask.pdf");
    // The mask's `/G` paints the right half white, so the magenta square shows
    // there and not over the black half — luminance 0 hides, 1 shows.
    assert_eq!(pixel(&rendered, 150, 100), MAGENTA);
    assert_eq!(pixel(&rendered, 60, 100), WHITE, "the mask hides this half");
    assert_eq!(
        rendered.report.to_string(),
        "all operators supported",
        "a luminosity mask is applied, so its `gs` is not reported: {}",
        rendered.report
    );
}

#[test]
fn an_alpha_soft_mask_uses_the_group_canvas_alpha() {
    // Page 2 asks for `/S /Alpha`: the `/G` group painted onto a transparent
    // canvas has alpha 255 over its right half and 0 over its left, so the
    // magenta square shows on the right and is hidden on the left.
    let bytes = std::fs::read(repo("tests/fixtures/soft-mask.pdf")).expect("fixture");
    let document = Document::open(bytes).expect("open");
    let rendered = render_page_number(&document, 1, &RenderOptions::default()).expect("render");
    assert_eq!(pixel(&rendered, 150, 100), MAGENTA);
    assert_eq!(pixel(&rendered, 60, 100), WHITE, "the mask hides this half");
    assert_eq!(
        rendered.report.to_string(),
        "all operators supported",
        "an alpha mask is applied, so its `gs` is not reported: {}",
        rendered.report
    );
}

/// A one-page PDF: a white page, then `/GS` with `/ca 0`, then a **plain**
/// `/P` marked-content sequence (no `/Group`) whose body paints a red square.
/// The square is the CV's colour bricks: a `/P` tag is not a transparency
/// group, so the body is drawn in place with the `/ca 0` still in effect and
/// the square is invisible. `marked` selects whether the body is wrapped in the
/// `/P` sequence or drawn directly; both must honour the alpha.
fn ca_zero_marked_pdf(marked: bool) -> Vec<u8> {
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets: std::collections::BTreeMap<usize, usize> = std::collections::BTreeMap::new();
    let mut object = |number: usize, body: &[u8], out: &mut Vec<u8>| {
        offsets.insert(number, out.len());
        out.extend_from_slice(format!("{number} 0 obj\n").as_bytes());
        out.extend_from_slice(body);
        out.extend_from_slice(b"\nendobj\n");
    };
    object(1, b"<< /Type /Catalog /Pages 2 0 R >>", &mut out);
    object(2, b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>", &mut out);
    object(
        3,
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Resources << /ExtGState << /GS 5 0 R >> >> /Contents 4 0 R >>",
        &mut out,
    );
    let mut content = String::from("1 1 1 rg 0 0 100 100 re f\n");
    content.push_str("q /GS gs 1 0 0 rg ");
    if marked {
        // A plain `/P` sequence: the tag and a property list with no `/Group`.
        content.push_str("/P << /MCID 1 >> BDC 20 20 60 60 re f EMC ");
    } else {
        content.push_str("20 20 60 60 re f ");
    }
    content.push_str("Q\n");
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
    object(5, b"<< /Type /ExtGState /ca 0 >>", &mut out);
    let xref = out.len();
    out.extend_from_slice(b"xref\n0 6\n0000000000 65535 f \n");
    for number in 1..6_usize {
        match offsets.get(&number) {
            Some(offset) => out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes()),
            None => out.extend_from_slice(b"0000000000 00000 f \n"),
        }
    }
    out.extend_from_slice(
        format!("trailer\n<< /Size 6 /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n").as_bytes(),
    );
    out
}

fn render_bytes(pdf: Vec<u8>) -> RenderedPage {
    let document = Document::open(pdf).expect("open");
    render_page_number(&document, 0, &RenderOptions::default()).expect("render")
}

/// A page whose `/ExtGState /GS` carries a luminosity `/SMask` whose `/G`
/// stream selects `/GS` again with the page's inherited resources — a
/// recursive mask chain that must be refused at the depth cap instead of
/// overflowing the stack.
fn recursive_soft_mask_pdf() -> Vec<u8> {
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets: std::collections::BTreeMap<usize, usize> = std::collections::BTreeMap::new();
    let mut object = |number: usize, body: &[u8], out: &mut Vec<u8>| {
        offsets.insert(number, out.len());
        out.extend_from_slice(format!("{number} 0 obj\n").as_bytes());
        out.extend_from_slice(body);
        out.extend_from_slice(b"\nendobj\n");
    };
    object(1, b"<< /Type /Catalog /Pages 2 0 R >>", &mut out);
    object(2, b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>", &mut out);
    object(
        3,
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Resources << /ExtGState << /GS 5 0 R >> >> /Contents 4 0 R >>",
        &mut out,
    );
    let content = "/GS gs 1 0 0 rg 20 20 60 60 re f\n";
    let stream = |body: &str| format!("<< /Length {} >>\nstream\n{}endstream", body.len(), body);
    object(4, stream(content).as_bytes(), &mut out);
    object(
        5,
        b"<< /Type /ExtGState /SMask << /S /Luminosity /G 6 0 R >> >>",
        &mut out,
    );
    object(6, stream(content).as_bytes(), &mut out);
    let xref = out.len();
    out.extend_from_slice(b"xref\n0 7\n0000000000 65535 f \n");
    for number in 1..7_usize {
        let offset = offsets.get(&number).copied().unwrap_or(0);
        out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(
        format!("trailer\n<< /Size 7 /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n").as_bytes(),
    );
    out
}

#[test]
fn a_recursive_soft_mask_is_reported_not_followed() {
    let rendered = render_bytes(recursive_soft_mask_pdf());
    assert!(
        rendered.report.to_string().contains("gs"),
        "the mask depth cap reports `gs`: {}",
        rendered.report
    );
    assert_eq!(
        pixel(&rendered, 50, 50),
        WHITE,
        "the recursive mask paints nothing rather than crashing"
    );
}

#[test]
fn a_ca_zero_fill_is_hidden_inside_plain_marked_content() {
    // The CV's colour bricks: a `/ca 0` ExtGState, then a `/P` marked-content
    // sequence painting a square. A `/P` tag is not a transparency group, so
    // the body is drawn in place and the `/ca 0` hides it — the pixel is the
    // white page, not the red. Before the fix the body went through the group
    // buffer, which reset the state and painted the square at full opacity.
    let rendered = render_bytes(ca_zero_marked_pdf(true));
    assert_eq!(
        pixel(&rendered, 50, 50),
        WHITE,
        "`/ca 0` hides the square inside a `/P` sequence: {}",
        rendered.report
    );
    // The same square drawn directly (no marked content) is hidden too — the
    // contrast that proves the marked-content path is what changed.
    let direct = render_bytes(ca_zero_marked_pdf(false));
    assert_eq!(pixel(&direct, 50, 50), WHITE, "`/ca 0` hides a direct fill");
}

/// A page with two identical right-angle strokes: the left uses the inline
/// `2 j` bevel join, the right asks for the same bevel through `/ExtGState
/// /LJ`. A miter join fills the outer corner square, a bevel cuts it away.
fn ext_gstate_join_pdf() -> Vec<u8> {
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets: std::collections::BTreeMap<usize, usize> = std::collections::BTreeMap::new();
    let mut object = |number: usize, body: &[u8], out: &mut Vec<u8>| {
        offsets.insert(number, out.len());
        out.extend_from_slice(format!("{number} 0 obj\n").as_bytes());
        out.extend_from_slice(body);
        out.extend_from_slice(b"\nendobj\n");
    };
    object(1, b"<< /Type /Catalog /Pages 2 0 R >>", &mut out);
    object(2, b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>", &mut out);
    object(
        3,
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Resources << /ExtGState << /GS 5 0 R >> >> /Contents 4 0 R >>",
        &mut out,
    );
    let content =
        "q 12 w 2 j 20 120 m 80 120 l 80 60 l S Q\nq /GS gs 120 120 m 180 120 l 180 60 l S Q\n";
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
    object(5, b"<< /Type /ExtGState /LW 12 /LJ 2 >>", &mut out);
    let xref = out.len();
    out.extend_from_slice(b"xref\n0 6\n0000000000 65535 f \n");
    for number in 1..6_usize {
        let offset = offsets.get(&number).copied().unwrap_or(0);
        out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(
        format!("trailer\n<< /Size 6 /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n").as_bytes(),
    );
    out
}

#[test]
fn ext_gstate_lj_two_bevels_like_the_operator() {
    let rendered = render_bytes(ext_gstate_join_pdf());
    assert_eq!(
        pixel(&rendered, 83, 175),
        WHITE,
        "the inline `2 j` bevel cuts the left corner: {}",
        rendered.report
    );
    assert_eq!(
        pixel(&rendered, 183, 175),
        WHITE,
        "`/LJ 2` bevels the right corner instead of mitering it: {}",
        rendered.report
    );
    assert_eq!(
        pixel(&rendered, 175, 177),
        BLACK,
        "both corner strokes still paint"
    );
    assert_eq!(
        rendered.report.to_string(),
        "all operators supported",
        "the join state is honoured: {}",
        rendered.report
    );
}
