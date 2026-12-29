//! Crafted Type 0 font dictionaries cannot make the renderer clone a width
//! list per reference or retain unbounded width tables / CID-to-GID maps.

use pdf2::{Document, Error};
use pdf2_render::{RenderOptions, render_page_number};

mod common;
use common::FONT_PROGRAM;

const MAX_WIDTH_ENTRIES: usize = 4096;
const MAX_WIDTH_VALUES: usize = 65_536;
const MAX_CID_TO_GID_ENTRIES: usize = 65_536;

fn stream(dict: &str, data: &[u8]) -> Vec<u8> {
    let mut out = format!("<< {dict} /Length {} >>\nstream\n", data.len()).into_bytes();
    out.extend_from_slice(data);
    out.extend_from_slice(b"\nendstream");
    out
}

fn pdf(descendant: &str, extras: &[Vec<u8>]) -> Vec<u8> {
    let content = "BT /F1 100 Tf 40 160 Td <0001> Tj ET";
    let mut objects: Vec<(u32, Vec<u8>)> = vec![
        (1, b"<< /Type /Catalog /Pages 2 0 R >>".to_vec()),
        (2, b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec()),
        (
            3,
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 4 0 R \
              /Resources << /Font << /F1 5 0 R >> >> >>"
                .to_vec(),
        ),
        (4, stream("", content.as_bytes())),
        (
            5,
            b"<< /Type /Font /Subtype /Type0 /BaseFont /Pdf2Fixture \
              /Encoding /Identity-H /DescendantFonts [6 0 R] >>"
                .to_vec(),
        ),
        (6, descendant.as_bytes().to_vec()),
        (
            7,
            b"<< /Type /FontDescriptor /FontName /Pdf2Fixture /Flags 4 \
              /FontBBox [0 -200 600 750] /ItalicAngle 0 /Ascent 800 /Descent -200 \
              /CapHeight 700 /StemV 80 /MissingWidth 600 /FontFile2 8 0 R >>"
                .to_vec(),
        ),
        (
            8,
            stream(&format!("/Length1 {}", FONT_PROGRAM.len()), FONT_PROGRAM),
        ),
    ];
    for (index, body) in extras.iter().enumerate() {
        objects.push((
            9 + u32::try_from(index).expect("extra object index"),
            body.clone(),
        ));
    }
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::new();
    for (number, body) in &objects {
        offsets.push((*number, out.len()));
        out.extend_from_slice(format!("{number} 0 obj\n").as_bytes());
        out.extend_from_slice(body);
        out.extend_from_slice(b"\nendobj\n");
    }
    let xref = out.len();
    out.extend_from_slice(b"xref\n");
    for (number, offset) in &offsets {
        out.extend_from_slice(format!("{number} 1\n{offset:010} 00000 n \n").as_bytes());
    }
    let size = objects.len() + 1;
    out.extend_from_slice(format!("trailer\n<< /Size {size} /Root 1 0 R >>\n").as_bytes());
    out.extend_from_slice(format!("startxref\n{xref}\n%%EOF\n").as_bytes());
    out
}

fn descendant(extra: &str) -> String {
    format!(
        "<< /Type /Font /Subtype /CIDFontType2 /BaseFont /Pdf2Fixture \
         /CIDSystemInfo << /Registry (Adobe) /Ordering (Identity) /Supplement 0 >> \
         /FontDescriptor 7 0 R /DW 1000 {extra} >>"
    )
}

fn render(bytes: Vec<u8>) -> pdf2::Result<pdf2_render::RenderedPage> {
    let document = Document::open(bytes).expect("open");
    render_page_number(&document, 0, &RenderOptions::default())
}

fn assert_too_many(error: Error, what: &'static str, limit: usize) {
    assert!(
        matches!(error, Error::TooMany { what: actual, limit: actual_limit }
            if actual == what && actual_limit == limit),
        "{error:?}"
    );
}

#[test]
fn oversized_w_entries_are_refused_before_resolving_any_entry() {
    // 4097 entries of missing references: the entry ceiling is checked before
    // any reference is resolved, so the error is TooMany rather than a missing
    // object.
    let entries = "99 0 R ".repeat(MAX_WIDTH_ENTRIES + 1);
    let bytes = pdf(
        &descendant(&format!("/CIDToGIDMap /Identity /W [{entries}]")),
        &[],
    );
    let error = render(bytes).expect_err("over the entry cap");
    assert_too_many(error, "/W entries", MAX_WIDTH_ENTRIES);
}

#[test]
fn repeated_w_reference_is_bounded_by_the_aggregate_width_cap() {
    // A 10,000-value list referenced seven times stays under the top-level
    // entry cap but would retain 70,000 widths; the aggregate ceiling refuses
    // it instead of cloning the list per reference.
    let list = format!("[{}]", "600 ".repeat(10_000)).into_bytes();
    let refs = "0 9 0 R ".repeat(7);
    let direct = pdf(
        &descendant(&format!("/CIDToGIDMap /Identity /W [{refs}]")),
        std::slice::from_ref(&list),
    );
    let error = render(direct).expect_err("over the width-value cap");
    assert_too_many(error, "/W width values", MAX_WIDTH_VALUES);

    // The same table reached through an indirect top-level /W array.
    let outer = format!("[{refs}]").into_bytes();
    let indirect = pdf(
        &descendant("/CIDToGIDMap /Identity /W 10 0 R"),
        &[list, outer],
    );
    let error = render(indirect).expect_err("indirect /W over the cap");
    assert_too_many(error, "/W width values", MAX_WIDTH_VALUES);
}

#[test]
fn oversized_w2_entries_are_refused_before_resolving_any_entry() {
    let entries = "99 0 R ".repeat(MAX_WIDTH_ENTRIES + 1);
    let bytes = pdf(
        &descendant(&format!("/CIDToGIDMap /Identity /W2 [{entries}]")),
        &[],
    );
    let error = render(bytes).expect_err("over the /W2 entry cap");
    assert_too_many(error, "/W2 entries", MAX_WIDTH_ENTRIES);
}

#[test]
fn repeated_w2_reference_is_bounded_by_the_aggregate_width_cap() {
    // Each list is 1,000 vertical metric triples; 66 references retain 66,000
    // widths, past the aggregate ceiling.
    let list = format!("[{}]", "600 0 0 ".repeat(1_000)).into_bytes();
    let refs = "0 9 0 R ".repeat(66);
    let bytes = pdf(
        &descendant(&format!("/CIDToGIDMap /Identity /W2 [{refs}]")),
        &[list],
    );
    let error = render(bytes).expect_err("over the /W2 width-value cap");
    assert_too_many(error, "/W2 width values", MAX_WIDTH_VALUES);
}

#[test]
fn oversized_cid_to_gid_map_is_refused() {
    let at_cap = vec![0_u8; MAX_CID_TO_GID_ENTRIES * 2];
    let bytes = pdf(
        &descendant("/CIDToGIDMap 9 0 R /W [1 [600]]"),
        &[stream("", &at_cap)],
    );
    render(bytes).expect("a map at the entry cap is accepted");

    let over_cap = vec![0_u8; (MAX_CID_TO_GID_ENTRIES + 1) * 2];
    let bytes = pdf(
        &descendant("/CIDToGIDMap 9 0 R /W [1 [600]]"),
        &[stream("", &over_cap)],
    );
    let error = render(bytes).expect_err("over the /CIDToGIDMap entry cap");
    assert_too_many(error, "/CIDToGIDMap entries", MAX_CID_TO_GID_ENTRIES);
}
