//! Path operators may not grow subpath and segment vectors without bound
//! before painting or flattening. Every case reaches the walker through a
//! Flate-compressed page content stream.

use pdf2::{Document, Error};
use pdf2_render::{RenderOptions, render_page_number};

const LIMIT: usize = 65_536;

fn pdf_with_content(content: &str) -> Vec<u8> {
    let compressed = miniz_oxide::deflate::compress_to_vec_zlib(content.as_bytes(), 6);
    assert!(
        compressed.len() < content.len(),
        "the regression input must actually be compressed"
    );
    let bodies = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 1 1] /Contents 4 0 R >>".to_owned(),
    ];
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::new();
    for (index, body) in bodies.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n{body}\nendobj\n", index + 1).as_bytes());
    }
    offsets.push(out.len());
    out.extend_from_slice(
        format!(
            "4 0 obj\n<< /Filter /FlateDecode /Length {} >>\nstream\n",
            compressed.len()
        )
        .as_bytes(),
    );
    out.extend_from_slice(&compressed);
    out.extend_from_slice(b"\nendstream\nendobj\n");
    let xref = out.len();
    out.extend_from_slice(b"xref\n0 5\n0000000000 65535 f \n");
    for offset in offsets {
        out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(
        format!("trailer\n<< /Size 5 /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n").as_bytes(),
    );
    out
}

fn render(content: &str) -> pdf2::Result<pdf2_render::RenderedPage> {
    let pdf = pdf_with_content(content);
    assert!(
        pdf.len() < 32 * 1024,
        "compressed PDF is {} bytes",
        pdf.len()
    );
    let document = Document::open(pdf).expect("open");
    render_page_number(&document, 0, &RenderOptions::default())
}

fn assert_cap(content: String, what: &'static str) {
    let error = render(&content).expect_err("path construction past the ceiling");
    assert!(
        matches!(
            error,
            Error::TooMany {
                what: actual,
                limit
            } if actual == what && limit == LIMIT
        ),
        "{error:?}"
    );
}

#[test]
fn repeated_move_to_is_refused_at_the_subpath_ceiling() {
    assert_cap("0 0 m ".repeat(LIMIT + 1) + "n", "path subpaths");
}

#[test]
fn repeated_line_to_is_refused_at_the_segment_ceiling() {
    assert_cap(
        "0 0 m ".to_owned() + &"1 1 l ".repeat(LIMIT + 1) + "n",
        "path segments",
    );
}

#[test]
fn repeated_curve_to_is_refused_at_the_segment_ceiling() {
    assert_cap(
        "0 0 m ".to_owned() + &"1 1 2 2 3 3 c ".repeat(LIMIT + 1) + "n",
        "path segments",
    );
}

#[test]
fn repeated_v_curve_is_refused_at_the_segment_ceiling() {
    assert_cap(
        "0 0 m ".to_owned() + &"1 1 2 2 v ".repeat(LIMIT + 1) + "n",
        "path segments",
    );
}

#[test]
fn repeated_y_curve_is_refused_at_the_segment_ceiling() {
    assert_cap(
        "0 0 m ".to_owned() + &"1 1 2 2 y ".repeat(LIMIT + 1) + "n",
        "path segments",
    );
}

#[test]
fn repeated_rectangles_are_refused_at_the_segment_ceiling() {
    // Each `re` appends one subpath containing four line segments.
    assert_cap("0 0 1 1 re ".repeat(LIMIT / 4 + 1) + "n", "path segments");
}

/// A tiny `/FL` (`i`) flatness tolerance must not turn the allowed segments
/// into millions of flattened points before the raster limits apply.
#[test]
fn tiny_flatness_cannot_expand_curves_past_the_point_budget() {
    let cubics = "0 0 10 10 20 0 c ".repeat(1024);
    let content = format!("0.0001 i 0 0 m {cubics}f");
    let error = render(&content).expect_err("tiny flatness past the point budget");
    assert!(
        matches!(
            error,
            Error::TooMany {
                what: "flattened path points",
                limit: 262_144
            }
        ),
        "{error:?}"
    );
}

#[test]
fn paths_at_both_ceilings_remain_valid() {
    render(&("0 0 m ".repeat(LIMIT) + "n")).expect("subpaths at the ceiling");
    render(&("0 0 m ".to_owned() + &"1 1 l ".repeat(LIMIT) + "n"))
        .expect("segments at the ceiling");
}
