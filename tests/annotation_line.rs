//! Library tests for line annotation geometry and Table 178 caption
//! properties read and authoring.

use pdf2::{Document, LineAnnotationProperties, MutableDocument, Object, ObjectId, Rect};

fn build_pdf(objects: &[&str]) -> Vec<u8> {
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

fn blank_pdf() -> Vec<u8> {
    build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] >>",
    ])
}

fn line_fixture() -> Vec<u8> {
    build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] \
         /Annots [4 0 R 5 0 R 6 0 R] >>",
        "<< /Type /Annot /Subtype /Line /Rect [10 20 90 80] /L [10 20 90 80] \
         /LL 15 /LLE 4 /LLO 2 /Cap true /CP /Top /CO [1 -2] \
         /Contents (keep) /T (title) /IT /LineArrow /Custom 7 >>",
        "<< /Type /Annot /Subtype /Square /Rect [100 100 120 120] \
         /Contents (square) >>",
        "<< /Type /Annot /Subtype /Line /Rect [130 130 180 180] \
         /L [130 130 180 180] >>",
    ])
}

fn base_properties() -> LineAnnotationProperties {
    LineAnnotationProperties {
        start: (30.0, 40.0),
        end: (200.0, 220.0),
        leader_length: None,
        leader_extension: None,
        leader_offset: None,
        caption: None,
        caption_position: None,
        caption_offset: None,
    }
}

#[test]
fn reads_line_geometry_table_178_options_and_defaults() {
    let doc = Document::open(line_fixture()).expect("opens");
    let lines = doc.page_line_annotations(0).expect("line annotations");
    assert_eq!(lines.len(), 2);
    assert_eq!(lines[0].id, Some(ObjectId::new(4, 0)));
    assert_eq!(lines[0].rect, Rect::new(10.0, 20.0, 90.0, 80.0));
    assert_eq!(lines[0].start, (10.0, 20.0));
    assert_eq!(lines[0].end, (90.0, 80.0));
    assert_eq!(lines[0].leader_length, Some(15.0));
    assert_eq!(lines[0].leader_extension, Some(4.0));
    assert_eq!(lines[0].leader_offset, Some(2.0));
    assert!(lines[0].caption);
    assert_eq!(lines[0].caption_position.as_deref(), Some("Top"));
    assert_eq!(lines[0].caption_offset, Some([1.0, -2.0]));

    assert_eq!(lines[1].id, Some(ObjectId::new(6, 0)));
    assert_eq!(lines[1].rect, Rect::new(130.0, 130.0, 180.0, 180.0));
    assert_eq!(lines[1].start, (130.0, 130.0));
    assert_eq!(lines[1].end, (180.0, 180.0));
    assert_eq!(lines[1].leader_length, None);
    assert_eq!(lines[1].leader_extension, None);
    assert_eq!(lines[1].leader_offset, None);
    assert!(!lines[1].caption);
    assert_eq!(lines[1].caption_position, None);
    assert_eq!(lines[1].caption_offset, None);
}

#[test]
fn line_properties_round_trip_clear_and_preserve_unrelated_keys() {
    let base = line_fixture();
    let mut edit = MutableDocument::new(Document::open(base.clone()).expect("opens"));
    let properties = LineAnnotationProperties {
        start: (30.0, 40.0),
        end: (200.0, 220.0),
        leader_length: Some(-12.5),
        leader_extension: Some(3.0),
        leader_offset: Some(1.5),
        caption: Some(true),
        caption_position: Some(String::from("Inline")),
        caption_offset: Some([-4.0, 5.0]),
    };
    edit.set_page_annotation_line_properties(0, 0, &properties)
        .expect("sets line properties");
    let saved = edit.save_incremental().expect("save");
    let reopened = Document::open(&saved[..]).expect("reopen");
    let lines = reopened.page_line_annotations(0).expect("line annotations");
    assert_eq!(lines.len(), 2);
    assert_eq!(lines[0].start, (30.0, 40.0));
    assert_eq!(lines[0].end, (200.0, 220.0));
    assert_eq!(lines[0].leader_length, Some(-12.5));
    assert_eq!(lines[0].leader_extension, Some(3.0));
    assert_eq!(lines[0].leader_offset, Some(1.5));
    assert!(lines[0].caption);
    assert_eq!(lines[0].caption_position.as_deref(), Some("Inline"));
    assert_eq!(lines[0].caption_offset, Some([-4.0, 5.0]));
    // The rectangle is left alone and unrelated keys survive.
    assert_eq!(lines[0].rect, Rect::new(10.0, 20.0, 90.0, 80.0));
    let details = reopened.page_annotation_details(0).expect("details");
    assert_eq!(details[0].contents.as_deref(), Some("keep"));
    assert_eq!(details[0].title.as_deref(), Some("title"));
    let dict = reopened
        .get_object(ObjectId::new(4, 0))
        .expect("line object")
        .as_dict()
        .cloned()
        .expect("line dictionary");
    assert_eq!(
        dict.get(b"IT").and_then(Object::as_name),
        Some(&b"LineArrow"[..])
    );
    assert_eq!(dict.get(b"Custom").and_then(Object::as_integer), Some(7));
    // The second line and the square are untouched.
    assert_eq!(lines[1].start, (130.0, 130.0));
    assert_eq!(
        reopened.page_annotation_details(0).expect("details")[1]
            .contents
            .as_deref(),
        Some("square")
    );

    let mut clear = MutableDocument::new(Document::open(&saved[..]).expect("reopen"));
    clear
        .set_page_annotation_line_properties(0, 0, &base_properties())
        .expect("clears options");
    let saved = clear.save_incremental().expect("save clear");
    let reopened = Document::open(&saved[..]).expect("reopen");
    let lines = reopened.page_line_annotations(0).expect("line annotations");
    assert_eq!(lines[0].start, (30.0, 40.0));
    assert_eq!(lines[0].end, (200.0, 220.0));
    assert_eq!(lines[0].leader_length, None);
    assert_eq!(lines[0].leader_extension, None);
    assert_eq!(lines[0].leader_offset, None);
    assert!(!lines[0].caption);
    assert_eq!(lines[0].caption_position, None);
    assert_eq!(lines[0].caption_offset, None);
    let dict = reopened
        .get_object(ObjectId::new(4, 0))
        .expect("line object")
        .as_dict()
        .cloned()
        .expect("line dictionary");
    assert_eq!(
        dict.get(b"IT").and_then(Object::as_name),
        Some(&b"LineArrow"[..])
    );
    assert_eq!(dict.get(b"Custom").and_then(Object::as_integer), Some(7));
}

#[test]
fn authored_line_annotation_properties_round_trip() {
    let mut edit = MutableDocument::new(Document::open(blank_pdf()).expect("blank"));
    let id = edit
        .add_line_annotation(0, (10.0, 10.0), (100.0, 100.0), [0.0, 0.0, 0.0], 2.0)
        .expect("add line");
    let properties = LineAnnotationProperties {
        start: (15.0, 25.0),
        end: (180.0, 170.0),
        leader_length: Some(8.0),
        leader_extension: Some(2.0),
        leader_offset: Some(1.0),
        caption: Some(true),
        caption_position: Some(String::from("Top")),
        caption_offset: Some([3.0, -1.0]),
    };
    edit.set_page_annotation_line_properties(0, 0, &properties)
        .expect("sets properties");
    let saved = edit.save_incremental().expect("save");
    let reopened = Document::open(&saved[..]).expect("reopen");
    let lines = reopened.page_line_annotations(0).expect("line annotations");
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0].id, Some(id));
    assert_eq!(lines[0].start, (15.0, 25.0));
    assert_eq!(lines[0].end, (180.0, 170.0));
    assert_eq!(lines[0].leader_length, Some(8.0));
    assert_eq!(lines[0].leader_extension, Some(2.0));
    assert_eq!(lines[0].leader_offset, Some(1.0));
    assert!(lines[0].caption);
    assert_eq!(lines[0].caption_position.as_deref(), Some("Top"));
    assert_eq!(lines[0].caption_offset, Some([3.0, -1.0]));
}

#[test]
fn line_properties_refuse_bad_values_and_non_line_targets_atomically() {
    let base = line_fixture();
    let mut edit = MutableDocument::new(Document::open(base.clone()).expect("opens"));
    let before = edit.save_incremental().expect("saves");

    let mut invalid = Vec::new();
    let mut properties = base_properties();
    properties.start.0 = f64::NAN;
    invalid.push(("nan start", properties));
    let mut properties = base_properties();
    properties.end.1 = f64::INFINITY;
    invalid.push(("infinite end", properties));
    let mut properties = base_properties();
    properties.end = properties.start;
    invalid.push(("equal endpoints", properties));
    let mut properties = base_properties();
    properties.leader_length = Some(f64::NAN);
    invalid.push(("nan leader length", properties));
    let mut properties = base_properties();
    properties.leader_extension = Some(1.0);
    invalid.push(("extension without length", properties));
    let mut properties = base_properties();
    properties.leader_length = Some(5.0);
    properties.leader_extension = Some(-1.0);
    invalid.push(("negative extension", properties));
    let mut properties = base_properties();
    properties.leader_offset = Some(-1.0);
    invalid.push(("negative offset", properties));
    let mut properties = base_properties();
    properties.leader_offset = Some(f64::INFINITY);
    invalid.push(("infinite offset", properties));
    let mut properties = base_properties();
    properties.caption_position = Some(String::from("Center"));
    invalid.push(("unknown caption position", properties));
    let mut properties = base_properties();
    properties.caption_offset = Some([0.0, f64::NAN]);
    invalid.push(("nan caption offset", properties));
    invalid.push((
        "caption position named empty",
        LineAnnotationProperties {
            caption_position: Some(String::new()),
            ..base_properties()
        },
    ));

    for (name, properties) in invalid {
        assert!(
            edit.set_page_annotation_line_properties(0, 0, &properties)
                .is_err(),
            "{name} must be refused"
        );
        assert_eq!(
            edit.save_incremental().expect("saves"),
            before,
            "{name} must not change the document"
        );
    }

    // The square at annotation index 1 and an out-of-range index are refused.
    assert!(
        edit.set_page_annotation_line_properties(0, 1, &base_properties())
            .is_err()
    );
    assert_eq!(edit.save_incremental().expect("saves"), before);
    assert!(
        edit.set_page_annotation_line_properties(0, 9, &base_properties())
            .is_err()
    );
    assert_eq!(edit.save_incremental().expect("saves"), before);
}

#[test]
fn malformed_line_annotations_are_refused() {
    let cases = [
        (
            "missing /L",
            "<< /Type /Annot /Subtype /Line /Rect [0 0 10 10] >>",
        ),
        (
            "short /L",
            "<< /Type /Annot /Subtype /Line /Rect [0 0 10 10] /L [1 2 3] >>",
        ),
        (
            "non-array /L",
            "<< /Type /Annot /Subtype /Line /Rect [0 0 10 10] /L (line) >>",
        ),
        (
            "non-numeric /L entry",
            "<< /Type /Annot /Subtype /Line /Rect [0 0 10 10] /L [1 2 3 /x] >>",
        ),
        (
            "non-boolean /Cap",
            "<< /Type /Annot /Subtype /Line /Rect [0 0 10 10] /L [1 2 3 4] /Cap (cap) >>",
        ),
        (
            "unknown /CP",
            "<< /Type /Annot /Subtype /Line /Rect [0 0 10 10] /L [1 2 3 4] /CP /Middle >>",
        ),
        (
            "non-name /CP",
            "<< /Type /Annot /Subtype /Line /Rect [0 0 10 10] /L [1 2 3 4] /CP 1 >>",
        ),
        (
            "short /CO",
            "<< /Type /Annot /Subtype /Line /Rect [0 0 10 10] /L [1 2 3 4] /CO [1] >>",
        ),
        (
            "non-numeric /CO entry",
            "<< /Type /Annot /Subtype /Line /Rect [0 0 10 10] /L [1 2 3 4] /CO [1 /x] >>",
        ),
        (
            "non-numeric /LL",
            "<< /Type /Annot /Subtype /Line /Rect [0 0 10 10] /L [1 2 3 4] /LL /x >>",
        ),
        (
            "negative /LLE",
            "<< /Type /Annot /Subtype /Line /Rect [0 0 10 10] /L [1 2 3 4] /LL 5 /LLE -1 >>",
        ),
        (
            "/LLE without /LL",
            "<< /Type /Annot /Subtype /Line /Rect [0 0 10 10] /L [1 2 3 4] /LLE 1 >>",
        ),
        (
            "negative /LLO",
            "<< /Type /Annot /Subtype /Line /Rect [0 0 10 10] /L [1 2 3 4] /LLO -1 >>",
        ),
    ];
    for (name, annotation) in cases {
        let pdf = build_pdf(&[
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Annots [4 0 R] >>",
            annotation,
        ]);
        let doc = Document::open(&pdf[..]).expect("opens");
        assert!(
            doc.page_line_annotations(0).is_err(),
            "{name} must be refused"
        );
    }
}
