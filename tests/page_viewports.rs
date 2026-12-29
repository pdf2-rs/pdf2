//! Page `/VP` viewport read and authoring (§12.9.1, Table 265).

use pdf2::{
    CoordinateSystem, Dictionary, Document, DocumentBuilder, Geospatial, Measurement,
    MutableDocument, Object, Rect, Viewport,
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

fn page_with_vp(page_extra: &str) -> Vec<u8> {
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Rotate 90 \
             /CustomKey (keep) {page_extra} >>"
        ),
    ])
}

fn viewport_pdf(viewport: &str) -> Vec<u8> {
    page_with_vp(&format!("/VP [{viewport}]"))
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

fn rectilinear_measurement() -> Measurement {
    Measurement {
        subtype: "RL".into(),
        scale_ratio: Some("1:50".into()),
    }
}

fn rectilinear_viewport() -> Viewport {
    Viewport {
        bbox: Rect::new(10.0, 20.0, 110.0, 220.0),
        name: Some("plot".into()),
        measure: Some(rectilinear_measurement()),
        geospatial: None,
        pt_data: None,
    }
}

fn geospatial_viewport() -> Viewport {
    Viewport {
        bbox: Rect::new(0.0, 0.0, 100.0, 100.0),
        name: None,
        measure: None,
        geospatial: Some(full_geospatial()),
        pt_data: None,
    }
}

fn opaque_pt_data() -> Dictionary {
    let mut dict = Dictionary::new();
    dict.insert("Type", Object::name("PtData"));
    dict.insert("Custom", Object::Integer(42));
    dict
}

#[test]
fn page_viewports_read_rectilinear_geospatial_and_opaque_pt_data() {
    let doc = open(&viewport_pdf(
        "<< /Type /Viewport /BBox [110 220 10 20] /Name (plot) \
         /Measure << /Type /Measure /Subtype /RL /R (1:50) >> \
         /PtData << /Type /PtData /Custom 42 >> >> \
         << /Type /Viewport /BBox [0 0 100 100] \
         /Measure << /Type /Measure /Subtype /GEO \
         /GCS << /Type /GEOGCS /EPSG 4326 /WKT (GEOGCS[\"WGS 84\"]) >> \
         /DCS << /Type /PROJCS /EPSG 3857 /WKT (PROJCS[\"Web Mercator\"]) >> \
         /PDU [/M /SQM /DEG] /Bounds [0 0 1 0 1 1 0 1] \
         /GPTS [51.5 -0.12 48.85 2.35] /LPTS [0 0 1 1] \
         /PCSM [1 0 0 0 1 0 0 0 1 0 0 0] >> >>",
    ));
    let viewports = doc.page_viewports(0).expect("reads viewports");
    assert_eq!(viewports.len(), 2);
    assert_eq!(
        viewports[0].bbox,
        Rect {
            x0: 10.0,
            y0: 20.0,
            x1: 110.0,
            y1: 220.0,
        }
    );
    assert_eq!(viewports[0].name.as_deref(), Some("plot"));
    assert_eq!(viewports[0].measure, Some(rectilinear_measurement()));
    assert_eq!(viewports[0].geospatial, None);
    assert_eq!(
        viewports[0]
            .pt_data
            .as_ref()
            .and_then(|dict| dict.get(b"Custom")),
        Some(&Object::Integer(42))
    );
    assert_eq!(viewports[0].pt_data, Some(opaque_pt_data()));
    assert_eq!(viewports[1].bbox, Rect::new(0.0, 0.0, 100.0, 100.0));
    assert_eq!(viewports[1].name, None);
    assert_eq!(viewports[1].measure, None);
    assert_eq!(viewports[1].geospatial, Some(full_geospatial()));
    assert_eq!(viewports[1].pt_data, None);
    assert!(doc.page_viewports(1).is_err());
    assert!(
        open(&page_with_vp(""))
            .page_viewports(0)
            .expect("absent")
            .is_empty()
    );
    assert!(
        open(&page_with_vp("/VP null"))
            .page_viewports(0)
            .expect("null")
            .is_empty()
    );
}

#[test]
fn page_viewports_refuse_malformed_entries() {
    let cases = [
        ("non-array /VP", page_with_vp("/VP << /Type /Viewport >>")),
        ("non-dictionary viewport", viewport_pdf("42")),
        ("missing /Type", viewport_pdf("<< /BBox [0 0 10 10] >>")),
        (
            "wrong /Type",
            viewport_pdf("<< /Type /Other /BBox [0 0 10 10] >>"),
        ),
        ("missing /BBox", viewport_pdf("<< /Type /Viewport >>")),
        (
            "short /BBox",
            viewport_pdf("<< /Type /Viewport /BBox [0 0 10] >>"),
        ),
        (
            "non-numeric /BBox",
            viewport_pdf("<< /Type /Viewport /BBox [0 0 10 (x)] >>"),
        ),
        (
            "non-finite /BBox",
            viewport_pdf(&format!(
                "<< /Type /Viewport /BBox [0 0 10 {}.0] >>",
                "9".repeat(400)
            )),
        ),
        (
            "non-string /Name",
            viewport_pdf("<< /Type /Viewport /BBox [0 0 10 10] /Name 4 >>"),
        ),
        (
            "non-dictionary /Measure",
            viewport_pdf("<< /Type /Viewport /BBox [0 0 10 10] /Measure 4 >>"),
        ),
        (
            "malformed /GEO measure",
            viewport_pdf(
                "<< /Type /Viewport /BBox [0 0 10 10] \
                 /Measure << /Type /Measure /Subtype /GEO /GPTS [1 2] >> >>",
            ),
        ),
        (
            "non-dictionary /PtData",
            viewport_pdf("<< /Type /Viewport /BBox [0 0 10 10] /PtData 4 >>"),
        ),
    ];
    for (name, bytes) in cases {
        let doc = open(&bytes);
        assert!(doc.page_viewports(0).is_err(), "{name} should be refused");
    }
    let too_many = page_with_vp(&format!(
        "/VP [{}]",
        std::iter::repeat_n("<< /Type /Viewport /BBox [0 0 10 10] >>", 4097)
            .collect::<Vec<_>>()
            .join(" ")
    ));
    assert!(
        open(&too_many).page_viewports(0).is_err(),
        "more than 4096 /VP entries should be refused"
    );
}

#[test]
fn viewport_authoring_round_trips_preserves_pt_data_and_unrelated_keys() {
    let base = page_with_vp("");
    let rect = Viewport {
        pt_data: Some(opaque_pt_data()),
        ..rectilinear_viewport()
    };
    let geo = geospatial_viewport();
    let mut edit = MutableDocument::new(open(&base));
    edit.set_page_viewports(0, &[rect.clone(), geo.clone()])
        .expect("sets viewports");
    let saved = edit.save_incremental().expect("saves");
    assert!(saved.starts_with(&base));
    let reopened = open(&saved);
    assert_eq!(
        reopened.page_viewports(0).expect("reads"),
        vec![rect.clone(), geo.clone()]
    );
    assert_eq!(reopened.page(0).expect("page").rotate, 90);
    let page_object = reopened
        .get_object(reopened.page(0).expect("page").id.expect("page id"))
        .expect("page object");
    let page_dict = page_object.as_dict().expect("page dictionary");
    assert!(page_dict.contains_key(b"CustomKey"));
    let vp = match page_dict.get(b"VP") {
        Some(Object::Array(items)) => items,
        other => panic!("expected /VP array, got {other:?}"),
    };
    let first = vp[0].as_dict().expect("first viewport");
    assert_eq!(first.get(b"Type"), Some(&Object::name("Viewport")));
    assert_eq!(
        first
            .get(b"Name")
            .and_then(Object::as_string)
            .map(pdf2::PdfString::text_value),
        Some("plot".into())
    );
    assert_eq!(
        first.get(b"PtData").and_then(Object::as_dict),
        Some(&opaque_pt_data())
    );

    let mut edit = MutableDocument::new(open(&saved));
    edit.set_page_viewports(0, std::slice::from_ref(&geo))
        .expect("updates");
    let updated = open(&edit.save_incremental().expect("saves"));
    assert_eq!(updated.page_viewports(0).expect("reads"), vec![geo]);
    assert_eq!(updated.page(0).expect("page").rotate, 90);

    let mut edit = MutableDocument::new(updated);
    edit.clear_page_viewports(0).expect("clears");
    let cleared = open(&edit.save_incremental().expect("saves"));
    assert!(cleared.page_viewports(0).expect("reads").is_empty());
    let page_object = cleared
        .get_object(cleared.page(0).expect("page").id.expect("page id"))
        .expect("page object");
    assert!(
        !page_object
            .as_dict()
            .expect("page dictionary")
            .contains_key(b"VP")
    );
    assert_eq!(cleared.page(0).expect("page").rotate, 90);

    let mut edit = MutableDocument::new(cleared);
    edit.clear_page_viewports(0)
        .expect("clearing absent /VP is a no-op");
    assert!(edit.changes().is_empty());
    edit.set_page_viewports(0, &[]).expect("empty slice clears");
    assert!(edit.changes().is_empty());
}

#[test]
fn viewport_authoring_refuses_invalid_values_atomically() {
    let base = page_with_vp("");
    let long_name = "x".repeat(4097);
    let both = Viewport {
        geospatial: Some(full_geospatial()),
        ..rectilinear_viewport()
    };
    let geo_subtype = Viewport {
        measure: Some(Measurement {
            subtype: "GEO".into(),
            scale_ratio: None,
        }),
        ..rectilinear_viewport()
    };
    let bad_pcsm = Viewport {
        geospatial: Some(Geospatial {
            pcsm: Some(vec![1.0; 11]),
            ..full_geospatial()
        }),
        ..geospatial_viewport()
    };
    let cases: Vec<(&str, usize, Vec<Viewport>)> = vec![
        (
            "non-finite bbox",
            0,
            vec![Viewport {
                bbox: Rect::new(f64::NAN, 0.0, 10.0, 10.0),
                ..rectilinear_viewport()
            }],
        ),
        (
            "infinite bbox",
            0,
            vec![Viewport {
                bbox: Rect::new(0.0, 0.0, f64::INFINITY, 10.0),
                ..rectilinear_viewport()
            }],
        ),
        ("both measures", 0, vec![both]),
        ("GEO subtype in measure", 0, vec![geo_subtype]),
        (
            "over-long name",
            0,
            vec![Viewport {
                name: Some(long_name.clone()),
                ..rectilinear_viewport()
            }],
        ),
        (
            "empty measure subtype",
            0,
            vec![Viewport {
                measure: Some(Measurement {
                    subtype: String::new(),
                    scale_ratio: None,
                }),
                ..rectilinear_viewport()
            }],
        ),
        ("bad geospatial pcsm", 0, vec![bad_pcsm]),
        ("out-of-range page", 1, vec![rectilinear_viewport()]),
        (
            "second viewport invalid",
            0,
            vec![
                rectilinear_viewport(),
                Viewport {
                    bbox: Rect::new(0.0, 0.0, 10.0, 10.0),
                    geospatial: Some(full_geospatial()),
                    measure: Some(rectilinear_measurement()),
                    ..rectilinear_viewport()
                },
            ],
        ),
    ];
    for (name, page, viewports) in cases {
        let mut edit = MutableDocument::new(open(&base));
        assert!(
            edit.set_page_viewports(page, &viewports).is_err(),
            "{name} should be refused"
        );
        assert!(
            edit.changes().is_empty(),
            "{name} must not leave a partial edit"
        );
    }
    let mut edit = MutableDocument::new(open(&base));
    assert!(
        edit.clear_page_viewports(1).is_err(),
        "out-of-range clear should be refused"
    );
    assert!(edit.changes().is_empty());
}

#[test]
fn builder_round_trips_viewports_and_refuses_atomically() {
    let rect = rectilinear_viewport();
    let geo = geospatial_viewport();
    let mut builder = DocumentBuilder::new();
    builder.add_page(Rect::new(0.0, 0.0, 300.0, 300.0), "");
    builder
        .set_page_viewports(0, &[rect.clone(), geo.clone()])
        .expect("sets viewports");
    let doc = open(&builder.save().expect("saves"));
    assert_eq!(doc.page_viewports(0).expect("reads"), vec![rect, geo]);

    let before = builder.save().expect("saves before refusals");
    let invalid = [
        Viewport {
            bbox: Rect::new(f64::NAN, 0.0, 10.0, 10.0),
            ..rectilinear_viewport()
        },
        Viewport {
            measure: Some(rectilinear_measurement()),
            geospatial: Some(full_geospatial()),
            ..rectilinear_viewport()
        },
        Viewport {
            geospatial: Some(Geospatial {
                pcsm: Some(vec![1.0; 11]),
                ..full_geospatial()
            }),
            ..geospatial_viewport()
        },
    ];
    for viewport in invalid {
        assert!(builder.set_page_viewports(0, &[viewport]).is_err());
    }
    assert!(
        builder
            .set_page_viewports(1, &[rectilinear_viewport()])
            .is_err(),
        "out-of-range page should be refused"
    );
    assert!(
        builder.save().expect("saves after refusals") == before,
        "refusals must leave the builder unchanged"
    );
    assert!(builder.clear_page_viewports(0).is_ok());
    let cleared = open(&builder.save().expect("saves"));
    assert!(cleared.page_viewports(0).expect("reads").is_empty());
    assert!(
        builder
            .set_page_viewports(1, &[rectilinear_viewport()])
            .is_err()
    );
    assert!(builder.clear_page_viewports(1).is_err());
}

fn shared_pdf(viewport: &str, count: usize, shared: &str) -> Vec<u8> {
    let refs = std::iter::repeat_n(viewport, count)
        .collect::<Vec<_>>()
        .join(" ");
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /VP [{refs}] >>"),
        shared.to_owned(),
    ])
}

#[test]
fn page_viewports_cap_aggregate_entries_across_shared_objects() {
    let pt_dict = format!(
        "<< {} >>",
        (0..4096)
            .map(|index| format!("/K{index} {index}"))
            .collect::<Vec<_>>()
            .join(" ")
    );
    let pt_vp = "<< /Type /Viewport /BBox [0 0 10 10] /PtData 4 0 R >>";
    assert!(matches!(
        open(&shared_pdf(pt_vp, 4096, &pt_dict)).page_viewports(0),
        Err(pdf2::Error::TooMany { limit: 65_536, .. })
    ));
    let fits = open(&shared_pdf(pt_vp, 16, &pt_dict))
        .page_viewports(0)
        .expect("16 viewports of 4096 entries fit");
    assert_eq!(fits.len(), 16);
    assert!(fits.iter().all(|viewport| {
        viewport
            .pt_data
            .as_ref()
            .is_some_and(|dict| dict.len() == 4096)
    }));
    let numbers = std::iter::repeat_n("0", 4096).collect::<Vec<_>>().join(" ");
    let geo_vp = "<< /Type /Viewport /BBox [0 0 10 10] /Measure 4 0 R >>";
    let geo_dict = format!(
        "<< /Type /Measure /Subtype /GEO /GCS << /Type /GEOGCS /EPSG 4326 >> /GPTS [{numbers}] >>"
    );
    assert!(matches!(
        open(&shared_pdf(geo_vp, 4096, &geo_dict)).page_viewports(0),
        Err(pdf2::Error::TooMany { limit: 65_536, .. })
    ));
}
