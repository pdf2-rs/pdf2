//! Annotation `/Path` reader and authoring tests (§12.5.6.9, §12.5.6.13).

use pdf2::{
    AnnotationPathSegment, Document, Error, MAX_PATH_SEGMENTS, MutableDocument, Object, ObjectId,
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

fn page_with_annots(annotations: &[&str]) -> Vec<u8> {
    let refs = (0..annotations.len())
        .map(|index| format!("{} 0 R", index + 4))
        .collect::<Vec<_>>()
        .join(" ");
    let mut objects = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string(),
        format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [{refs}] >>"),
    ];
    objects.extend(annotations.iter().map(|annot| annot.to_string()));
    build_pdf(&objects)
}

fn round_trip_bytes(edit: &MutableDocument) -> Vec<u8> {
    edit.save_incremental().expect("incremental save")
}

#[test]
fn reads_path_segments_for_path_subtypes_in_annots_order() {
    let bytes = page_with_annots(&[
        "<< /Type /Annot /Subtype /Ink /Rect [0 0 10 10] \
         /Path [[0 1 2] [1 3 4] [2 1 2 3 4 5 6]] /InkList [[0 0 1 1]] >>",
        "<< /Type /Annot /Subtype /Link /Rect [0 0 10 10] >>",
        "<< /Type /Annot /Subtype /Polygon /Rect [0 0 10 10] \
         /Path [[0 0 0] [1 5 0] [1 5 5]] >>",
        "<< /Type /Annot /Subtype /PolyLine /Rect [0 0 10 10] /Path null >>",
        "<< /Type /Annot /Subtype /PolyLine /Rect [0 0 10 10] /Path 9 0 R >>",
        "[[0 0 0] [1 1 1]]",
    ]);
    let document = Document::open(&bytes[..]).expect("opens");
    let paths = document.page_annotation_paths(0).expect("paths");
    assert_eq!(paths.len(), 4);
    assert_eq!(paths[0].id, Some(ObjectId::new(4, 0)));
    assert_eq!(paths[0].subtype, "Ink");
    assert_eq!(
        paths[0].path,
        vec![
            AnnotationPathSegment::Move(1.0, 2.0),
            AnnotationPathSegment::Line(3.0, 4.0),
            AnnotationPathSegment::Curve(1.0, 2.0, 3.0, 4.0, 5.0, 6.0),
        ]
    );
    assert_eq!(paths[1].subtype, "Polygon");
    assert_eq!(
        paths[1].path,
        vec![
            AnnotationPathSegment::Move(0.0, 0.0),
            AnnotationPathSegment::Line(5.0, 0.0),
            AnnotationPathSegment::Line(5.0, 5.0),
        ]
    );
    assert_eq!(paths[2].subtype, "PolyLine");
    assert!(paths[2].path.is_empty());
    assert_eq!(paths[2].id, Some(ObjectId::new(7, 0)));
    assert_eq!(paths[3].subtype, "PolyLine");
    assert_eq!(
        paths[3].path,
        vec![
            AnnotationPathSegment::Move(0.0, 0.0),
            AnnotationPathSegment::Line(1.0, 1.0),
        ]
    );
}

#[test]
fn set_and_clear_path_round_trip_preserves_other_geometry() {
    let bytes = page_with_annots(&["<< /Type /Annot /Subtype /Ink /Rect [0 0 20 20] \
         /InkList [[0 0 10 10]] /C [1 0 0] >>"]);
    let mut edit = MutableDocument::new(Document::open(&bytes[..]).expect("opens"));
    let path = [
        AnnotationPathSegment::Move(1.0, 2.0),
        AnnotationPathSegment::Line(3.0, 4.0),
        AnnotationPathSegment::Curve(5.0, 6.0, 7.0, 8.0, 9.0, 10.0),
    ];
    edit.set_page_annotation_path(0, 0, Some(&path))
        .expect("sets path");

    let saved = round_trip_bytes(&edit);
    let reopened = Document::open(&saved[..]).expect("reopens");
    let paths = reopened.page_annotation_paths(0).expect("paths");
    assert_eq!(paths.len(), 1);
    assert_eq!(paths[0].path, path);

    let id = paths[0].id.expect("indirect annotation");
    let dict = reopened
        .get_object(id)
        .expect("annotation")
        .as_dict()
        .cloned()
        .expect("dictionary");
    assert!(dict.get(b"InkList").is_some(), "/InkList is preserved");
    assert!(dict.get(b"C").is_some(), "/C is preserved");
    let stored = dict.get(b"Path").and_then(Object::as_array).expect("/Path");
    assert_eq!(stored.len(), 3);
    assert_eq!(stored[0].as_array().expect("move")[0], Object::Integer(0));

    let mut clear = MutableDocument::new(reopened);
    clear.clear_page_annotation_path(0, 0).expect("clears path");
    let cleared = round_trip_bytes(&clear);
    let reopened = Document::open(&cleared[..]).expect("reopens cleared");
    assert!(
        reopened.page_annotation_paths(0).expect("paths")[0]
            .path
            .is_empty()
    );
    let dict = reopened
        .get_object(id)
        .expect("annotation")
        .as_dict()
        .cloned()
        .expect("dictionary");
    assert!(dict.get(b"Path").is_none(), "/Path is removed");
    assert!(dict.get(b"InkList").is_some(), "/InkList is preserved");
}

#[test]
fn authoring_refuses_subtype_and_path_requirements() {
    let bytes = page_with_annots(&[
        "<< /Type /Annot /Subtype /Ink /Rect [0 0 20 20] >>",
        "<< /Type /Annot /Subtype /Polygon /Rect [0 0 20 20] >>",
        "<< /Type /Annot /Subtype /PolyLine /Rect [0 0 20 20] >>",
        "<< /Type /Annot /Subtype /Square /Rect [0 0 20 20] >>",
    ]);
    let mut edit = MutableDocument::new(Document::open(&bytes[..]).expect("opens"));

    let error = edit
        .set_page_annotation_path(
            0,
            3,
            Some(&[
                AnnotationPathSegment::Move(0.0, 0.0),
                AnnotationPathSegment::Line(1.0, 1.0),
            ]),
        )
        .expect_err("square has no /Path");
    assert!(matches!(error, Error::Form { .. }), "{error:?}");

    let error = edit
        .set_page_annotation_path(0, 0, Some(&[AnnotationPathSegment::Move(0.0, 0.0)]))
        .expect_err("a lone move draws nothing");
    assert!(matches!(error, Error::Malformed { .. }), "{error:?}");

    let error = edit
        .set_page_annotation_path(0, 0, Some(&[AnnotationPathSegment::Line(0.0, 0.0)]))
        .expect_err("path must start with a move");
    assert!(matches!(error, Error::Malformed { .. }), "{error:?}");

    let error = edit
        .set_page_annotation_path(
            0,
            1,
            Some(&[
                AnnotationPathSegment::Move(0.0, 0.0),
                AnnotationPathSegment::Line(1.0, 1.0),
            ]),
        )
        .expect_err("polygon needs three points");
    assert!(matches!(error, Error::Malformed { .. }), "{error:?}");

    let error = edit
        .set_page_annotation_path(
            0,
            2,
            Some(&[
                AnnotationPathSegment::Move(f64::NAN, 0.0),
                AnnotationPathSegment::Line(1.0, 1.0),
            ]),
        )
        .expect_err("coordinates must be finite");
    assert!(matches!(error, Error::Malformed { .. }), "{error:?}");

    // Failed authoring calls leave the annotations unchanged.
    let document = edit.base();
    assert!(
        document.page_annotation_paths(0).expect("paths")[0]
            .path
            .is_empty()
    );
}

#[test]
fn authoring_caps_segments() {
    let bytes = page_with_annots(&["<< /Type /Annot /Subtype /PolyLine /Rect [0 0 20 20] >>"]);
    let mut edit = MutableDocument::new(Document::open(&bytes[..]).expect("opens"));
    let mut path = Vec::with_capacity(MAX_PATH_SEGMENTS + 1);
    path.push(AnnotationPathSegment::Move(0.0, 0.0));
    for index in 1..=MAX_PATH_SEGMENTS {
        path.push(AnnotationPathSegment::Line(index as f64, 1.0));
    }
    let error = edit
        .set_page_annotation_path(0, 0, Some(&path))
        .expect_err("4097 segments exceed the cap");
    assert_eq!(
        error,
        Error::TooMany {
            what: "annotation path segments",
            limit: MAX_PATH_SEGMENTS,
        }
    );
    path.pop();
    edit.set_page_annotation_path(0, 0, Some(&path))
        .expect("4096 segments fit");
    let saved = round_trip_bytes(&edit);
    let reopened = Document::open(&saved[..]).expect("reopens");
    assert_eq!(
        reopened.page_annotation_paths(0).expect("paths")[0]
            .path
            .len(),
        MAX_PATH_SEGMENTS
    );
}

#[test]
fn reader_rejects_malformed_paths_and_caps_segments() {
    let cases = [
        ("/Path 5", "non-array /Path"),
        ("/Path [[0 1 2] 4]", "non-array segment"),
        ("/Path [[3 1 2]]", "unsupported operator"),
        ("/Path [[0 1]]", "short move"),
        ("/Path [[1 1 2 3]]", "long line"),
        ("/Path [[2 1 2 3 4 5]]", "short curve"),
        ("/Path [[0 1 /x]]", "non-number coordinate"),
    ];
    for (path, what) in cases {
        let bytes = page_with_annots(&[&format!(
            "<< /Type /Annot /Subtype /Ink /Rect [0 0 10 10] {path} >>"
        )]);
        let document = Document::open(&bytes[..]).expect("opens");
        let error = document.page_annotation_paths(0).expect_err(what);
        assert!(
            matches!(error, Error::Malformed { .. }),
            "{what}: {error:?}"
        );
    }

    let huge = format!("{}.0", "9".repeat(400));
    let bytes = page_with_annots(&[&format!(
        "<< /Type /Annot /Subtype /Ink /Rect [0 0 10 10] /Path [[0 {huge} 0]] >>"
    )]);
    let document = Document::open(&bytes[..]).expect("opens");
    assert!(
        matches!(
            document.page_annotation_paths(0),
            Err(Error::Malformed { .. })
        ),
        "infinite literal is malformed"
    );

    let mut oversized = String::from("[");
    for index in 0..=MAX_PATH_SEGMENTS {
        if index > 0 {
            oversized.push(' ');
        }
        oversized.push_str(&format!("[0 {index} 0]"));
    }
    oversized.push(']');
    let bytes = page_with_annots(&[&format!(
        "<< /Type /Annot /Subtype /Ink /Rect [0 0 10 10] /Path {oversized} >>"
    )]);
    let document = Document::open(&bytes[..]).expect("opens");
    assert_eq!(
        document.page_annotation_paths(0),
        Err(Error::TooMany {
            what: "annotation path segments",
            limit: MAX_PATH_SEGMENTS,
        })
    );
}
