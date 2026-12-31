//! Page viewport `/PtData` point data read and authoring (§12.9.1, Table 272).

use pdf2::{Document, MAX_POINT_DATA_POINTS, MutableDocument, Object, PointData};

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

fn sample() -> PointData {
    PointData {
        subtype: Some("Cloud".into()),
        names: vec!["LAT".into(), "LON".into(), "ALT".into()],
        xpts: vec![[51.5, -0.12, 15.0], [48.85, 2.35, 35.0]],
    }
}

fn reordered() -> PointData {
    PointData {
        subtype: None,
        names: vec!["ALT".into(), "LON".into(), "LAT".into()],
        xpts: vec![[15.0, -0.12, 51.5]],
    }
}

#[test]
fn point_data_reads_valid_viewport_and_absent_entry() {
    let doc = open(&viewport_pdf(
        "<< /Type /Viewport /BBox [0 0 10 10] /Name (plot) \
         /PtData << /Type /PtData /Subtype /Cloud /Names [/LAT /LON /ALT] \
         /XPTS [[51.5 -0.12 15] [48.85 2.35 35]] >> >> \
         << /Type /Viewport /BBox [0 0 20 20] >>",
    ));
    assert_eq!(
        doc.page_viewport_point_data(0, 0).expect("reads"),
        Some(sample())
    );
    assert_eq!(doc.page_viewport_point_data(0, 1).expect("absent"), None);
    assert!(doc.page_viewport_point_data(0, 2).is_err());
    assert!(doc.page_viewport_point_data(1, 0).is_err());
    let viewports = doc.page_viewports(0).expect("reads viewports");
    assert!(viewports[0].pt_data.is_some());
    assert_eq!(viewports[0].name.as_deref(), Some("plot"));
}

#[test]
fn point_data_reads_reordered_names_and_indirect_entries() {
    let doc = open(&pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /VP 4 0 R >>".into(),
        "[5 0 R]".into(),
        "<< /Type /Viewport /BBox [0 0 10 10] /PtData 6 0 R >>".into(),
        "<< /Type /PtData /Names 7 0 R /XPTS 8 0 R >>".into(),
        "[/ALT /LON /LAT]".into(),
        "[[15 -0.12 51.5]]".into(),
    ]));
    assert_eq!(
        doc.page_viewport_point_data(0, 0).expect("reads"),
        Some(reordered())
    );
}

#[test]
fn point_data_read_refuses_malformed_dictionaries() {
    let cases = [
        (
            "opaque without type",
            "<< /Type /Viewport /BBox [0 0 10 10] /PtData << /Custom 42 >> >>",
        ),
        (
            "wrong type",
            "<< /Type /Viewport /BBox [0 0 10 10] \
             /PtData << /Type /Other /Names [/LAT /LON /ALT] /XPTS [] >> >>",
        ),
        (
            "wrong subtype",
            "<< /Type /Viewport /BBox [0 0 10 10] \
             /PtData << /Type /PtData /Subtype /Grid /Names [/LAT /LON /ALT] /XPTS [] >> >>",
        ),
        (
            "missing names",
            "<< /Type /Viewport /BBox [0 0 10 10] \
             /PtData << /Type /PtData /XPTS [] >> >>",
        ),
        (
            "non-array names",
            "<< /Type /Viewport /BBox [0 0 10 10] \
             /PtData << /Type /PtData /Names /LAT /XPTS [] >> >>",
        ),
        (
            "short names",
            "<< /Type /Viewport /BBox [0 0 10 10] \
             /PtData << /Type /PtData /Names [/LAT /LON] /XPTS [] >> >>",
        ),
        (
            "unknown name",
            "<< /Type /Viewport /BBox [0 0 10 10] \
             /PtData << /Type /PtData /Names [/LAT /LON /DEPTH] /XPTS [] >> >>",
        ),
        (
            "repeated name",
            "<< /Type /Viewport /BBox [0 0 10 10] \
             /PtData << /Type /PtData /Names [/LAT /LAT /ALT] /XPTS [] >> >>",
        ),
        (
            "non-name entry",
            "<< /Type /Viewport /BBox [0 0 10 10] \
             /PtData << /Type /PtData /Names [/LAT 1 /ALT] /XPTS [] >> >>",
        ),
        (
            "missing xpts",
            "<< /Type /Viewport /BBox [0 0 10 10] \
             /PtData << /Type /PtData /Names [/LAT /LON /ALT] >> >>",
        ),
        (
            "non-array xpts",
            "<< /Type /Viewport /BBox [0 0 10 10] \
             /PtData << /Type /PtData /Names [/LAT /LON /ALT] /XPTS 4 >> >>",
        ),
        (
            "short point",
            "<< /Type /Viewport /BBox [0 0 10 10] \
             /PtData << /Type /PtData /Names [/LAT /LON /ALT] /XPTS [[1 2]] >> >>",
        ),
        (
            "non-numeric coordinate",
            "<< /Type /Viewport /BBox [0 0 10 10] \
             /PtData << /Type /PtData /Names [/LAT /LON /ALT] /XPTS [[1 2 (x)]] >> >>",
        ),
        (
            "non-finite coordinate",
            "<< /Type /Viewport /BBox [0 0 10 10] /PtData << /Type /PtData \
             /Names [/LAT /LON /ALT] /XPTS [[1 2 999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999]] >> >>",
        ),
        (
            "non-dictionary pt data",
            "<< /Type /Viewport /BBox [0 0 10 10] /PtData 4 >>",
        ),
    ];
    for (name, viewport) in cases {
        let doc = open(&viewport_pdf(viewport));
        assert!(
            doc.page_viewport_point_data(0, 0).is_err(),
            "{name} should be refused"
        );
    }
}

#[test]
fn point_data_read_caps_xpts_entries() {
    let points = std::iter::repeat_n("[1 2 3]", MAX_POINT_DATA_POINTS + 1)
        .collect::<Vec<_>>()
        .join(" ");
    let doc = open(&viewport_pdf(&format!(
        "<< /Type /Viewport /BBox [0 0 10 10] \
         /PtData << /Type /PtData /Names [/LAT /LON /ALT] /XPTS [{points}] >> >>"
    )));
    assert!(matches!(
        doc.page_viewport_point_data(0, 0),
        Err(pdf2::Error::TooMany { limit: 4096, .. })
    ));
}

#[test]
fn point_data_authoring_round_trips_and_preserves_viewport_keys() {
    let base = page_with_vp(
        "/VP [<< /Type /Viewport /BBox [0 0 10 10] /Name (plot) /Custom 7 >> \
         << /Type /Viewport /BBox [0 0 20 20] /Name (other) >>]",
    );
    let mut edit = MutableDocument::new(open(&base));
    edit.set_page_viewport_point_data(0, 0, &sample())
        .expect("sets point data");
    let saved = edit.save_incremental().expect("saves");
    let reopened = open(&saved);
    assert_eq!(
        reopened.page_viewport_point_data(0, 0).expect("reads"),
        Some(sample())
    );
    assert_eq!(
        reopened.page_viewport_point_data(0, 1).expect("absent"),
        None
    );
    let viewports = reopened.page_viewports(0).expect("reads viewports");
    assert_eq!(viewports[0].name.as_deref(), Some("plot"));
    assert_eq!(viewports[1].name.as_deref(), Some("other"));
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
    assert_eq!(
        first
            .get(b"Name")
            .and_then(Object::as_string)
            .map(pdf2::PdfString::text_value),
        Some("plot".into())
    );
    assert_eq!(first.get(b"Custom"), Some(&Object::Integer(7)));
    let pt = first
        .get(b"PtData")
        .and_then(Object::as_dict)
        .expect("pt data");
    assert_eq!(pt.get(b"Type"), Some(&Object::name("PtData")));
    assert_eq!(pt.get(b"Subtype"), Some(&Object::name("Cloud")));
    assert!(pt.contains_key(b"Names"));
    assert!(pt.contains_key(b"XPTS"));
    assert_eq!(reopened.page(0).expect("page").rotate, 90);

    let mut edit = MutableDocument::new(open(&saved));
    edit.set_page_viewport_point_data(0, 1, &reordered())
        .expect("sets reordered point data");
    let updated = open(&edit.save_incremental().expect("saves"));
    assert_eq!(
        updated.page_viewport_point_data(0, 1).expect("reads"),
        Some(reordered())
    );
    assert_eq!(
        updated.page_viewport_point_data(0, 0).expect("reads"),
        Some(sample())
    );

    let mut edit = MutableDocument::new(updated);
    edit.clear_page_viewport_point_data(0, 0)
        .expect("clears point data");
    let cleared = open(&edit.save_incremental().expect("saves"));
    assert_eq!(
        cleared.page_viewport_point_data(0, 0).expect("cleared"),
        None
    );
    assert_eq!(
        cleared.page_viewport_point_data(0, 1).expect("reads"),
        Some(reordered())
    );
    let viewports = cleared.page_viewports(0).expect("reads viewports");
    assert_eq!(viewports[0].name.as_deref(), Some("plot"));
    assert_eq!(viewports[1].name.as_deref(), Some("other"));

    let mut edit = MutableDocument::new(cleared);
    edit.clear_page_viewport_point_data(0, 0)
        .expect("clearing absent point data is a no-op");
    assert!(edit.changes().is_empty());
}

#[test]
fn point_data_authoring_handles_indirect_array_and_viewport() {
    let base = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /VP 4 0 R >>".into(),
        "[5 0 R]".into(),
        "<< /Type /Viewport /BBox [0 0 10 10] /Name (indirect) >>".into(),
    ]);
    let mut edit = MutableDocument::new(open(&base));
    edit.set_page_viewport_point_data(0, 0, &sample())
        .expect("sets into indirect viewport");
    let saved = open(&edit.save_incremental().expect("saves"));
    assert_eq!(
        saved.page_viewport_point_data(0, 0).expect("reads"),
        Some(sample())
    );
    assert_eq!(
        saved.page_viewports(0).expect("reads")[0].name.as_deref(),
        Some("indirect")
    );

    // A direct viewport inside an indirect `/VP` array preserves the array.
    let base = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /VP 4 0 R >>".into(),
        "[<< /Type /Viewport /BBox [0 0 10 10] /Name (direct) >>]".into(),
    ]);
    let mut edit = MutableDocument::new(open(&base));
    edit.set_page_viewport_point_data(0, 0, &reordered())
        .expect("sets into direct viewport in indirect array");
    let saved = open(&edit.save_incremental().expect("saves"));
    assert_eq!(
        saved.page_viewport_point_data(0, 0).expect("reads"),
        Some(reordered())
    );
    assert_eq!(
        saved.page_viewports(0).expect("reads")[0].name.as_deref(),
        Some("direct")
    );
}

#[test]
fn point_data_authoring_refuses_invalid_values_atomically() {
    let base = page_with_vp("/VP [<< /Type /Viewport /BBox [0 0 10 10] /Name (plot) >>]");
    let too_many = PointData {
        names: vec!["LAT".into(), "LON".into(), "ALT".into()],
        xpts: vec![[0.0; 3]; MAX_POINT_DATA_POINTS + 1],
        ..sample()
    };
    let cases = vec![
        (
            "empty names",
            PointData {
                names: Vec::new(),
                xpts: Vec::new(),
                ..sample()
            },
        ),
        (
            "short names",
            PointData {
                names: vec!["LAT".into(), "LON".into()],
                xpts: Vec::new(),
                ..sample()
            },
        ),
        (
            "unknown name",
            PointData {
                names: vec!["LAT".into(), "LON".into(), "DEPTH".into()],
                xpts: Vec::new(),
                ..sample()
            },
        ),
        (
            "repeated name",
            PointData {
                names: vec!["LAT".into(), "LAT".into(), "ALT".into()],
                xpts: Vec::new(),
                ..sample()
            },
        ),
        (
            "bad subtype",
            PointData {
                subtype: Some("Grid".into()),
                ..sample()
            },
        ),
        (
            "non-finite latitude",
            PointData {
                xpts: vec![[f64::NAN, 0.0, 0.0]],
                ..sample()
            },
        ),
        (
            "infinite altitude",
            PointData {
                xpts: vec![[0.0, 0.0, f64::INFINITY]],
                ..sample()
            },
        ),
        ("too many points", too_many),
    ];
    for (name, data) in cases {
        let mut edit = MutableDocument::new(open(&base));
        assert!(
            edit.set_page_viewport_point_data(0, 0, &data).is_err(),
            "{name} should be refused"
        );
        assert!(
            edit.changes().is_empty(),
            "{name} must leave the overlay unchanged"
        );
    }
    let mut edit = MutableDocument::new(open(&base));
    assert!(
        edit.set_page_viewport_point_data(1, 0, &sample()).is_err(),
        "out-of-range page should be refused"
    );
    assert!(
        edit.set_page_viewport_point_data(0, 1, &sample()).is_err(),
        "out-of-range viewport should be refused"
    );
    assert!(
        edit.clear_page_viewport_point_data(0, 1).is_err(),
        "clearing an out-of-range viewport should be refused"
    );
    assert!(edit.changes().is_empty());
}
