//! Annotation `/ExData` reader validation: entry keys must be non-empty,
//! NUL-free and unique, and `/Type` / `/Subtype` names must not contain NUL.

use pdf2::{AnnotationExData, AnnotationExDataValue, Document, Error};

fn pdf(objects: &[&str]) -> Vec<u8> {
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::with_capacity(objects.len());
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

fn with_annotation(exdata: &str) -> Vec<u8> {
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Annots [4 0 R] >>",
        &format!("<< /Type /Annot /Subtype /Geospatial /Rect [0 0 10 10] /ExData {exdata} >>"),
    ])
}

fn read_exdata(exdata: &str) -> Result<Vec<Option<AnnotationExData>>, Error> {
    let bytes = with_annotation(exdata);
    Document::open(bytes)
        .expect("opens")
        .page_annotation_exdata(0)
}

fn malformed_what(exdata: &str) -> &'static str {
    match read_exdata(exdata).expect_err("malformed /ExData refused") {
        Error::Malformed { what, .. } => what,
        other => panic!("{exdata}: unexpected error {other:?}"),
    }
}

#[test]
fn valid_exdata_reads_keys_and_names() {
    assert_eq!(
        read_exdata("<< /Type /ExData /Subtype /Geospatial /Name /UTM /Count 2 /Active true >>")
            .expect("valid exdata"),
        vec![Some(AnnotationExData {
            type_name: Some("ExData".into()),
            subtype: Some("Geospatial".into()),
            entries: vec![
                ("Name".into(), AnnotationExDataValue::Name("UTM".into())),
                ("Count".into(), AnnotationExDataValue::Integer(2)),
                ("Active".into(), AnnotationExDataValue::Boolean(true)),
            ],
        })]
    );
}

#[test]
fn empty_entry_key_is_refused() {
    assert_eq!(
        malformed_what("<< / 1 >>"),
        "an annotation /ExData entry key must not be empty or contain NUL"
    );
}

#[test]
fn nul_in_entry_key_is_refused() {
    assert_eq!(
        malformed_what("<< /A#00B 1 >>"),
        "an annotation /ExData entry key must not be empty or contain NUL"
    );
}

#[test]
fn duplicate_entry_keys_are_refused() {
    // Distinct name bytes that collapse to the same lossy key string.
    assert_eq!(
        malformed_what("<< /A#ff 1 /A#fe 2 >>"),
        "an annotation /ExData entry key must be unique"
    );
}

#[test]
fn nul_in_type_name_is_refused() {
    assert_eq!(
        malformed_what("<< /Type /Ex#00Data >>"),
        "an annotation /ExData /Type must not be empty or contain NUL"
    );
}

#[test]
fn nul_in_subtype_name_is_refused() {
    assert_eq!(
        malformed_what("<< /Subtype /Geo#00spatial >>"),
        "an annotation /ExData /Subtype must not be empty or contain NUL"
    );
}
