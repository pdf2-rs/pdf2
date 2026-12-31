//! Direct `/Collection /Colors` arrays are length-checked before resolution.

use pdf2::{CollectionColors, Document, Error};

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

fn with_color(background: &str, object4: &str) -> Document {
    Document::open(pdf(&[
        format!(
            "<< /Type /Catalog /Pages 2 0 R \
             /Collection << /Colors << /Background {background} >> >> >>"
        ),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>".into(),
        object4.into(),
    ]))
    .expect("opens")
}

fn assert_malformed(result: pdf2::Result<Option<CollectionColors>>, what: &str) {
    let error = result.expect_err("shape check must refuse the array");
    assert!(
        matches!(error, Error::Malformed { what: actual, .. } if actual == what),
        "expected Malformed {what:?}, got {error:?}"
    );
}

#[test]
fn overlong_direct_color_array_is_refused_before_entry_resolution() {
    assert_malformed(
        with_color("[1 0.5 0.25 0]", "[0.25 0.5 0.75]").collection_colors(),
        "a collection /Colors color must hold three numbers",
    );
    assert_malformed(
        with_color("[/red 0 0 0]", "[0.25 0.5 0.75]").collection_colors(),
        "a collection /Colors color must hold three numbers",
    );
}

#[test]
fn overlong_indirect_color_array_is_refused() {
    assert_malformed(
        with_color("4 0 R", "[1 0.5 0.25 0]").collection_colors(),
        "a collection /Colors color must hold three numbers",
    );
}

#[test]
fn valid_direct_and_indirect_color_arrays_are_read() {
    assert_eq!(
        with_color("[0.25 0.5 0.75]", "[0.5 0.5 0.5]")
            .collection_colors()
            .expect("reads"),
        Some(CollectionColors {
            background: Some([0.25, 0.5, 0.75]),
            ..CollectionColors::default()
        })
    );
    assert_eq!(
        with_color("4 0 R", "[0.25 0.5 0.75]")
            .collection_colors()
            .expect("reads"),
        Some(CollectionColors {
            background: Some([0.25, 0.5, 0.75]),
            ..CollectionColors::default()
        })
    );
}
