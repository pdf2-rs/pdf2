use pdf2::{Document, Error};

fn pdf(bodies: &[String]) -> Vec<u8> {
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::new();
    for (index, body) in bodies.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n{}\nendobj\n", index + 1, body).as_bytes());
    }
    let xref = out.len();
    out.extend_from_slice(
        format!("xref\n0 {}\n0000000000 65535 f \n", bodies.len() + 1).as_bytes(),
    );
    for offset in offsets {
        out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
            bodies.len() + 1
        )
        .as_bytes(),
    );
    out
}

#[test]
fn an_oversized_geospatial_measure_dictionary_is_refused() {
    let mut measure = String::from("<< /Subtype /GEO /GCS << /Type /GEOGCS >> /GPTS [0 0]");
    for index in 0..4096 {
        measure.push_str(&format!(" /K{index} 0"));
    }
    measure.push_str(" >>");
    let bytes = pdf(&[
        r"<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        r"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Measure {measure} >>"),
    ]);
    let document = Document::open(bytes).expect("opens");
    let error = document
        .geospatial(0)
        .expect_err("an oversized measure is refused");
    assert!(matches!(
        error,
        Error::TooMany {
            what: "a geospatial /Measure dictionary's entries",
            limit: 4096
        }
    ));
}
