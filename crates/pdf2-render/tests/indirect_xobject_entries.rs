//! XObject entries that are indirect objects.
//!
//! A dictionary value may be an indirect reference (7.3.9), and array entries
//! may be references too. The XObject dispatcher read `/Subtype` directly and
//! both `/Matrix` readers ignored indirect entries, so a Form XObject with an
//! indirect `/Form` subtype was refused as unknown and a matrix numeric entry
//! was dropped.

use pdf2::Document;
use pdf2_render::{RenderOptions, RenderedPage, render_page_number};

fn pdf(objects: &[&str]) -> Vec<u8> {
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

fn render(objects: &[&str]) -> RenderedPage {
    let document = Document::open(pdf(objects)).expect("open");
    render_page_number(&document, 0, &RenderOptions::default()).expect("render")
}

fn stream(body: &str) -> String {
    format!("<< /Length {} >>\nstream\n{body}\nendstream", body.len())
}

fn form(dict: &str, body: &str) -> String {
    format!(
        "<< /Type /XObject {} /BBox [0 0 100 100] /Length {} >>\nstream\n{body}\nendstream",
        dict,
        body.len()
    )
}

const PAGE: &str = "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << /XObject << /F 4 0 R >> >> /Contents 5 0 R >>";

#[test]
fn an_indirect_form_subtype_is_dispatched() {
    let rendered = render(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        PAGE,
        &form("/Subtype 6 0 R", "1 0 0 rg 0 0 10 10 re f"),
        &stream("q /F Do Q"),
        "/Form",
    ]);
    assert_eq!(
        rendered.canvas.pixel(5, 195).expect("pixel"),
        [255, 0, 0, 255],
        "the indirect `/Subtype /Form` runs: {}",
        rendered.report
    );
    assert_eq!(rendered.report.to_string(), "all operators supported");
}

#[test]
fn an_indirect_form_subtype_extracts_its_text() {
    let document = Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << /XObject << /F 4 0 R >> /Font << /F1 7 0 R >> >> /Contents 5 0 R >>",
        &form("/Subtype 6 0 R", "BT /F1 12 Tf 10 50 Td (Hi) Tj ET"),
        &stream("q /F Do Q"),
        "/Form",
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>",
    ]))
    .expect("open");
    let page = document.page(0).expect("page");
    assert_eq!(document.extract_text(&page).expect("text"), "Hi");
}

#[test]
fn indirect_form_bbox_entries_are_resolved() {
    let body = "1 0 0 rg 0 0 90 90 re f";
    let form = format!(
        "<< /Type /XObject /Subtype /Form /BBox [0 0 100 6 0 R] /Length {} >>\nstream\n{body}\nendstream",
        body.len()
    );
    let rendered = render(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        PAGE,
        &form,
        &stream("q /F Do Q"),
        "100",
    ]);
    assert_eq!(
        rendered.canvas.pixel(50, 150).expect("pixel"),
        [255, 0, 0, 255],
        "the indirect `/BBox` top resolves and clips the form: {}",
        rendered.report
    );
    assert_eq!(rendered.report.to_string(), "all operators supported");
}

#[test]
fn indirect_form_matrix_entries_are_resolved() {
    let body = "1 0 0 rg 0 0 10 10 re f";
    let form = format!(
        "<< /Type /XObject /Subtype /Form /BBox [0 0 10 10] /Matrix [2 0 0 2 6 0 R 0] /Length {} >>\nstream\n{body}\nendstream",
        body.len()
    );
    let rendered = render(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        PAGE,
        &form,
        &stream("q /F Do Q"),
        "20",
    ]);
    // The entry e=20 translates the 20×20 scaled box to user (20,0)–(40,20).
    assert_eq!(
        rendered.canvas.pixel(30, 190).expect("pixel"),
        [255, 0, 0, 255],
        "the indirect `/Matrix` entry shifts the form: {}",
        rendered.report
    );
}
