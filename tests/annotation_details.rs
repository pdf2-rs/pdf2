//! The complete annotation detail record reads every annotation field in one pass.

use pdf2::{Document, ObjectId, Rect};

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
    out.extend_from_slice(b"trailer\n<< /Size 6 /Root 1 0 R >>\n");
    out.extend_from_slice(format!("startxref\n{xref}\n%%EOF\n").as_bytes());
    out
}

#[test]
fn annotation_details_read_metadata_border_colour_and_quads() {
    let document = Document::open(pdf(&[
        ("1", "<< /Type /Catalog /Pages 2 0 R >>"),
        ("2", "<< /Type /Pages /Kids [3 0 R] /Count 1 >>"),
        (
            "3",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R 5 0 R] >>",
        ),
        (
            "4",
            "<< /Type /Annot /Subtype /Text /Rect [10 20 30 40] /Contents (Body) \
             /T (Author) /Subj (Topic) /CA 0.5 /M (D:20260102030405Z) /NM (uniq) \
             /BS << /W 2 /D [3 1] >> /C [1 0.5 0] /QuadPoints [1 2 3 4 5 6 7 8] >>",
        ),
        ("5", "<< /Type /Annot /Subtype /Square /Rect [0 0 5 5] >>"),
    ]))
    .expect("open");
    let details = document.page_annotation_details(0).expect("details");
    assert_eq!(details.len(), 2);
    let first = &details[0];
    assert_eq!(first.id, Some(ObjectId::new(4, 0)));
    assert_eq!(first.subtype, "Text");
    assert_eq!(first.rect, Rect::new(10.0, 20.0, 30.0, 40.0));
    assert_eq!(first.contents.as_deref(), Some("Body"));
    assert_eq!(first.title.as_deref(), Some("Author"));
    assert_eq!(first.subject.as_deref(), Some("Topic"));
    assert_eq!(first.opacity, 0.5);
    assert!(first.modification_date.is_some());
    assert_eq!(first.unique_name.as_deref(), Some("uniq"));
    assert_eq!(first.border_width, Some(2.0));
    assert_eq!(first.border_dashes, vec![3.0, 1.0]);
    assert_eq!(first.colour, vec![1.0, 0.5, 0.0]);
    assert_eq!(
        first.quad_points,
        vec![(1.0, 2.0), (3.0, 4.0), (5.0, 6.0), (7.0, 8.0)]
    );
    let second = &details[1];
    assert_eq!(second.subtype, "Square");
    assert_eq!(second.opacity, 1.0);
    assert!(second.unique_name.is_none());
    assert!(second.border_dashes.is_empty());
    assert!(second.colour.is_empty());
    assert!(second.quad_points.is_empty());
}

#[test]
fn a_legacy_border_array_exposes_its_dash_pattern() {
    let document = Document::open(pdf(&[
        ("1", "<< /Type /Catalog /Pages 2 0 R >>"),
        ("2", "<< /Type /Pages /Kids [3 0 R] /Count 1 >>"),
        (
            "3",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R 5 0 R] >>",
        ),
        (
            "4",
            "<< /Type /Annot /Subtype /Square /Rect [0 0 10 10] \
             /Border [0 0 2 [3 1.5]] >>",
        ),
        (
            "5",
            "<< /Type /Annot /Subtype /Square /Rect [10 10 20 20] \
             /Border [1 1 0 null] >>",
        ),
    ]))
    .expect("open");
    let details = document.page_annotation_details(0).expect("details");
    assert_eq!(details[0].border_width, Some(2.0));
    assert_eq!(details[0].border_dashes, vec![3.0, 1.5]);
    assert_eq!(details[1].border_width, Some(0.0));
    assert!(details[1].border_dashes.is_empty());
}

#[test]
fn a_border_style_without_width_uses_the_specification_default() {
    let document = Document::open(pdf(&[
        ("1", "<< /Type /Catalog /Pages 2 0 R >>"),
        ("2", "<< /Type /Pages /Kids [3 0 R] /Count 1 >>"),
        (
            "3",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R] >>",
        ),
        (
            "4",
            "<< /Type /Annot /Subtype /Square /Rect [0 0 10 10] \
             /BS << /S /S /D [2 1] >> /Border [0 0 7 [9]] >>",
        ),
    ]))
    .expect("open");
    let details = document.page_annotation_details(0).expect("details");
    assert_eq!(details.len(), 1);
    // Table 166: BorderStyle /W defaults to 1; a present /BS takes
    // precedence over /Border, whose width of 7 is therefore ignored.
    assert_eq!(details[0].border_width, Some(1.0));
    assert_eq!(details[0].border_dashes, vec![2.0, 1.0]);
}
