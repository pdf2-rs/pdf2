//! Transparency groups (11.6.6): `BDC`/`BMC` … `EMC` draws its body into an
//! offscreen buffer that keeps its own alpha, then composites it onto the page.
//!
//! The proof is that a group whose `/ca` fades it lands between the page and the
//! group's own colour, where drawing the body directly would land on the colour.
//! A red group at `/ca 0.5` over a white page is pink, not red.

use pdf2::Document;
use pdf2_render::{RenderOptions, RenderedPage, render_page_number};

/// A one-page PDF: a white page, then a transparency group drawing a red square
/// at group alpha `ca`. The group body is `x y w h re f` in red.
fn pdf(ca: Option<&str>, group: bool) -> Vec<u8> {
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
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 4 0 R >>",
        &mut out,
    );
    // The content: a white background, then either a transparency group or the
    // same square drawn directly.
    let mut content = String::from("1 1 1 rg 0 0 100 100 re f\n");
    if group {
        content.push_str("q\n");
        // Operands precede the operator: the tag, then the property list, then BDC.
        content.push_str("/P << /Group << /Type /Transparency");
        if let Some(ca) = ca {
            content.push_str(" /CA ");
            content.push_str(ca);
            content.push_str(" /ca ");
            content.push_str(ca);
        }
        content.push_str(" >> >> BDC\n");
        content.push_str("1 0 0 rg 20 20 60 60 re f\n");
        content.push_str("EMC\n");
        content.push_str("Q\n");
    } else {
        content.push_str("1 0 0 rg 20 20 60 60 re f\n");
    }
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
    let xref = out.len();
    out.extend_from_slice(b"xref\n0 5\n0000000000 65535 f \n");
    for number in 1..5_usize {
        match offsets.get(&number) {
            Some(offset) => out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes()),
            None => out.extend_from_slice(b"0000000000 00000 f \n"),
        }
    }
    out.extend_from_slice(
        format!("trailer\n<< /Size 5 /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n").as_bytes(),
    );
    out
}

/// A one-page PDF with a group nested inside a group: the outer paints a blue
/// square, the inner a red square over it.
fn nested_pdf() -> Vec<u8> {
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
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 4 0 R >>",
        &mut out,
    );
    // Operands precede the operator: the tag and property list, then BDC.
    let content = "1 1 1 rg 0 0 100 100 re f\nq\n/P << /Group << /Type /Transparency >> >> BDC\n0 0 1 rg 10 10 60 60 re f\n/Q << /Group << /Type /Transparency >> >> BDC\n1 0 0 rg 30 30 30 30 re f\nEMC\nEMC\nQ\n";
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
    let xref = out.len();
    out.extend_from_slice(b"xref\n0 5\n0000000000 65535 f \n");
    for number in 1..5_usize {
        match offsets.get(&number) {
            Some(offset) => out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes()),
            None => out.extend_from_slice(b"0000000000 00000 f \n"),
        }
    }
    out.extend_from_slice(
        format!("trailer\n<< /Size 5 /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n").as_bytes(),
    );
    out
}

fn render(pdf: Vec<u8>) -> RenderedPage {
    let document = Document::open(pdf).expect("open");
    render_page_number(&document, 0, &RenderOptions::default()).expect("render")
}

fn pixel(rendered: &RenderedPage, x: u32, y: u32) -> [u8; 4] {
    rendered.canvas.pixel(x, y).expect("in bounds")
}

#[test]
fn a_group_draws_its_body_onto_the_page() {
    // A group at full alpha draws its red square onto the white page: the centre
    // is red, the corner outside the square is white. This is the baseline — the
    // group must not lose or double its content.
    let rendered = render(pdf(Some("1"), true));
    assert_eq!(
        rendered.report.to_string(),
        "all operators supported",
        "the group draws: {}",
        rendered.report
    );
    // Centre of the square (50, 50 in PDF y-up; canvas y is top-down, so 50 from
    // the top is the middle).
    assert_eq!(
        pixel(&rendered, 50, 50),
        [255, 0, 0, 255],
        "the square is red"
    );
    assert_eq!(
        pixel(&rendered, 5, 5),
        [255, 255, 255, 255],
        "outside the square is the white page"
    );
}

#[test]
fn a_group_dict_ca_is_not_the_group_opacity() {
    // A `/Group` dictionary's `/ca`/`/CA` is *not* the group's opacity onto the
    // page: poppler renders a `/ca 0.5` group identically to one with no `/ca`,
    // both pure red. The group's transparency is what its shapes painted, so a
    // group whose body is opaque red draws opaque red whatever `/ca` says.
    let rendered = render(pdf(Some("0.5"), true));
    assert_eq!(
        pixel(&rendered, 50, 50),
        [255, 0, 0, 255],
        "a /ca 0.5 group still draws its opaque body at full coverage: {:?}",
        pixel(&rendered, 50, 50)
    );
    assert_eq!(
        pixel(&rendered, 5, 5),
        [255, 255, 255, 255],
        "outside the square is the white page"
    );
}

#[test]
fn a_group_without_ca_draws_at_full_coverage() {
    // A group with no `/ca` draws its body at full coverage: the centre is red,
    // exactly as drawing it directly would be.
    let rendered = render(pdf(None, true));
    assert_eq!(
        pixel(&rendered, 50, 50),
        [255, 0, 0, 255],
        "a group without /ca is fully opaque"
    );
}

#[test]
fn a_groups_transparency_comes_from_its_content_alpha() {
    // The group's transparency is what its shapes painted, not a `/Group` `/ca`:
    // a `gs /ca 0.5` inside the group paints the red square at half coverage, so
    // the centre is red over white at 50% — (255, 127, 127), matching poppler —
    // and the buffer's alpha carries that through to the page.
    let rendered = render(content_alpha_pdf());
    let centre = pixel(&rendered, 50, 50);
    assert_eq!(
        centre,
        [255, 127, 127, 255],
        "a gs /ca 0.5 body fades red toward white: {centre:?}"
    );
    assert_eq!(
        pixel(&rendered, 5, 5),
        [255, 255, 255, 255],
        "outside the square is the white page"
    );
}

/// A one-page PDF: a white page, then a transparency group whose body selects a
/// named `/GS` with `/ca 0.5` and paints a red square, so the group's own
/// transparency fades it onto the page.
fn content_alpha_pdf() -> Vec<u8> {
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
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 4 0 R /Resources << /ExtGState << /G1 5 0 R >> >> >>",
        &mut out,
    );
    // The content: white page, a transparency group whose body selects the named
    // /G1 (ca 0.5) and paints a red square.
    let content = "1 1 1 rg 0 0 100 100 re f\nq\n/P << /Group << /Type /Transparency >> >> BDC\n/G1 gs\n1 0 0 rg 20 20 60 60 re f\nEMC\nQ\n";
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
    // The named extended graphics state: /ca 0.5.
    object(5, b"<< /Type /ExtGState /ca 0.5 >>", &mut out);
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

#[test]
fn a_nested_group_composites_into_its_parent() {
    // The outer group paints blue, the group nested inside it paints red over
    // the blue. The inner group composites into the outer buffer, the outer into
    // the page: red where they overlap, blue elsewhere in the outer square.
    let rendered = render(nested_pdf());
    assert_eq!(
        rendered.report.to_string(),
        "all operators supported",
        "the nested groups draw: {}",
        rendered.report
    );
    // PDF y grows upward, the canvas downward, so a PDF y maps to 100 - y.
    // Centre of the inner red square, PDF (45, 45) -> canvas (45, 55): red.
    assert_eq!(
        pixel(&rendered, 45, 55),
        [255, 0, 0, 255],
        "the inner red square is on top"
    );
    // In the blue square but not the red: PDF (20, 20) -> canvas (20, 80).
    assert_eq!(
        pixel(&rendered, 20, 80),
        [0, 0, 255, 255],
        "the outer blue shows where the red is not"
    );
    // Outside both squares: the white page.
    assert_eq!(
        pixel(&rendered, 5, 5),
        [255, 255, 255, 255],
        "outside both is the white page"
    );
}

/// A one-page PDF: a green left half and white right half, then a group whose
/// body paints a semi-transparent blue square straddling the boundary, with the
/// group's `/I` set to `isolate`.
fn isolation_pdf(isolate: bool) -> Vec<u8> {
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
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 4 0 R /Resources << /ExtGState << /G1 5 0 R >> >> >>",
        &mut out,
    );
    let isolate = if isolate { "true" } else { "false" };
    let content = format!(
        "1 1 1 rg 0 0 100 100 re f\n0 1 0 rg 0 0 50 100 re f\nq\n/P << /Group << /Type /Transparency /I {isolate} >> >> BDC\n/G1 gs\n0 0 1 rg 25 25 50 50 re f\nEMC\nQ\n"
    );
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
    object(5, b"<< /Type /ExtGState /ca 0.5 >>", &mut out);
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

#[test]
fn a_groups_colour_space_does_not_change_an_rgb_group() {
    // A `/Group` `/CS` names the space the group blends in; an RGB group already
    // blends in RGB, so `/CS /DeviceRGB` changes nothing. Poppler agrees: the
    // square is (255, 0, 0) with and without it.
    let rendered = render(group_cs_pdf("/DeviceRGB"));
    assert_eq!(
        pixel(&rendered, 50, 50),
        [255, 0, 0, 255],
        "an RGB group with /CS /DeviceRGB is unchanged: {:?}",
        pixel(&rendered, 50, 50)
    );
}

/// A one-page PDF: a white page, then a group whose `/Group` carries `/CS cs`
/// and paints a red square.
fn group_cs_pdf(cs: &str) -> Vec<u8> {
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
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 4 0 R >>",
        &mut out,
    );
    let content = format!(
        "1 1 1 rg 0 0 100 100 re f\nq\n/P << /Group << /Type /Transparency /CS {cs} >> >> BDC\n1 0 0 rg 20 20 60 60 re f\nEMC\nQ\n"
    );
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
    let xref = out.len();
    out.extend_from_slice(b"xref\n0 5\n0000000000 65535 f \n");
    for number in 1..5_usize {
        match offsets.get(&number) {
            Some(offset) => out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes()),
            None => out.extend_from_slice(b"0000000000 00000 f \n"),
        }
    }
    out.extend_from_slice(
        format!("trailer\n<< /Size 5 /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n").as_bytes(),
    );
    out
}

#[test]
fn isolation_does_not_change_the_result() {
    // Pouring the group buffer onto the page is what an isolated group does, so
    // `/I` needs no branch: an isolated and a non-isolated group render
    // identically. Poppler agrees on every page tested. The square straddles a
    // green/white boundary at (127, 127, 255) inside it and (0, 255, 0) outside.
    let isolated = render(isolation_pdf(true));
    let open = render(isolation_pdf(false));
    assert_eq!(
        isolated.canvas.pixels(),
        open.canvas.pixels(),
        "an isolated and a non-isolated group render the same"
    );
    assert_eq!(pixel(&isolated, 60, 60), [127, 127, 255, 255]);
    assert_eq!(pixel(&isolated, 10, 50), [0, 255, 0, 255]);
}

/// A one-page PDF: a white page, then a group whose `/Group` carries `/K k`
/// painting a blue square with a red square overlapping it.
fn knockout_pdf(k: bool) -> Vec<u8> {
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
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 4 0 R >>",
        &mut out,
    );
    let k = if k { "true" } else { "false" };
    let content = format!(
        "1 1 1 rg 0 0 100 100 re f\nq\n/P << /Group << /Type /Transparency /K {k} >> >> BDC\n0 0 1 rg 10 10 50 50 re f\n1 0 0 rg 30 30 50 50 re f\nEMC\nQ\n"
    );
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
    let xref = out.len();
    out.extend_from_slice(b"xref\n0 5\n0000000000 65535 f \n");
    for number in 1..5_usize {
        match offsets.get(&number) {
            Some(offset) => out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes()),
            None => out.extend_from_slice(b"0000000000 00000 f \n"),
        }
    }
    out.extend_from_slice(
        format!("trailer\n<< /Size 5 /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n").as_bytes(),
    );
    out
}

#[test]
fn a_knockout_group_is_drawn_not_dropped() {
    // Poppler renders a `/K true` group source-over, identically to `/K false`:
    // the shapes paint, the red over the blue where they overlap. A previous
    // version dropped the whole group, blanking content the oracle paints. The
    // group must draw and report nothing unsupported.
    let rendered = render(knockout_pdf(true));
    assert_eq!(
        rendered.report.to_string(),
        "all operators supported",
        "a knockout group draws, not drops: {}",
        rendered.report
    );
    // PDF y grows upward, the canvas downward. Blue square PDF (10,10)-(60,60)
    // is canvas (10,40)-(60,90); red PDF (30,30)-(80,80) is canvas (30,20)-(80,70).
    // Blue only: canvas (15, 80). Red only: canvas (70, 25). Overlap: (45, 50).
    assert_eq!(pixel(&rendered, 15, 80), [0, 0, 255, 255], "blue shows");
    assert_eq!(pixel(&rendered, 70, 25), [255, 0, 0, 255], "red shows");
    assert_eq!(
        pixel(&rendered, 45, 50),
        [255, 0, 0, 255],
        "red is over blue where they overlap"
    );
    // And it matches a non-knockout group exactly.
    let open = render(knockout_pdf(false));
    assert_eq!(
        rendered.canvas.pixels(),
        open.canvas.pixels(),
        "a knockout group paints as a non-knockout does"
    );
}
