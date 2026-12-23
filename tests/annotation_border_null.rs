//! Null `/BS` entries are absent (7.3.9), not malformed and not resets.
//!
//! `/BS null` and an indirect reference to null take the default border style,
//! while `/BS /W null` takes the Table 166 default width of 1.0 and still
//! reads the style and dash entries beside it.

use pdf2::Document;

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

fn bordered_annotations() -> Vec<u8> {
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Annots [4 0 R 5 0 R 6 0 R] >>"
            .into(),
        "<< /Type /Annot /Subtype /Square /Rect [0 0 10 10] /BS << /W null /S /D /D [3 2] >> >>"
            .into(),
        "<< /Type /Annot /Subtype /Square /Rect [20 0 30 10] /BS null >>".into(),
        "<< /Type /Annot /Subtype /Square /Rect [40 0 50 10] /BS 7 0 R >>".into(),
        "null".into(),
    ])
}

#[test]
fn null_border_style_entries_take_their_defaults() {
    let bytes = bordered_annotations();
    let document = Document::open(&bytes[..]).expect("opens");
    let styles = document
        .page_annotation_border_styles(0)
        .expect("null /BS entries are absent, not malformed");
    assert_eq!(styles.len(), 3);

    let dashed = styles[0]
        .as_ref()
        .expect("the /BS dictionary is still read");
    assert_eq!(dashed.width, 1.0, "`/W null` takes Table 166's default 1.0");
    assert_eq!(dashed.style, "D");
    assert_eq!(dashed.dashes, vec![3.0, 2.0]);

    assert_eq!(styles[1], None, "`/BS null` is absent");
    assert_eq!(
        styles[2], None,
        "an indirect `/BS` resolving to null is absent"
    );
}
