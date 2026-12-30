//! Annotation dash patterns (/BS /D and /Border's fourth entry) are arrays of
//! numbers (Table 166); a non-number entry must be refused instead of being
//! silently dropped, which would shorten the dash pattern.

use pdf2::{Document, Error};

fn pdf(objects: &[(&str, &str)]) -> Vec<u8> {
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::new();
    for (number, body) in objects {
        offsets.push((*number, out.len()));
        out.extend_from_slice(format!("{number} 0 obj\n{body}\nendobj\n").as_bytes());
    }
    let xref = out.len();
    out.extend_from_slice(b"xref\n");
    for (number, offset) in &offsets {
        out.extend_from_slice(format!("{number} 1\n{offset:010} 00000 n \n").as_bytes());
    }
    let size = objects
        .iter()
        .filter_map(|(number, _)| number.parse::<usize>().ok())
        .max()
        .unwrap_or(0)
        + 1;
    out.extend_from_slice(format!("trailer\n<< /Size {size} /Root 1 0 R >>\n").as_bytes());
    out.extend_from_slice(format!("startxref\n{xref}\n%%EOF\n").as_bytes());
    out
}

fn annotated(annotation: &str) -> Document {
    Document::open(pdf(&[
        ("1", "<< /Type /Catalog /Pages 2 0 R >>"),
        ("2", "<< /Type /Pages /Kids [3 0 R] /Count 1 >>"),
        (
            "3",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Annots [4 0 R] >>",
        ),
        ("4", annotation),
    ]))
    .expect("opens")
}

#[test]
fn a_non_number_border_style_dash_entry_is_refused() {
    let document = annotated(
        "<< /Type /Annot /Subtype /Square /Rect [0 0 10 10] /BS << /W 1 /D [3 (bad) 1] >> >>",
    );
    let error = document
        .page_annotation_details(0)
        .expect_err("a non-number dash entry cannot be skipped");
    assert!(matches!(error, Error::Malformed { .. }), "{error:?}");
}

#[test]
fn a_non_number_legacy_border_dash_entry_is_refused() {
    let document = annotated(
        "<< /Type /Annot /Subtype /Square /Rect [0 0 10 10] /Border [0 0 1 [3 (bad)]] >>",
    );
    let error = document
        .page_annotation_details(0)
        .expect_err("a non-number border dash entry cannot be skipped");
    assert!(matches!(error, Error::Malformed { .. }), "{error:?}");
}

#[test]
fn numeric_dash_entries_still_read_in_order() {
    let document = annotated(
        "<< /Type /Annot /Subtype /Square /Rect [0 0 10 10] /BS << /W 1 /D [3 1.5] >> >>",
    );
    let details = document.page_annotation_details(0).expect("details");
    assert_eq!(details[0].border_dashes, vec![3.0, 1.5]);
}

#[test]
fn an_oversized_direct_dash_array_is_refused() {
    let entries = "1 ".repeat(4097);
    let document = annotated(&format!(
        "<< /Type /Annot /Subtype /Square /Rect [0 0 10 10] /BS << /D [{entries}] >> >>"
    ));
    let error = document
        .page_annotation_details(0)
        .expect_err("4097 entries exceed the ceiling");
    assert!(
        matches!(
            error,
            Error::TooMany {
                what: "annotation dash array",
                limit: 4096
            }
        ),
        "{error:?}"
    );
}

#[test]
fn an_oversized_indirect_dash_array_is_refused() {
    let entries = "1 ".repeat(4097);
    let document = Document::open(pdf(&[
        ("1", "<< /Type /Catalog /Pages 2 0 R >>"),
        ("2", "<< /Type /Pages /Kids [3 0 R] /Count 1 >>"),
        (
            "3",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Annots [4 0 R] >>",
        ),
        (
            "4",
            "<< /Type /Annot /Subtype /Square /Rect [0 0 10 10] /BS << /D 5 0 R >> >>",
        ),
        ("5", &format!("[{entries}]")),
    ]))
    .expect("opens");
    let error = document
        .page_annotation_border_styles(0)
        .expect_err("4097 entries exceed the ceiling");
    assert!(
        matches!(
            error,
            Error::TooMany {
                what: "annotation dash array",
                limit: 4096
            }
        ),
        "{error:?}"
    );
}

#[test]
fn a_malformed_dash_tail_is_refused() {
    let entries = format!("{}(bad)", "1 ".repeat(4095));
    let document = annotated(&format!(
        "<< /Type /Annot /Subtype /Square /Rect [0 0 10 10] /BS << /D [{entries}] >> >>"
    ));
    let error = document
        .page_annotation_details(0)
        .expect_err("the last of 4096 entries must still be checked");
    assert!(matches!(error, Error::Malformed { .. }), "{error:?}");
}

#[test]
fn a_non_array_dash_value_is_refused() {
    let document =
        annotated("<< /Type /Annot /Subtype /Square /Rect [0 0 10 10] /BS << /D 5 >> >>");
    let error = document
        .page_annotation_details(0)
        .expect_err("a non-array dash value cannot read as no dashes");
    assert!(matches!(error, Error::Malformed { .. }), "{error:?}");

    let legacy =
        annotated("<< /Type /Annot /Subtype /Square /Rect [0 0 10 10] /Border [0 0 1 /Solid] >>");
    let error = legacy
        .page_annotation_details(0)
        .expect_err("a non-array legacy dash value cannot read as no dashes");
    assert!(matches!(error, Error::Malformed { .. }), "{error:?}");
}

#[test]
fn a_null_dash_value_reads_as_no_dashes() {
    let document =
        annotated("<< /Type /Annot /Subtype /Square /Rect [0 0 10 10] /Border [0 0 1 null] >>");
    let details = document.page_annotation_details(0).expect("details");
    assert!(details[0].border_dashes.is_empty());
}

#[test]
fn negative_and_non_finite_dash_entries_are_refused() {
    let negative =
        annotated("<< /Type /Annot /Subtype /Square /Rect [0 0 10 10] /BS << /D [3 -1] >> >>");
    let error = negative
        .page_annotation_details(0)
        .expect_err("a negative dash entry is malformed");
    assert!(matches!(error, Error::Malformed { .. }), "{error:?}");

    let huge = format!("{}.0", "9".repeat(400));
    let infinite = annotated(&format!(
        "<< /Type /Annot /Subtype /Square /Rect [0 0 10 10] /BS << /D [3 {huge}] >> >>"
    ));
    let error = infinite
        .page_annotation_details(0)
        .expect_err("a non-finite dash entry is malformed");
    assert!(matches!(error, Error::Malformed { .. }), "{error:?}");
}
