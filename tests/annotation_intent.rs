//! Annotation `/IT` intents read and authored (§12.5.6.7 Table 178,
//! §12.5.6.9 Table 181, §12.5.6.6 Table 174).

use pdf2::{Document, Error, MutableDocument};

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

fn page(annotations: &str) -> Vec<u8> {
    build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Annots [{annotations}] >>"
        ),
        "<< /Type /Annot /Subtype /Line /Rect [10 10 100 100] /L [10 10 100 100] \
         /Contents (keep-line) /IT /LineArrow >>"
            .into(),
        "<< /Type /Annot /Subtype /Polygon /Rect [10 10 100 100] /Vertices [10 10 100 10 100 100] >>"
            .into(),
        "<< /Type /Annot /Subtype /PolyLine /Rect [10 10 100 100] \
         /Vertices [10 10 100 10 100 100] /IT /PolyLineDimension >>"
            .into(),
        "<< /Type /Annot /Subtype /FreeText /Rect [10 10 120 50] /Contents (Note) \
         /C [1 0 0] /DA (/Helv 12 Tf 0 g) /IT /FreeTextCallout >>"
            .into(),
        "<< /Type /Annot /Subtype /Square /Rect [150 10 220 80] /IT /Whatever >>".into(),
    ])
}

fn single(annotation: &str) -> Vec<u8> {
    build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Annots [4 0 R] >>".into(),
        annotation.to_owned(),
    ])
}

#[test]
fn reads_present_absent_and_unknown_subtype_intents() {
    let doc = Document::open(page("4 0 R 5 0 R 6 0 R 7 0 R 8 0 R")).expect("opens");
    assert_eq!(
        doc.page_annotation_intents(0).expect("intents"),
        vec![
            Some("LineArrow".into()),
            None,
            Some("PolyLineDimension".into()),
            Some("FreeTextCallout".into()),
            Some("Whatever".into()),
        ]
    );
}

#[test]
fn refuses_non_name_and_invalid_subtype_intents() {
    for (subtype, intent) in [
        ("Line", "/PolygonCloud"),
        ("Line", "/FreeTextCallout"),
        ("Polygon", "/LineArrow"),
        ("PolyLine", "/LineArrow"),
        ("FreeText", "/LineArrow"),
    ] {
        let pdf = single(&format!(
            "<< /Type /Annot /Subtype /{subtype} /Rect [10 10 100 100] /IT /{intent} >>"
        ));
        let doc = Document::open(pdf).expect("opens");
        assert!(
            doc.page_annotation_intents(0).is_err(),
            "/{subtype} must refuse {intent}"
        );
    }
    for value in ["5", "(Arrow)", "[1 2]"] {
        let pdf = single(&format!(
            "<< /Type /Annot /Subtype /Line /Rect [10 10 100 100] /IT {value} >>"
        ));
        let doc = Document::open(pdf).expect("opens");
        let error = doc
            .page_annotation_intents(0)
            .expect_err("non-name /IT is refused");
        assert!(matches!(error, Error::Malformed { .. }));
    }
}

#[test]
fn sets_and_clears_intents_round_trip_preserving_other_keys() {
    let base = page("4 0 R 5 0 R 6 0 R 7 0 R 8 0 R");
    let mut edit = MutableDocument::new(Document::open(base).expect("opens"));
    edit.set_page_annotation_intent(0, 0, Some("LineDimension"))
        .expect("set line");
    edit.set_page_annotation_intent(0, 1, Some("PolygonCloud"))
        .expect("set polygon");
    edit.set_page_annotation_intent(0, 2, Some("PolygonDimension"))
        .expect("set polyline");
    edit.set_page_annotation_intent(0, 2, None)
        .expect("clear polyline");
    edit.set_page_annotation_intent(0, 3, Some("FreeTextTypeWriter"))
        .expect("set freetext");
    edit.set_page_annotation_intent(0, 4, Some("CustomNote"))
        .expect("unknown subtype accepts bounded name");

    let saved = edit.save_incremental().expect("save");
    let reopened = Document::open(&saved[..]).expect("reopen");
    assert_eq!(
        reopened.page_annotation_intents(0).expect("intents"),
        vec![
            Some("LineDimension".into()),
            Some("PolygonCloud".into()),
            None,
            Some("FreeTextTypeWriter".into()),
            Some("CustomNote".into()),
        ]
    );
    let free = reopened.free_text_annotations(0).expect("free text");
    assert_eq!(free.len(), 1);
    assert_eq!(free[0].contents.as_deref(), Some("Note"));
    assert_eq!(
        free[0].default_appearance.as_deref(),
        Some("/Helv 12 Tf 0 g")
    );
    assert_eq!(free[0].intent.as_deref(), Some("FreeTextTypeWriter"));
    let details = reopened.page_annotation_details(0).expect("details");
    assert_eq!(details[0].contents.as_deref(), Some("keep-line"));
    assert_eq!(details[3].colour, vec![1.0, 0.0, 0.0]);
    let lines = reopened.page_line_annotations(0).expect("lines");
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0].start, (10.0, 10.0));
    assert_eq!(lines[0].end, (100.0, 100.0));

    let mut clear = MutableDocument::new(Document::open(&saved[..]).expect("reopen"));
    clear
        .set_page_annotation_intent(0, 3, None)
        .expect("clear freetext");
    let saved = clear.save_incremental().expect("save clear");
    let reopened = Document::open(&saved[..]).expect("reopen");
    assert_eq!(
        reopened.page_annotation_intents(0).expect("intents")[3],
        None
    );
    let free = reopened.free_text_annotations(0).expect("free text");
    assert_eq!(free[0].contents.as_deref(), Some("Note"));
}

#[test]
fn invalid_updates_are_refused_before_mutation() {
    let base = page("4 0 R 5 0 R");
    let mut edit = MutableDocument::new(Document::open(base).expect("opens"));
    for intent in ["PolygonCloud", "", "Line\nArrow"] {
        let error = edit
            .set_page_annotation_intent(0, 0, Some(intent))
            .expect_err("invalid intent is refused");
        assert!(matches!(error, Error::Malformed { .. }));
    }
    let long = "L".repeat(4097);
    let error = edit
        .set_page_annotation_intent(0, 0, Some(&long))
        .expect_err("oversized intent is refused");
    assert!(matches!(
        error,
        Error::TooMany {
            what: "a name-key string",
            limit: 4096
        }
    ));
    assert!(
        edit.set_page_annotation_intent(0, 2, Some("LineArrow"))
            .is_err()
    );
    let saved = edit.save_incremental().expect("save unchanged");
    let reopened = Document::open(&saved[..]).expect("reopen");
    assert_eq!(
        reopened.page_annotation_intents(0).expect("intents"),
        vec![Some("LineArrow".into()), None]
    );
}

#[test]
fn control_bytes_in_annotation_intent_are_refused_when_reading() {
    let bytes = single("<< /Type /Annot /Subtype /Text /Rect [0 0 10 10] /IT /Bad#01Name >>");
    let document = Document::open(&bytes[..]).expect("opens");
    let error = document
        .page_annotation_intents(0)
        .expect_err("control byte in /IT refused");
    assert!(matches!(error, Error::Malformed { .. }), "{error:?}");
}
