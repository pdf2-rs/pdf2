//! Annotation arrays are checked and read on demand, not resolved eagerly.

use pdf2::{Document, Error};

fn pdf(objects: &[String]) -> Vec<u8> {
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n{body}\nendobj\n", index + 1).as_bytes());
    }
    let xref = out.len();
    out.extend_from_slice(format!("xref\n0 {}\n", objects.len() + 1).as_bytes());
    out.extend_from_slice(b"0000000000 65535 f \n");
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

fn one_annotation(annotation: &str) -> Vec<u8> {
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Annots [4 0 R] >>".into(),
        annotation.into(),
    ])
}

#[test]
fn oversized_colour_array_is_refused_before_resolving_entries() {
    // Missing references would fail resolution with Malformed; the entry
    // ceiling must be checked first so no entry is resolved at all.
    let entries = "99 0 R ".repeat(4097);
    let bytes = one_annotation(&format!(
        "<< /Type /Annot /Subtype /Square /Rect [0 0 10 10] /C [{entries}] >>"
    ));
    let document = Document::open(&bytes[..]).expect("opens");
    assert!(matches!(
        document.page_annotation_details(0),
        Err(Error::TooMany {
            what: "annotation number array",
            limit: 4096
        })
    ));
}

#[test]
fn oversized_quad_points_array_is_refused_before_resolving_entries() {
    let entries = "99 0 R ".repeat(4097);
    let bytes = one_annotation(&format!(
        "<< /Type /Annot /Subtype /Highlight /Rect [0 0 10 10] /QuadPoints [{entries}] >>"
    ));
    let document = Document::open(&bytes[..]).expect("opens");
    assert!(matches!(
        document.page_annotation_details(0),
        Err(Error::TooMany {
            what: "annotation number array",
            limit: 4096
        })
    ));
}

#[test]
fn dash_array_over_its_ceiling_is_refused_before_resolving_entries() {
    // The malformed tail reference must not be resolved: the array ceiling
    // is checked first and the one extra entry is refused.
    let entries = format!("{}99 0 R ", "1 ".repeat(4096));
    let bytes = one_annotation(&format!(
        "<< /Type /Annot /Subtype /Square /Rect [0 0 10 10] /BS << /D [{entries}] >> >>"
    ));
    let document = Document::open(&bytes[..]).expect("opens");
    assert!(matches!(
        document.page_annotation_border_styles(0),
        Err(Error::TooMany {
            what: "annotation dash array",
            limit: 4096
        })
    ));
}

#[test]
fn border_array_ignores_entries_past_its_dash_slot() {
    let bytes = one_annotation(
        "<< /Type /Annot /Subtype /Square /Rect [0 0 10 10] /Border [0 0 2 [3 1.5] 99 0 R] >>",
    );
    let document = Document::open(&bytes[..]).expect("opens");
    let details = document.page_annotation_details(0).expect("details");
    assert_eq!(details[0].border_width, Some(2.0));
    assert_eq!(details[0].border_dashes, vec![3.0, 1.5]);
}

#[test]
fn blend_mode_array_stops_at_first_recognised_mode() {
    let bytes = one_annotation(
        "<< /Type /Annot /Subtype /Square /Rect [0 0 10 10] /BM [/Normal 99 0 R] >>",
    );
    let document = Document::open(&bytes[..]).expect("opens");
    let modes = document.page_annotation_blend_modes(0).expect("modes");
    assert_eq!(modes, vec![Some(String::from("Normal"))]);
}

#[test]
fn rect_array_is_checked_before_its_entries() {
    let bytes = one_annotation("<< /Type /Annot /Subtype /Square /Rect [0 0 10 10 99 0 R] >>");
    let document = Document::open(&bytes[..]).expect("opens");
    let error = document.page_annotation_rects(0).expect_err("five entries");
    assert!(
        matches!(error, Error::Malformed { what, .. } if what == "/Rect does not hold four numbers"),
        "{error:?}"
    );
}
