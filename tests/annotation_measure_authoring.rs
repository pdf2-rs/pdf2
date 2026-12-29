//! Annotation `/Measure` authoring for rectilinear and geospatial measures.

use pdf2::{
    CoordinateSystem, Document, Error, Geospatial, Measurement, MutableDocument, Object, ObjectId,
};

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

fn base() -> Vec<u8> {
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Rotate 90 \
         /Measure << /Type /Measure /Subtype /RL /R (page ratio) >> \
         /Annots [4 0 R 5 0 R] >>"
            .into(),
        "<< /Type /Annot /Subtype /Square /Rect [0 0 10 10] /Contents (keep) \
         /Measure << /Type /Measure /Subtype /RL /R (annot ratio) >> >>"
            .into(),
        "<< /Type /Annot /Subtype /FreeText /Rect [10 10 20 20] /Contents (note) >>".into(),
    ])
}

fn non_annotation_targets() -> Vec<u8> {
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] \
         /Annots [4 0 R 5 0 R 6 0 R 7 0 R] >>"
            .into(),
        "<< /Type /Annot /Subtype /Square /Rect [0 0 5 5] >>".into(),
        "42".into(),
        "<< /Type /Annot /Rect [0 0 5 5] >>".into(),
        "<< /Type /Catalog /Subtype /Square /Rect [0 0 5 5] >>".into(),
    ])
}

fn open(bytes: &[u8]) -> Document {
    Document::open(bytes).expect("document opens")
}

fn full_geospatial() -> Geospatial {
    Geospatial {
        bounds: vec![0.0, 0.0, 1.0, 0.0, 1.0, 1.0, 0.0, 1.0],
        gcs: CoordinateSystem {
            kind: Some("GEOGCS".into()),
            epsg: Some(4326),
            wkt: Some("GEOGCS[\"WGS 84\"]".into()),
        },
        dcs: Some(CoordinateSystem {
            kind: Some("PROJCS".into()),
            epsg: Some(3857),
            wkt: Some("PROJCS[\"Web Mercator\"]".into()),
        }),
        pdu: vec!["M".into(), "SQM".into(), "DEG".into()],
        gpts: vec![51.5, -0.12, 48.85, 2.35],
        lpts: vec![0.0, 0.0, 1.0, 1.0],
        pcsm: Some(vec![
            1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0,
        ]),
    }
}

fn minimal_geospatial() -> Geospatial {
    Geospatial {
        bounds: Vec::new(),
        gcs: CoordinateSystem {
            kind: None,
            epsg: None,
            wkt: None,
        },
        dcs: None,
        pdu: Vec::new(),
        gpts: vec![1.0, 2.0],
        lpts: Vec::new(),
        pcsm: None,
    }
}

fn annotation_dict(document: &Document, number: u32) -> pdf2::Dictionary {
    document
        .get_object(ObjectId::new(number, 0))
        .expect("annotation object")
        .as_dict()
        .cloned()
        .expect("annotation dictionary")
}

#[test]
fn annotation_measure_authoring_round_trips_and_preserves_keys() {
    let base = base();
    let measurement = Measurement {
        subtype: "RL".into(),
        scale_ratio: Some("1:50".into()),
    };
    let mut edit = MutableDocument::new(open(&base));
    edit.set_page_annotation_measure(0, 0, Some(&measurement))
        .expect("set annotation measure");
    let saved = edit.save_incremental().expect("save incremental");
    assert!(saved.starts_with(&base));

    let reopened = open(&saved);
    assert_eq!(
        reopened
            .annotation_measure(0, 0)
            .expect("read annotation measure"),
        Some(measurement.clone())
    );
    assert_eq!(
        reopened.annotation_measure(0, 1).expect("other annotation"),
        None
    );
    assert_eq!(
        reopened
            .annotation_geospatial(0, 0)
            .expect("rectilinear is not geo"),
        None
    );
    assert_eq!(
        reopened.measurements(0).expect("measurements"),
        vec![
            Measurement {
                subtype: "RL".into(),
                scale_ratio: Some("page ratio".into()),
            },
            measurement.clone(),
        ],
        "the page measure stays first and the annotation measure is updated"
    );
    let annotation = annotation_dict(&reopened, 4);
    assert_eq!(
        annotation
            .get(b"Contents")
            .and_then(Object::as_string)
            .map(pdf2::PdfString::text_value),
        Some("keep".into())
    );
    assert_eq!(annotation.get(b"Type"), Some(&Object::name("Annot")));
    assert_eq!(annotation.get(b"Subtype"), Some(&Object::name("Square")));
    assert!(annotation.contains_key(b"Rect"));
    assert_eq!(reopened.page(0).expect("page").rotate, 90);
    let other = annotation_dict(&reopened, 5);
    assert_eq!(
        other
            .get(b"Contents")
            .and_then(Object::as_string)
            .map(pdf2::PdfString::text_value),
        Some("note".into())
    );

    let mut edit = MutableDocument::new(open(&saved));
    edit.set_page_annotation_measure(0, 0, None)
        .expect("clear via set None");
    let saved = edit.save_incremental().expect("save incremental");
    let reopened = open(&saved);
    assert_eq!(reopened.annotation_measure(0, 0).expect("cleared"), None);
    assert_eq!(reopened.measurements(0).expect("measurements").len(), 1);
    let annotation = annotation_dict(&reopened, 4);
    assert_eq!(
        annotation
            .get(b"Contents")
            .and_then(Object::as_string)
            .map(pdf2::PdfString::text_value),
        Some("keep".into())
    );
    assert!(!annotation.contains_key(b"Measure"));
    assert_eq!(reopened.page(0).expect("page").rotate, 90);

    let mut edit = MutableDocument::new(open(&saved));
    edit.clear_page_annotation_measure(0, 0)
        .expect("clearing absent measure is a no-op");
    assert!(
        edit.changes().is_empty(),
        "no-op clear leaves the edit empty"
    );
}

#[test]
fn annotation_geospatial_authoring_round_trips_and_clears_only_geo() {
    let base = base();
    let full = full_geospatial();
    let mut edit = MutableDocument::new(open(&base));
    edit.set_page_annotation_geospatial(0, 1, Some(&full))
        .expect("set annotation geospatial");
    let saved = edit.save_incremental().expect("save incremental");
    assert!(saved.starts_with(&base));

    let reopened = open(&saved);
    assert_eq!(
        reopened
            .annotation_geospatial(0, 1)
            .expect("read annotation geospatial"),
        Some(full.clone())
    );
    assert_eq!(
        reopened
            .annotation_measure(0, 1)
            .expect("measure model sees GEO"),
        Some(Measurement {
            subtype: "GEO".into(),
            scale_ratio: None,
        })
    );
    let measures = reopened.measurements(0).expect("measurements");
    assert_eq!(measures.len(), 3);
    assert_eq!(measures[0].scale_ratio.as_deref(), Some("page ratio"));
    let annotation = annotation_dict(&reopened, 5);
    assert_eq!(
        annotation
            .get(b"Contents")
            .and_then(Object::as_string)
            .map(pdf2::PdfString::text_value),
        Some("note".into())
    );
    assert_eq!(annotation.get(b"Subtype"), Some(&Object::name("FreeText")));
    assert_eq!(reopened.page(0).expect("page").rotate, 90);

    let minimal = minimal_geospatial();
    let mut edit = MutableDocument::new(open(&saved));
    edit.set_page_annotation_geospatial(0, 1, Some(&minimal))
        .expect("overwrite with minimal geospatial");
    let saved = edit.save_incremental().expect("save incremental");
    let reopened = open(&saved);
    assert_eq!(
        reopened.annotation_geospatial(0, 1).expect("minimal"),
        Some(minimal)
    );

    let mut edit = MutableDocument::new(open(&saved));
    edit.set_page_annotation_geospatial(0, 1, None)
        .expect("clear annotation geospatial");
    let saved = edit.save_incremental().expect("save incremental");
    let reopened = open(&saved);
    assert_eq!(reopened.annotation_geospatial(0, 1).expect("cleared"), None);
    assert_eq!(reopened.annotation_measure(0, 1).expect("cleared"), None);
    assert_eq!(reopened.measurements(0).expect("measurements").len(), 2);

    // Clearing the geospatial kind leaves a rectilinear annotation measure
    // alone, and `clear_page_annotation_measure` removes either kind.
    let rectilinear = Measurement {
        subtype: "RL".into(),
        scale_ratio: Some("1:100".into()),
    };
    let mut edit = MutableDocument::new(open(&saved));
    edit.set_page_annotation_measure(0, 1, Some(&rectilinear))
        .expect("set rectilinear");
    edit.set_page_annotation_geospatial(0, 1, None)
        .expect("geo clear is a no-op on rectilinear");
    let saved = edit.save_incremental().expect("save incremental");
    let reopened = open(&saved);
    assert_eq!(
        reopened.annotation_measure(0, 1).expect("rectilinear kept"),
        Some(rectilinear)
    );

    let mut edit = MutableDocument::new(open(&saved));
    edit.clear_page_annotation_measure(0, 0)
        .expect("clear existing rectilinear measure");
    edit.clear_page_annotation_measure(0, 1)
        .expect("clear second rectilinear measure");
    let saved = edit.save_incremental().expect("save incremental");
    let reopened = open(&saved);
    assert_eq!(reopened.annotation_measure(0, 0).expect("cleared"), None);
    assert_eq!(reopened.annotation_measure(0, 1).expect("cleared"), None);
    let measures = reopened.measurements(0).expect("measurements");
    assert_eq!(measures.len(), 1, "the page measure stays");
    assert_eq!(measures[0].scale_ratio.as_deref(), Some("page ratio"));
    assert_eq!(reopened.page(0).expect("page").rotate, 90);
}

#[test]
fn annotation_measure_refuses_non_annotation_targets_atomically() {
    let base = non_annotation_targets();
    let measurement = Measurement {
        subtype: "RL".into(),
        scale_ratio: Some("1:1".into()),
    };
    let geospatial = minimal_geospatial();
    let mut edit = MutableDocument::new(open(&base));
    for annotation_index in 1..=4 {
        assert!(
            matches!(
                edit.set_page_annotation_measure(0, annotation_index, Some(&measurement)),
                Err(Error::Malformed { .. })
            ),
            "target {annotation_index} refused for rectilinear"
        );
        assert!(
            matches!(
                edit.set_page_annotation_geospatial(0, annotation_index, Some(&geospatial)),
                Err(Error::Malformed { .. })
            ),
            "target {annotation_index} refused for geospatial"
        );
        assert!(
            matches!(
                edit.clear_page_annotation_measure(0, annotation_index),
                Err(Error::Malformed { .. })
            ),
            "target {annotation_index} refused for clear"
        );
    }
    assert!(
        edit.changes().is_empty(),
        "refusals leave the overlay empty"
    );

    let document = open(&base);
    assert_eq!(
        document.annotation_measure(0, 0).expect("valid target"),
        None
    );
    assert_eq!(
        document.annotation_geospatial(0, 0).expect("valid target"),
        None
    );
    for annotation_index in 1..=4 {
        assert!(
            matches!(
                document.annotation_measure(0, annotation_index),
                Err(Error::Malformed { .. })
            ),
            "reader refuses target {annotation_index}"
        );
        assert!(
            matches!(
                document.annotation_geospatial(0, annotation_index),
                Err(Error::Malformed { .. })
            ),
            "geospatial reader refuses target {annotation_index}"
        );
    }
    assert!(matches!(
        document.annotation_measure(1, 0),
        Err(Error::Malformed { .. })
    ));
    assert!(matches!(
        document.annotation_geospatial(1, 0),
        Err(Error::Malformed { .. })
    ));
}

#[test]
fn annotation_rectilinear_measure_refuses_wrong_kinds_and_malformed_values_atomically() {
    let base = base();
    let mut edit = MutableDocument::new(open(&base));
    let cases = [
        Measurement {
            subtype: "GEO".into(),
            scale_ratio: None,
        },
        Measurement {
            subtype: String::new(),
            scale_ratio: None,
        },
        Measurement {
            subtype: "R\0L".into(),
            scale_ratio: None,
        },
        Measurement {
            subtype: "x".repeat(4097),
            scale_ratio: None,
        },
        Measurement {
            subtype: "RL".into(),
            scale_ratio: Some("x".repeat(4097)),
        },
    ];
    for (position, case) in cases.iter().enumerate() {
        let result = edit.set_page_annotation_measure(0, 0, Some(case));
        if position == 3 || position == 4 {
            assert!(
                matches!(result, Err(Error::TooMany { limit: 4096, .. })),
                "case {position}: {result:?}"
            );
        } else {
            assert!(
                matches!(result, Err(Error::Malformed { .. })),
                "case {position}: {result:?}"
            );
        }
    }
    assert!(matches!(
        edit.set_page_annotation_measure(
            2,
            0,
            Some(&Measurement {
                subtype: "RL".into(),
                scale_ratio: None,
            })
        ),
        Err(Error::Malformed { .. })
    ));
    assert!(
        edit.changes().is_empty(),
        "refusals leave the overlay empty"
    );
}

#[test]
fn annotation_geospatial_refuses_malformed_values_atomically() {
    let base = base();
    let full = full_geospatial();
    let mut edit = MutableDocument::new(open(&base));

    let mut bad_matrix = full.clone();
    bad_matrix.pcsm = Some(vec![1.0; 11]);
    assert!(matches!(
        edit.set_page_annotation_geospatial(0, 0, Some(&bad_matrix)),
        Err(Error::Malformed { .. })
    ));

    let mut non_finite = full.clone();
    non_finite.bounds.push(f64::NAN);
    assert!(matches!(
        edit.set_page_annotation_geospatial(0, 0, Some(&non_finite)),
        Err(Error::Malformed { .. })
    ));

    let mut infinite = full.clone();
    infinite.gpts.push(f64::INFINITY);
    assert!(matches!(
        edit.set_page_annotation_geospatial(0, 0, Some(&infinite)),
        Err(Error::Malformed { .. })
    ));

    let mut empty_pdu = full.clone();
    empty_pdu.pdu.push(String::new());
    assert!(matches!(
        edit.set_page_annotation_geospatial(0, 0, Some(&empty_pdu)),
        Err(Error::Malformed { .. })
    ));

    let mut empty_kind = full.clone();
    empty_kind.gcs.kind = Some(String::new());
    assert!(matches!(
        edit.set_page_annotation_geospatial(0, 0, Some(&empty_kind)),
        Err(Error::Malformed { .. })
    ));

    let mut long_wkt = full.clone();
    long_wkt.gcs.wkt = Some("x".repeat(4097));
    assert!(matches!(
        edit.set_page_annotation_geospatial(0, 0, Some(&long_wkt)),
        Err(Error::TooMany { limit: 4096, .. })
    ));

    let mut too_many = full;
    too_many.bounds = vec![0.0; 4097];
    assert!(matches!(
        edit.set_page_annotation_geospatial(0, 0, Some(&too_many)),
        Err(Error::TooMany { limit: 4096, .. })
    ));

    assert!(matches!(
        edit.set_page_annotation_geospatial(2, 0, Some(&minimal_geospatial())),
        Err(Error::Malformed { .. })
    ));
    assert!(
        edit.changes().is_empty(),
        "refusals leave the overlay empty"
    );
}
