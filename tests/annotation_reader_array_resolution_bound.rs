//! Annotation measurement and file-attachment readers ignore direct arrays
//! without resolving their entries.

use pdf2::{Document, Error, Measurement};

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

fn measured(page_extra: &str, annotation_extra: &str) -> Document {
    Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] \
             /Annots [4 0 R] {page_extra} >>"
        ),
        format!("<< /Type /Annot /Subtype /Square /Rect [0 0 5 5] {annotation_extra} >>"),
    ]))
    .expect("opens")
}

#[test]
fn page_measure_direct_array_is_ignored_without_resolving() {
    let document = measured("/Measure [99 0 R]", "");
    assert!(document.measurements(0).expect("measurements").is_empty());
}

#[test]
fn measure_type_direct_array_is_ignored_without_resolving() {
    let document = measured("/Measure << /Type [99 0 R] /Subtype /RL >>", "");
    assert_eq!(
        document.measurements(0).expect("measurements"),
        vec![Measurement {
            subtype: "RL".into(),
            scale_ratio: None,
        }]
    );
}

#[test]
fn measure_string_entries_direct_arrays_are_ignored_without_resolving() {
    let document = measured("/Measure << /Subtype [99 0 R] /R [99 0 R] >>", "");
    assert_eq!(
        document.measurements(0).expect("measurements"),
        vec![Measurement {
            subtype: String::new(),
            scale_ratio: None,
        }]
    );
}

#[test]
fn annotation_measure_direct_array_is_ignored_without_resolving() {
    let document = measured("", "/Measure [[99 0 R]]");
    assert!(document.measurements(0).expect("measurements").is_empty());
}

#[test]
fn page_annotations_nested_direct_array_is_ignored_without_resolving() {
    let document = Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Annots [[99 0 R]] >>".into(),
    ]))
    .expect("opens");
    assert!(document.measurements(0).expect("measurements").is_empty());
}

#[test]
fn file_attachment_ef_direct_array_is_refused_without_resolving() {
    let document = Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Annots [4 0 R] >>".into(),
        "<< /Type /Annot /Subtype /FileAttachment /Rect [0 0 5 5] \
         /FS << /F (note.txt) /EF [99 0 R] >> >>"
            .into(),
    ]))
    .expect("opens");
    let error = document
        .file_attachment_annotations(0)
        .expect_err("a direct /EF array is not a dictionary");
    assert!(
        matches!(
            error,
            Error::Malformed { what, .. }
                if what == "a file specification /EF is not a dictionary"
        ),
        "{error:?}"
    );
}
