//! Geospatial measure readers ignore direct arrays without resolving entries.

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

fn geospatial(measure: &str) -> Document {
    Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Measure {measure} >>"),
    ]))
    .expect("opens")
}

fn assert_malformed<T: std::fmt::Debug>(result: pdf2::Result<T>, what: &str) {
    let error = result.expect_err("shape check must refuse the array");
    assert!(
        matches!(error, Error::Malformed { what: actual, .. } if actual == what),
        "expected Malformed {what:?}, got {error:?}"
    );
}

#[test]
fn measure_direct_array_is_ignored_without_resolving() {
    let document = geospatial("[99 0 R]");
    assert!(document.geospatial(0).expect("geospatial").is_none());
}

#[test]
fn subtype_direct_array_is_not_geospatial_without_resolving() {
    let document = geospatial("<< /Subtype [99 0 R] /GCS << /Type /GEOGCS >> /GPTS [1 2] >>");
    assert!(document.geospatial(0).expect("geospatial").is_none());
}

#[test]
fn gcs_direct_array_is_refused_without_resolving() {
    let document = geospatial("<< /Subtype /GEO /GCS [99 0 R] /GPTS [1 2] >>");
    assert_malformed(
        document.geospatial(0),
        "a geospatial coordinate system must be a dictionary",
    );
}

#[test]
fn dcs_direct_array_is_refused_without_resolving() {
    let document =
        geospatial("<< /Subtype /GEO /GCS << /Type /GEOGCS >> /DCS [99 0 R] /GPTS [1 2] >>");
    assert_malformed(
        document.geospatial(0),
        "a geospatial coordinate system must be a dictionary",
    );
}

#[test]
fn coordinate_system_string_arrays_are_ignored_without_resolving() {
    let document = geospatial(
        "<< /Subtype /GEO /GCS << /Type [99 0 R] /EPSG [99 0 R] /WKT [99 0 R] >> \
         /GPTS [1 2] >>",
    );
    let geo = document
        .geospatial(0)
        .expect("geospatial")
        .expect("geospatial measure");
    assert_eq!(geo.gcs.kind, None);
    assert_eq!(geo.gcs.epsg, None);
    assert_eq!(geo.gcs.wkt, None);
    assert_eq!(geo.gpts, vec![1.0, 2.0]);
}

#[test]
fn pdu_nested_direct_array_is_refused_without_resolving() {
    let document =
        geospatial("<< /Subtype /GEO /GCS << /Type /GEOGCS >> /GPTS [1 2] /PDU [[99 0 R]] >>");
    assert_malformed(
        document.geospatial(0),
        "geospatial /PDU entries must be names",
    );
}

#[test]
fn gpts_nested_direct_array_is_refused_without_resolving() {
    let document = geospatial("<< /Subtype /GEO /GCS << /Type /GEOGCS >> /GPTS [[99 0 R]] >>");
    assert_malformed(
        document.geospatial(0),
        "a geospatial array must contain only numbers",
    );
}
