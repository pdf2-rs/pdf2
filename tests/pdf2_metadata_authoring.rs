//! PDF 2.0 measurement, geospatial and requirement authoring through the overlay.

use pdf2::{
    CoordinateSystem, Document, DocumentRequirement, Error, Geospatial, Measurement,
    MutableDocument, Object, ObjectId,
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

fn base_with_measure_page() -> Vec<u8> {
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /Lang (en-US) /PageLayout /SinglePage >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Rotate 90 /Annots [5 0 R] >>"
            .to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>".to_owned(),
        "<< /Type /Annot /Subtype /Square /Rect [0 0 10 10] \
         /Measure << /Type /Measure /Subtype /RL /R (annot ratio) >> >>"
            .to_owned(),
    ])
}

fn catalog_of(edit: &MutableDocument) -> pdf2::Dictionary {
    edit.get_object(ObjectId::new(1, 0))
        .expect("catalog")
        .as_dict()
        .cloned()
        .expect("catalog is a dictionary")
}

fn open(bytes: &[u8]) -> Document {
    Document::open(bytes).expect("document opens")
}

#[test]
fn page_measurement_authoring_round_trips_and_clears() {
    let base = base_with_measure_page();
    let mut edit = MutableDocument::new(open(&base));
    let measurement = Measurement {
        subtype: "RL".to_owned(),
        scale_ratio: Some("1 in = 1 ft".to_owned()),
    };
    edit.set_page_measurement(0, Some(&measurement))
        .expect("set measurement");
    let saved = edit.save_incremental().expect("save incremental");
    assert!(saved.starts_with(&base));

    let reopened = open(&saved);
    let measures = reopened.measurements(0).expect("measurements");
    assert_eq!(measures.len(), 2);
    assert_eq!(measures[0], measurement);
    assert_eq!(measures[1].scale_ratio.as_deref(), Some("annot ratio"));
    assert_eq!(reopened.page(0).expect("page").rotate, 90);
    let catalog = reopened.catalog().expect("catalog");
    let catalog = catalog.as_dict().expect("catalog dictionary");
    assert_eq!(
        catalog
            .get(b"Lang")
            .and_then(Object::as_string)
            .map(pdf2::PdfString::text_value),
        Some("en-US".to_owned())
    );

    let bare = Measurement {
        subtype: "RL".to_owned(),
        scale_ratio: None,
    };
    let mut edit = MutableDocument::new(open(&saved));
    edit.set_page_measurement(0, Some(&bare))
        .expect("overwrite measurement");
    let saved = edit.save_incremental().expect("save incremental");
    let reopened = open(&saved);
    let measures = reopened.measurements(0).expect("measurements");
    assert_eq!(measures[0], bare);
    assert_eq!(measures[0].scale_ratio, None);

    let mut edit = MutableDocument::new(open(&saved));
    edit.clear_page_measurement(0).expect("clear measurement");
    let saved = edit.save_incremental().expect("save incremental");
    let reopened = open(&saved);
    let measures = reopened.measurements(0).expect("measurements");
    assert_eq!(measures.len(), 1, "the annotation measure stays");
    assert_eq!(measures[0].scale_ratio.as_deref(), Some("annot ratio"));
    assert_eq!(reopened.page(0).expect("page").rotate, 90);
}

#[test]
fn page_measurement_authoring_refuses_invalid_values_atomically() {
    let base = base_with_measure_page();
    let mut edit = MutableDocument::new(open(&base));
    let empty = Measurement {
        subtype: String::new(),
        scale_ratio: None,
    };
    assert!(matches!(
        edit.set_page_measurement(0, Some(&empty)),
        Err(Error::Malformed { .. })
    ));
    let nul = Measurement {
        subtype: "R\0L".to_owned(),
        scale_ratio: None,
    };
    assert!(matches!(
        edit.set_page_measurement(0, Some(&nul)),
        Err(Error::Malformed { .. })
    ));
    let long_subtype = Measurement {
        subtype: "x".repeat(4097),
        scale_ratio: None,
    };
    assert!(matches!(
        edit.set_page_measurement(0, Some(&long_subtype)),
        Err(Error::TooMany { limit: 4096, .. })
    ));
    let long_ratio = Measurement {
        subtype: "RL".to_owned(),
        scale_ratio: Some("x".repeat(4097)),
    };
    assert!(matches!(
        edit.set_page_measurement(0, Some(&long_ratio)),
        Err(Error::TooMany { limit: 4096, .. })
    ));
    let valid = Measurement {
        subtype: "RL".to_owned(),
        scale_ratio: Some("1:1".to_owned()),
    };
    assert!(edit.set_page_measurement(2, Some(&valid)).is_err());
    assert!(edit.changes().is_empty(), "a refused write changes nothing");
}

fn full_geospatial() -> Geospatial {
    Geospatial {
        bounds: vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0, 0.0],
        gcs: CoordinateSystem {
            kind: Some("GEOGCS".to_owned()),
            epsg: Some(4326),
            wkt: Some("GEOGCS[\"WGS 84\"]".to_owned()),
        },
        dcs: Some(CoordinateSystem {
            kind: Some("PROJCS".to_owned()),
            epsg: Some(3857),
            wkt: Some("PROJCS[\"WGS 84 / Web Mercator\"]".to_owned()),
        }),
        pdu: vec!["M".to_owned(), "SQM".to_owned(), "DEG".to_owned()],
        gpts: vec![51.5, -0.12, 48.85, 2.35],
        lpts: vec![0.0, 0.0, 1.0, 1.0],
        pcsm: Some(vec![
            1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0,
        ]),
    }
}

#[test]
fn geospatial_authoring_round_trips_full_and_minimal_dictionaries() {
    let base = base_with_measure_page();
    let full = full_geospatial();
    let mut edit = MutableDocument::new(open(&base));
    edit.set_page_geospatial(0, Some(&full))
        .expect("set geospatial");
    let saved = edit.save_incremental().expect("save incremental");
    let reopened = open(&saved);
    assert_eq!(
        reopened.geospatial(0).expect("geospatial"),
        Some(full.clone())
    );
    let measures = reopened.measurements(0).expect("measurements");
    assert_eq!(measures[0].subtype, "GEO");
    assert_eq!(measures[1].scale_ratio.as_deref(), Some("annot ratio"));
    assert_eq!(reopened.page(0).expect("page").rotate, 90);

    let minimal = Geospatial {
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
    };
    let mut edit = MutableDocument::new(open(&saved));
    edit.set_page_geospatial(0, Some(&minimal))
        .expect("set minimal geospatial");
    let saved = edit.save_incremental().expect("save incremental");
    let reopened = open(&saved);
    assert_eq!(
        reopened.geospatial(0).expect("geospatial"),
        Some(minimal.clone())
    );

    let mut edit = MutableDocument::new(open(&saved));
    edit.clear_page_geospatial(0).expect("clear geospatial");
    let saved = edit.save_incremental().expect("save incremental");
    let reopened = open(&saved);
    assert_eq!(reopened.geospatial(0).expect("geospatial"), None);
    let measures = reopened.measurements(0).expect("measurements");
    assert_eq!(measures.len(), 1, "the annotation measure stays");
    assert_eq!(measures[0].scale_ratio.as_deref(), Some("annot ratio"));
    assert_eq!(reopened.page(0).expect("page").rotate, 90);
}

#[test]
fn clearing_geospatial_keeps_a_rectilinear_measure() {
    let base = base_with_measure_page();
    let measurement = Measurement {
        subtype: "RL".to_owned(),
        scale_ratio: Some("1:100".to_owned()),
    };
    let mut edit = MutableDocument::new(open(&base));
    edit.set_page_measurement(0, Some(&measurement))
        .expect("set measurement");
    edit.clear_page_geospatial(0)
        .expect("clear geospatial no-op");
    let saved = edit.save_incremental().expect("save incremental");
    let reopened = open(&saved);
    assert_eq!(reopened.geospatial(0).expect("geospatial"), None);
    let measures = reopened.measurements(0).expect("measurements");
    assert_eq!(measures.len(), 2);
    assert_eq!(measures[0], measurement);
}

#[test]
fn geospatial_authoring_refuses_invalid_values_atomically() {
    let base = base_with_measure_page();
    let full = full_geospatial();
    let mut edit = MutableDocument::new(open(&base));

    let mut bad_matrix = full.clone();
    bad_matrix.pcsm = Some(vec![1.0; 11]);
    assert!(matches!(
        edit.set_page_geospatial(0, Some(&bad_matrix)),
        Err(Error::Malformed { .. })
    ));

    let mut non_finite = full.clone();
    non_finite.gpts[0] = f64::NAN;
    assert!(matches!(
        edit.set_page_geospatial(0, Some(&non_finite)),
        Err(Error::Malformed { .. })
    ));

    let mut too_many_bounds = full.clone();
    too_many_bounds.bounds = vec![0.0; 4097];
    assert!(matches!(
        edit.set_page_geospatial(0, Some(&too_many_bounds)),
        Err(Error::TooMany { limit: 4096, .. })
    ));

    let mut too_many_pdu = full.clone();
    too_many_pdu.pdu = vec!["M".to_owned(); 4097];
    assert!(matches!(
        edit.set_page_geospatial(0, Some(&too_many_pdu)),
        Err(Error::TooMany { limit: 4096, .. })
    ));

    let mut empty_pdu = full.clone();
    empty_pdu.pdu = vec![String::new()];
    assert!(matches!(
        edit.set_page_geospatial(0, Some(&empty_pdu)),
        Err(Error::Malformed { .. })
    ));

    let mut empty_kind = full.clone();
    empty_kind.gcs.kind = Some(String::new());
    assert!(matches!(
        edit.set_page_geospatial(0, Some(&empty_kind)),
        Err(Error::Malformed { .. })
    ));

    let mut long_wkt = full.clone();
    long_wkt.gcs.wkt = Some("x".repeat(4097));
    assert!(matches!(
        edit.set_page_geospatial(0, Some(&long_wkt)),
        Err(Error::TooMany { limit: 4096, .. })
    ));

    assert!(edit.set_page_geospatial(2, Some(&full)).is_err());
    assert!(edit.changes().is_empty(), "a refused write changes nothing");
}

#[test]
fn requirement_authoring_round_trips_and_clears_catalog_array() {
    let base = base_with_measure_page();
    let requirements = vec![
        DocumentRequirement {
            requirement_type: Some("Requirement".to_owned()),
            subtype: "PDFA".to_owned(),
            version: Some("1".to_owned()),
            info: Some("Archive".to_owned()),
        },
        DocumentRequirement {
            requirement_type: None,
            subtype: "Other".to_owned(),
            version: None,
            info: None,
        },
    ];
    let mut edit = MutableDocument::new(open(&base));
    edit.set_requirements(&requirements)
        .expect("set requirements");
    let catalog = catalog_of(&edit);
    let Some(Object::Array(items)) = catalog.get(b"Requirements") else {
        panic!("overlay lacks /Requirements");
    };
    let Some(Object::Dictionary(first)) = items.first() else {
        panic!("the first requirement is a dictionary");
    };
    assert_eq!(first.get(b"Type"), Some(&Object::name("Requirement")));
    assert_eq!(first.get(b"S"), Some(&Object::name("PDFA")));
    assert_eq!(
        first
            .get(b"V")
            .and_then(Object::as_string)
            .map(pdf2::PdfString::text_value),
        Some("1".to_owned())
    );
    assert_eq!(
        first
            .get(b"Info")
            .and_then(Object::as_string)
            .map(pdf2::PdfString::text_value),
        Some("Archive".to_owned())
    );
    let Some(Object::Dictionary(second)) = items.get(1) else {
        panic!("the second requirement is a dictionary");
    };
    assert_eq!(second.get(b"Type"), None);
    assert_eq!(second.get(b"V"), None);
    assert_eq!(second.get(b"Info"), None);

    let saved = edit.save_incremental().expect("save incremental");
    assert!(saved.starts_with(&base));
    let reopened = open(&saved);
    assert_eq!(reopened.requirements().expect("requirements"), requirements);
    assert_eq!(reopened.requirement_count().expect("count"), 2);
    assert_eq!(
        reopened.requirement_subtypes().expect("subtypes"),
        vec!["PDFA".to_owned(), "Other".to_owned()]
    );
    assert_eq!(
        reopened.requirement_types().expect("types"),
        vec![Some("Requirement".to_owned()), None]
    );
    assert_eq!(
        reopened.requirement_versions().expect("versions"),
        vec![Some("1".to_owned()), None]
    );
    assert_eq!(
        reopened.requirement_infos().expect("infos"),
        vec![Some("Archive".to_owned()), None]
    );
    let catalog = reopened.catalog().expect("catalog");
    let catalog = catalog.as_dict().expect("catalog dictionary");
    assert_eq!(
        catalog
            .get(b"Lang")
            .and_then(Object::as_string)
            .map(pdf2::PdfString::text_value),
        Some("en-US".to_owned())
    );
    assert_eq!(
        catalog.get(b"PageLayout"),
        Some(&Object::name("SinglePage"))
    );

    let mut edit = MutableDocument::new(open(&saved));
    edit.clear_requirements().expect("clear requirements");
    let saved = edit.save_incremental().expect("save incremental");
    let reopened = open(&saved);
    assert!(reopened.requirements().expect("requirements").is_empty());
    assert_eq!(
        reopened
            .catalog()
            .expect("catalog")
            .as_dict()
            .and_then(|dict| dict.get(b"Lang"))
            .and_then(Object::as_string)
            .map(pdf2::PdfString::text_value),
        Some("en-US".to_owned())
    );

    let mut edit = MutableDocument::new(open(&saved));
    edit.set_requirements(&requirements)
        .expect("set requirements again");
    edit.set_requirements(&[]).expect("empty slice clears");
    let saved = edit.save_incremental().expect("save incremental");
    assert!(
        open(&saved)
            .requirements()
            .expect("requirements")
            .is_empty()
    );

    let mut edit = MutableDocument::new(open(&base));
    edit.clear_requirements().expect("clear absent");
    assert!(edit.changes().is_empty());
}

#[test]
fn requirement_authoring_refuses_invalid_values_atomically() {
    let base = base_with_measure_page();
    let good = DocumentRequirement {
        requirement_type: Some("Requirement".to_owned()),
        subtype: "PDFA".to_owned(),
        version: Some("1".to_owned()),
        info: Some("Archive".to_owned()),
    };
    let mut edit = MutableDocument::new(open(&base));

    let too_many = vec![good.clone(); 4097];
    assert!(matches!(
        edit.set_requirements(&too_many),
        Err(Error::TooMany { limit: 4096, .. })
    ));

    let empty_subtype = DocumentRequirement {
        subtype: String::new(),
        ..good.clone()
    };
    assert!(matches!(
        edit.set_requirements(&[empty_subtype]),
        Err(Error::Malformed { .. })
    ));

    let long_subtype = DocumentRequirement {
        subtype: "S".repeat(4097),
        ..good.clone()
    };
    assert!(matches!(
        edit.set_requirements(&[long_subtype]),
        Err(Error::TooMany { limit: 4096, .. })
    ));

    let empty_type = DocumentRequirement {
        requirement_type: Some(String::new()),
        ..good.clone()
    };
    assert!(matches!(
        edit.set_requirements(&[empty_type]),
        Err(Error::Malformed { .. })
    ));

    let long_version = DocumentRequirement {
        version: Some("V".repeat(4097)),
        ..good.clone()
    };
    assert!(matches!(
        edit.set_requirements(&[long_version]),
        Err(Error::TooMany { limit: 4096, .. })
    ));

    let long_info = DocumentRequirement {
        info: Some("I".repeat(4097)),
        ..good
    };
    assert!(matches!(
        edit.set_requirements(&[long_info]),
        Err(Error::TooMany { limit: 4096, .. })
    ));

    assert!(edit.changes().is_empty(), "a refused write changes nothing");
}
