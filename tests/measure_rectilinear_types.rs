//! Rectilinear `/Measure` `/Type` and `/Subtype` values must be names when
//! present: wrong types are malformed, while names of another kind select no
//! rectilinear measure (§12.9.1 Table 267).

use pdf2::{Document, Error, RectilinearMeasure};

fn pdf(objects: &[String]) -> Vec<u8> {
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

fn open(bytes: &[u8]) -> Document {
    Document::open(bytes).expect("document opens")
}

fn page_with_measure(measure: &str) -> Vec<u8> {
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Measure {measure} >>"),
    ])
}

fn page_with_indirect_measure(body: &str) -> Vec<u8> {
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Measure 4 0 R >>".into(),
        body.into(),
    ])
}

#[test]
fn rectilinear_measure_accepts_measure_rl_names() {
    let document = open(&page_with_measure("<< /Type /Measure /Subtype /RL >>"));
    assert_eq!(
        document
            .page_rectilinear_measure(0)
            .expect("valid measure and RL subtype"),
        Some(RectilinearMeasure::default())
    );
}

#[test]
fn rectilinear_measure_rejects_wrong_type_and_subtype_values() {
    let wrong_types = [
        "<< /Type 42 >>",
        "<< /Type (Measure) >>",
        "<< /Type [ /Measure ] >>",
        "<< /Subtype 42 >>",
        "<< /Subtype (RL) >>",
    ];
    for measure in wrong_types {
        let document = open(&page_with_measure(measure));
        let result = document.page_rectilinear_measure(0);
        assert!(
            matches!(result, Err(Error::Malformed { .. })),
            "expected malformed measure for {measure}, got {result:?}"
        );
    }

    for measure in ["<< /Subtype /Keep >>", "<< /Subtype /GEO >>"] {
        let document = open(&page_with_measure(measure));
        assert_eq!(
            document
                .page_rectilinear_measure(0)
                .expect("other subtype name is not rectilinear"),
            None,
            "{measure}"
        );
    }

    let indirect = open(&page_with_indirect_measure("<< /Type 5 >>"));
    assert!(matches!(
        indirect.page_rectilinear_measure(0),
        Err(Error::Malformed { .. })
    ));

    let nested = open(&page_with_measure("<< /X [<< /U (ft) /C 1 /Type 7 >>] >>"));
    assert!(matches!(
        nested.page_rectilinear_measure(0),
        Err(Error::Malformed { .. })
    ));
}
