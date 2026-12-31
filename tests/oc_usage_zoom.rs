//! Optional-content group `/Usage /Zoom` magnification ranges
//! (8.11.4.4, Table 100): reading, defaults, authoring, clearing, key
//! preservation and bounded refusals.

use pdf2::{
    Dictionary, Document, Error, MutableDocument, Object, ObjectId, OptionalContentUsageZoom,
};

fn build_pdf(objects: &[String]) -> Vec<u8> {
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

fn group_pdf(group: &str) -> Vec<u8> {
    build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /OCProperties 5 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>".into(),
        group.into(),
        "<< /OCGs [4 0 R] /D << /BaseState /ON /ON [4 0 R] >> >>".into(),
    ])
}

fn full_usage_pdf(extra: &str) -> Vec<u8> {
    group_pdf(&format!(
        "<< /Type /OCG /Name (Existing) /Intent /Design /Custom (keep me) /Usage << \
         /View << /ViewState /OFF >> /Print << /PrintState /ON >> \
         /Export << /ExportState /OFF >> \
         /CreatorInfo << /Creator (Author App) /Producer (PDF Maker) \
         /CreationDate (D:20261229120000Z) >> /Language (en-US) \
         /PageElement (Figure 1) /Custom (usage extra) {extra} >> >>"
    ))
}

fn group_dict(document: &Document, id: ObjectId) -> Dictionary {
    document
        .get_object(id)
        .expect("group object")
        .as_dict()
        .cloned()
        .expect("group dictionary")
}

fn assert_group_keys_preserved(document: &Document) {
    let dict = group_dict(document, ObjectId::new(4, 0));
    assert_eq!(
        dict.get(b"Type").and_then(Object::as_name),
        Some(&b"OCG"[..])
    );
    match dict.get(b"Name") {
        Some(Object::String(string)) => assert_eq!(string.text_value(), "Existing"),
        other => panic!("group name was not preserved: {other:?}"),
    }
    assert_eq!(
        dict.get(b"Intent").and_then(Object::as_name),
        Some(&b"Design"[..])
    );
    match dict.get(b"Custom") {
        Some(Object::String(string)) => assert_eq!(string.text_value(), "keep me"),
        other => panic!("custom key was not preserved: {other:?}"),
    }
}

fn usage_dict(document: &Document, group: ObjectId) -> Dictionary {
    group_dict(document, group)
        .get(b"Usage")
        .cloned()
        .expect("usage entry")
        .as_dict()
        .cloned()
        .expect("usage dictionary")
}

#[test]
fn zoom_reads_values_defaults_absence_and_indirect_entries() {
    let with_bounds = full_usage_pdf("/Zoom << /min 0.5 /max 4 >>");
    let document = Document::open(&with_bounds[..]).expect("opens");
    assert_eq!(
        document
            .optional_content_group_usage_zoom(ObjectId::new(4, 0))
            .expect("reads zoom"),
        Some(OptionalContentUsageZoom { min: 0.5, max: 4.0 })
    );
    let usage = document
        .optional_content_group_usage(ObjectId::new(4, 0))
        .expect("reads usage")
        .expect("usage present");
    assert_eq!(usage.language.as_deref(), Some("en-US"));
    let err = document
        .optional_content_group_usage_zoom(ObjectId::new(99, 0))
        .expect_err("undeclared group");
    assert!(matches!(err, Error::Form { .. }), "{err:?}");

    for (extra, expected) in [
        ("/Zoom << >>", OptionalContentUsageZoom::default()),
        (
            "/Zoom << /min 2 >>",
            OptionalContentUsageZoom {
                min: 2.0,
                max: f64::INFINITY,
            },
        ),
        (
            "/Zoom << /max 3 >>",
            OptionalContentUsageZoom { min: 0.0, max: 3.0 },
        ),
        (
            "/Zoom << /min null /max null >>",
            OptionalContentUsageZoom::default(),
        ),
        (
            "/Zoom << /min 1 /max 1 >>",
            OptionalContentUsageZoom { min: 1.0, max: 1.0 },
        ),
    ] {
        let pdf = full_usage_pdf(extra);
        let document = Document::open(&pdf[..]).expect("opens");
        assert_eq!(
            document
                .optional_content_group_usage_zoom(ObjectId::new(4, 0))
                .expect("reads zoom"),
            Some(expected),
            "{extra}"
        );
    }

    for group in [
        "<< /Type /OCG /Name (NoUsage) >>",
        "<< /Type /OCG /Name (NoZoom) /Usage << /View << /ViewState /ON >> >> >>",
        "<< /Type /OCG /Name (NullZoom) /Usage << /Zoom null >> >>",
        "<< /Type /OCG /Name (NullUsage) /Usage null >>",
    ] {
        let pdf = group_pdf(group);
        let document = Document::open(&pdf[..]).expect("opens");
        assert_eq!(
            document
                .optional_content_group_usage_zoom(ObjectId::new(4, 0))
                .unwrap_or_else(|error| panic!("{group}: {error:?}")),
            None,
            "{group}"
        );
    }

    let indirect = build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /OCProperties 5 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>".into(),
        "<< /Type /OCG /Name (Indirect) /Usage 6 0 R >>".into(),
        "<< /OCGs [4 0 R] /D << /BaseState /ON /ON [4 0 R] >> >>".into(),
        "<< /Zoom 7 0 R >>".into(),
        "<< /min 1.5 /max 2.5 >>".into(),
    ]);
    let document = Document::open(&indirect[..]).expect("opens");
    assert_eq!(
        document
            .optional_content_group_usage_zoom(ObjectId::new(4, 0))
            .expect("reads indirect zoom"),
        Some(OptionalContentUsageZoom { min: 1.5, max: 2.5 })
    );
}

#[test]
fn zoom_reading_refuses_malformed_entries_and_bounds() {
    let huge = format!("{}.0", "9".repeat(400));
    let cases = [
        ("usage not a dictionary", "/Usage 42".to_string()),
        ("zoom not a dictionary", "/Usage << /Zoom 5 >>".into()),
        (
            "non-number min",
            "/Usage << /Zoom << /min (low) >> >>".into(),
        ),
        (
            "non-number max",
            "/Usage << /Zoom << /max /High >> >>".into(),
        ),
        ("negative min", "/Usage << /Zoom << /min -1 >> >>".into()),
        ("negative max", "/Usage << /Zoom << /max -2 >> >>".into()),
        (
            "min exceeds max",
            "/Usage << /Zoom << /min 3 /max 2 >> >>".into(),
        ),
        (
            "infinite min literal",
            format!("/Usage << /Zoom << /min {huge} >> >>"),
        ),
        (
            "infinite max literal",
            format!("/Usage << /Zoom << /max {huge} >> >>"),
        ),
    ];
    for (label, entry) in cases {
        let pdf = group_pdf(&format!("<< /Type /OCG /Name (Bad) {entry} >>"));
        let document = Document::open(&pdf[..]).expect("opens");
        let err = document
            .optional_content_group_usage_zoom(ObjectId::new(4, 0))
            .expect_err(label);
        assert!(matches!(err, Error::Malformed { .. }), "{label}: {err:?}");
    }
}

#[test]
fn zoom_authoring_round_trips_preserves_usage_and_group_keys() {
    let source = full_usage_pdf("");
    let before = Document::open(&source[..]).expect("opens");
    let before_usage = before
        .optional_content_group_usage(ObjectId::new(4, 0))
        .expect("reads usage")
        .expect("usage present");
    let before_content = before.optional_content().expect("content");

    let mut edit = MutableDocument::new(Document::open(&source[..]).expect("opens"));
    let zoom = OptionalContentUsageZoom {
        min: 0.25,
        max: 8.0,
    };
    edit.set_optional_content_group_usage_zoom(ObjectId::new(4, 0), Some(&zoom))
        .expect("sets zoom");
    let saved = edit.save_incremental().expect("saves");
    let reopened = Document::open(&saved[..]).expect("reopens");
    assert_eq!(
        reopened
            .optional_content_group_usage_zoom(ObjectId::new(4, 0))
            .expect("reads zoom"),
        Some(zoom)
    );
    assert_eq!(
        reopened
            .optional_content_group_usage(ObjectId::new(4, 0))
            .expect("reads usage"),
        Some(before_usage.clone())
    );
    assert_group_keys_preserved(&reopened);
    let usage = usage_dict(&reopened, ObjectId::new(4, 0));
    assert!(usage.get(b"Custom").is_some(), "usage custom key preserved");
    assert!(usage.get(b"Zoom").is_some(), "/Zoom written");
    let Object::Dictionary(zoom_dict) = usage.get(b"Zoom").expect("zoom") else {
        panic!("zoom is a dictionary");
    };
    assert_eq!(zoom_dict.get(b"min"), Some(&Object::Real(0.25)));
    assert_eq!(zoom_dict.get(b"max"), Some(&Object::Real(8.0)));
    assert_eq!(
        reopened.optional_content().expect("content"),
        before_content
    );

    let mut clear = MutableDocument::new(Document::open(&saved[..]).expect("reopens"));
    clear
        .set_optional_content_group_usage_zoom(ObjectId::new(4, 0), None)
        .expect("clears zoom");
    let cleared = clear.save_incremental().expect("saves clear");
    let reopened = Document::open(&cleared[..]).expect("reopens clear");
    assert_eq!(
        reopened
            .optional_content_group_usage_zoom(ObjectId::new(4, 0))
            .expect("reads cleared"),
        None
    );
    assert_eq!(
        reopened
            .optional_content_group_usage(ObjectId::new(4, 0))
            .expect("reads usage"),
        Some(before_usage)
    );
    assert_group_keys_preserved(&reopened);
    let usage = usage_dict(&reopened, ObjectId::new(4, 0));
    assert!(usage.get(b"Zoom").is_none(), "/Zoom removed");
    assert!(usage.get(b"Custom").is_some(), "usage keys preserved");

    let mut noop = MutableDocument::new(Document::open(&cleared[..]).expect("reopens"));
    noop.set_optional_content_group_usage_zoom(ObjectId::new(4, 0), None)
        .expect("clears absent zoom");
    assert!(
        noop.changes().is_empty(),
        "clearing absent zoom changes nothing"
    );
}

#[test]
fn zoom_authoring_writes_defaults_and_preserves_indirect_usage() {
    let mut edit = MutableDocument::new(Document::open(&full_usage_pdf("")[..]).expect("opens"));
    let unbounded = OptionalContentUsageZoom::default();
    edit.set_optional_content_group_usage_zoom(ObjectId::new(4, 0), Some(&unbounded))
        .expect("sets default zoom");
    let saved = edit.save_incremental().expect("saves");
    let reopened = Document::open(&saved[..]).expect("reopens");
    assert_eq!(
        reopened
            .optional_content_group_usage_zoom(ObjectId::new(4, 0))
            .expect("reads default zoom"),
        Some(unbounded)
    );
    let usage = usage_dict(&reopened, ObjectId::new(4, 0));
    let Object::Dictionary(zoom) = usage.get(b"Zoom").expect("zoom") else {
        panic!("zoom is a dictionary");
    };
    assert_eq!(zoom.get(b"min"), Some(&Object::Real(0.0)));
    assert!(zoom.get(b"max").is_none(), "unbounded max writes no /max");

    let indirect = build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /OCProperties 5 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>".into(),
        "<< /Type /OCG /Name (Indirect) /Usage 6 0 R >>".into(),
        "<< /OCGs [4 0 R] /D << /BaseState /ON /ON [4 0 R] >> >>".into(),
        "<< /Language (fr) /Custom (keep) >>".into(),
    ]);
    let mut edit = MutableDocument::new(Document::open(&indirect[..]).expect("opens"));
    let zoom = OptionalContentUsageZoom { min: 1.0, max: 3.0 };
    edit.set_optional_content_group_usage_zoom(ObjectId::new(4, 0), Some(&zoom))
        .expect("sets indirect zoom");
    let saved = edit.save_incremental().expect("saves indirect");
    let reopened = Document::open(&saved[..]).expect("reopens indirect");
    assert_eq!(
        reopened
            .optional_content_group_usage_zoom(ObjectId::new(4, 0))
            .expect("reads indirect zoom"),
        Some(zoom)
    );
    let Object::Dictionary(usage) = reopened
        .get_object(ObjectId::new(6, 0))
        .expect("usage object")
    else {
        panic!("usage object is a dictionary");
    };
    assert!(usage.get(b"Zoom").is_some(), "indirect usage updated");
    assert!(usage.get(b"Custom").is_some(), "indirect usage keys kept");
    assert_eq!(
        group_dict(&reopened, ObjectId::new(4, 0)).get(b"Usage"),
        Some(&Object::Reference(ObjectId::new(6, 0))),
        "indirect reference preserved"
    );
}

#[test]
fn zoom_authoring_refuses_invalid_values_unknown_group_and_malformed_usage() {
    let mut edit = MutableDocument::new(Document::open(&full_usage_pdf("")[..]).expect("opens"));
    let baseline = edit.save_incremental().expect("baseline");

    let invalid = [
        OptionalContentUsageZoom {
            min: -0.1,
            max: 1.0,
        },
        OptionalContentUsageZoom {
            min: 0.0,
            max: -1.0,
        },
        OptionalContentUsageZoom {
            min: f64::NAN,
            max: 1.0,
        },
        OptionalContentUsageZoom {
            min: 0.0,
            max: f64::NAN,
        },
        OptionalContentUsageZoom {
            min: f64::INFINITY,
            max: f64::INFINITY,
        },
        OptionalContentUsageZoom {
            min: 0.0,
            max: f64::NEG_INFINITY,
        },
        OptionalContentUsageZoom { min: 3.0, max: 2.0 },
    ];
    for zoom in invalid {
        let err = edit
            .set_optional_content_group_usage_zoom(ObjectId::new(4, 0), Some(&zoom))
            .expect_err("invalid zoom refused");
        assert!(matches!(err, Error::Malformed { .. }), "{zoom:?}: {err:?}");
    }
    let err = edit
        .set_optional_content_group_usage_zoom(
            ObjectId::new(99, 0),
            Some(&OptionalContentUsageZoom::default()),
        )
        .expect_err("unknown group");
    assert!(matches!(err, Error::Form { .. }), "{err:?}");
    let after = edit.save_incremental().expect("unchanged");
    assert_eq!(baseline, after, "refusals leave the document unchanged");

    let malformed = group_pdf("<< /Type /OCG /Name (Bad) /Usage 42 >>");
    let mut edit = MutableDocument::new(Document::open(&malformed[..]).expect("opens"));
    let err = edit
        .set_optional_content_group_usage_zoom(
            ObjectId::new(4, 0),
            Some(&OptionalContentUsageZoom::default()),
        )
        .expect_err("malformed existing usage refused");
    assert!(matches!(err, Error::Malformed { .. }), "{err:?}");
    assert!(
        edit.changes().is_empty(),
        "malformed usage leaves no changes"
    );

    let no_properties = build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>".into(),
    ]);
    let mut edit = MutableDocument::new(Document::open(&no_properties[..]).expect("opens"));
    let err = edit
        .set_optional_content_group_usage_zoom(
            ObjectId::new(4, 0),
            Some(&OptionalContentUsageZoom::default()),
        )
        .expect_err("no properties");
    assert!(matches!(err, Error::Form { .. }), "{err:?}");
}
