//! Report counts for repeated unknown operators and child group reports:
//! repeated names coalesce under one key, child counts merge exactly, and the
//! raster is unchanged.

use pdf2::Document;
use pdf2_render::{RenderOptions, RenderedPage, render_page_number};

fn build_pdf(objects: &[Vec<u8>]) -> Vec<u8> {
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n", index + 1).as_bytes());
        out.extend_from_slice(body);
        out.extend_from_slice(b"\nendobj\n");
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

fn stream(content: &[u8]) -> Vec<u8> {
    let mut out = format!("<< /Length {} >>\nstream\n", content.len()).into_bytes();
    out.extend_from_slice(content);
    out.extend_from_slice(b"\nendstream");
    out
}

fn page_pdf(content: &[u8]) -> Vec<u8> {
    build_pdf(&[
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 4 0 R >>".to_vec(),
        stream(content),
    ])
}

fn render(bytes: Vec<u8>) -> RenderedPage {
    let document = Document::open(bytes).expect("open");
    render_page_number(&document, 0, &RenderOptions::default()).expect("render")
}

#[test]
fn repeated_unknown_operators_keep_exact_counts_and_pixels() {
    const RED_SQUARE: &[u8] = b"1 0 0 rg 10 10 80 80 re f\n";
    const Z_REPEATS: usize = 5000;
    const Y_REPEATS: usize = 3000;
    const BX_REPEATS: usize = 100;
    const LOSSY_REPEATS: usize = 128;

    let baseline = render(page_pdf(RED_SQUARE));
    let mut content = RED_SQUARE.to_vec();
    content.extend_from_slice(&b"Zz\n".repeat(Z_REPEATS));
    content.extend_from_slice(&b"Yy\n".repeat(Y_REPEATS));
    content.extend_from_slice(b"BX\n");
    content.extend_from_slice(&b"Ww\n".repeat(BX_REPEATS));
    content.extend_from_slice(b"EX\n");
    content.extend_from_slice(&b"\xff\xfe\n".repeat(LOSSY_REPEATS));
    let rendered = render(page_pdf(&content));

    assert_eq!(rendered.canvas.pixels(), baseline.canvas.pixels());
    assert_eq!(rendered.report.unsupported.get("Zz"), Some(&Z_REPEATS));
    assert_eq!(rendered.report.unsupported.get("Yy"), Some(&Y_REPEATS));
    assert_eq!(
        rendered.report.unsupported.get("Ww"),
        None,
        "unknown operators inside BX…EX are ignored"
    );
    assert_eq!(
        rendered.report.unsupported.get("\u{FFFD}\u{FFFD}"),
        Some(&LOSSY_REPEATS),
        "invalid UTF-8 coalesces under the lossy name"
    );
    assert_eq!(
        rendered.report.unsupported_total(),
        Z_REPEATS + Y_REPEATS + LOSSY_REPEATS
    );
    assert_eq!(
        rendered.report.to_string(),
        format!("Yy×{Y_REPEATS}, Zz×{Z_REPEATS}, \u{FFFD}\u{FFFD}×{LOSSY_REPEATS}")
    );
}

fn transparency_group_pdf(unknown_repeats: usize) -> Vec<u8> {
    let mut content = b"1 1 1 rg 0 0 100 100 re f\nq\n".to_vec();
    content.extend_from_slice(b"/P << /Group << /Type /Transparency >> >> BDC\n");
    content.extend_from_slice(b"1 0 0 rg 20 20 60 60 re f\n");
    content.extend_from_slice(&b"Zz\n".repeat(unknown_repeats));
    content.extend_from_slice(b"EMC\nQ\n");
    page_pdf(&content)
}

#[test]
fn transparency_group_reports_merge_exact_counts_and_pixels() {
    const REPEATS: usize = 1000;
    let baseline = render(transparency_group_pdf(0));
    let rendered = render(transparency_group_pdf(REPEATS));

    assert_eq!(rendered.canvas.pixels(), baseline.canvas.pixels());
    assert_eq!(rendered.report.unsupported.get("Zz"), Some(&REPEATS));
    assert_eq!(rendered.report.unsupported_total(), REPEATS);
    assert_eq!(rendered.report.to_string(), format!("Zz×{REPEATS}"));
}

fn annotation_group_pdf(unknown_repeats: usize) -> Vec<u8> {
    let mut appearance = b"1 0 0 rg 0 0 10 10 re f\n".to_vec();
    appearance.extend_from_slice(&b"Zz\n".repeat(unknown_repeats));
    let mut appearance_stream =
        b"<< /Type /XObject /Subtype /Form /BBox [0 0 10 10] /Length ".to_vec();
    appearance_stream.extend_from_slice(format!("{} >>\nstream\n", appearance.len()).as_bytes());
    appearance_stream.extend_from_slice(&appearance);
    appearance_stream.extend_from_slice(b"\nendstream");
    build_pdf(&[
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Annots [4 0 R] >>".to_vec(),
        b"<< /Type /Annot /Subtype /Square /Rect [20 20 80 80] /CA 0.5 /AP << /N 5 0 R >> >>"
            .to_vec(),
        appearance_stream,
    ])
}

#[test]
fn annotation_group_reports_merge_exact_counts_and_pixels() {
    const REPEATS: usize = 1000;
    let baseline = render(annotation_group_pdf(0));
    let rendered = render(annotation_group_pdf(REPEATS));

    assert_eq!(rendered.canvas.pixels(), baseline.canvas.pixels());
    assert_eq!(rendered.report.unsupported.get("Zz"), Some(&REPEATS));
    assert_eq!(rendered.report.unsupported_total(), REPEATS);
    assert_eq!(rendered.report.to_string(), format!("Zz×{REPEATS}"));
}
