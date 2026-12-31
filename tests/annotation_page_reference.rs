//! Annotation `/P` associated page references (§12.5.2 Table 166,
//! §12.5.6.18 Table 190): reading, authoring, clearing, key preservation and
//! bounded refusals.

use pdf2::{Document, Error, MutableDocument, Object, ObjectId};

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

fn base_pdf() -> Vec<u8> {
    build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R 6 0 R] /Count 2 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Annots [4 0 R 5 0 R] >>".into(),
        "<< /Type /Annot /Subtype /Text /Rect [0 0 10 10] /P 3 0 R /Custom (keep me) >>".into(),
        "<< /Type /Annot /Subtype /Square /Rect [0 0 20 20] >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>".into(),
    ])
}

fn annotation_dict(document: &Document, id: ObjectId) -> pdf2::Dictionary {
    document
        .get_object(id)
        .expect("annotation object")
        .as_dict()
        .cloned()
        .expect("annotation is a dictionary")
}

fn assert_custom_key_preserved(document: &Document) {
    let dict = annotation_dict(document, ObjectId::new(4, 0));
    assert_eq!(
        dict.get(b"Custom")
            .and_then(|value| value.as_string())
            .map(|string| string.text_value()),
        Some("keep me".into())
    );
}

#[test]
fn reads_page_references_in_annots_order() {
    let document = Document::open(base_pdf()).expect("opens");
    let references = document
        .page_annotation_page_references(0)
        .expect("references");
    assert_eq!(references.len(), 2);
    let first = references[0].expect("first /P");
    assert_eq!(first.page, ObjectId::new(3, 0));
    assert_eq!(first.page_index, Some(0));
    assert_eq!(references[1], None);
}

#[test]
fn null_and_page_like_targets_are_handled() {
    let pdf = build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Annots [4 0 R 5 0 R] >>".into(),
        "<< /Type /Annot /Subtype /Text /Rect [0 0 10 10] /P null >>".into(),
        "<< /Type /Annot /Subtype /Text /Rect [0 0 10 10] /P 6 0 R >>".into(),
        "<< /MediaBox [0 0 10 10] >>".into(),
    ]);
    let document = Document::open(pdf).expect("opens");
    let references = document
        .page_annotation_page_references(0)
        .expect("references");
    assert_eq!(references[0], None);
    let like = references[1].expect("page-like /P");
    assert_eq!(like.page, ObjectId::new(6, 0));
    assert_eq!(like.page_index, None);
}

#[test]
fn malformed_and_non_page_targets_are_refused() {
    for value in ["3", "[3 0 R]", "/Page"] {
        let pdf = build_pdf(&[
            "<< /Type /Catalog /Pages 2 0 R >>".into(),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Annots [4 0 R] >>".into(),
            format!("<< /Type /Annot /Subtype /Text /Rect [0 0 10 10] /P {value} >>"),
        ]);
        let document = Document::open(pdf).expect("opens");
        let error = document
            .page_annotation_page_references(0)
            .expect_err("non-reference /P refused");
        assert!(matches!(error, Error::Malformed { .. }), "{error:?}");
    }
    let pdf = build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Annots [4 0 R] >>".into(),
        "<< /Type /Annot /Subtype /Text /Rect [0 0 10 10] /P 2 0 R >>".into(),
    ]);
    let document = Document::open(pdf).expect("opens");
    let error = document
        .page_annotation_page_references(0)
        .expect_err("non-page /P refused");
    assert!(matches!(error, Error::Malformed { .. }), "{error:?}");
}

#[test]
fn set_and_clear_round_trip_through_incremental_save() {
    let mut edit = MutableDocument::new(Document::open(base_pdf()).expect("opens"));
    edit.set_page_annotation_page_reference(0, 0, Some(ObjectId::new(6, 0)))
        .expect("retarget to second page");
    edit.set_page_annotation_page_reference(0, 1, Some(ObjectId::new(3, 0)))
        .expect("set second annotation");
    let saved = edit.save_incremental().expect("save set");
    let reopened = Document::open(&saved[..]).expect("reopen set");
    let references = reopened
        .page_annotation_page_references(0)
        .expect("references");
    assert_eq!(
        references,
        vec![
            Some(pdf2::AnnotationPageReference {
                page: ObjectId::new(6, 0),
                page_index: Some(1),
            }),
            Some(pdf2::AnnotationPageReference {
                page: ObjectId::new(3, 0),
                page_index: Some(0),
            }),
        ]
    );
    assert_custom_key_preserved(&reopened);

    let mut edit = MutableDocument::new(reopened);
    edit.clear_page_annotation_page_reference(0, 0)
        .expect("clear first /P");
    let saved = edit.save_incremental().expect("save clear");
    let reopened = Document::open(&saved[..]).expect("reopen clear");
    let references = reopened
        .page_annotation_page_references(0)
        .expect("references");
    assert_eq!(references[0], None);
    assert!(references[1].is_some());
    assert_custom_key_preserved(&reopened);
    assert!(
        annotation_dict(&reopened, ObjectId::new(4, 0))
            .get(b"P")
            .is_none()
    );
}

#[test]
fn invalid_references_and_indexes_are_refused_before_changing() {
    let mut edit = MutableDocument::new(Document::open(base_pdf()).expect("opens"));
    for target in [ObjectId::new(2, 0), ObjectId::new(9, 0)] {
        let error = edit
            .set_page_annotation_page_reference(0, 0, Some(target))
            .expect_err("non-page target refused");
        assert!(matches!(error, Error::Malformed { .. }), "{error:?}");
    }
    let error = edit
        .set_page_annotation_page_reference(0, 2, Some(ObjectId::new(6, 0)))
        .expect_err("past-last annotation refused");
    assert!(matches!(error, Error::Malformed { .. }), "{error:?}");
    let error = edit
        .set_page_annotation_page_reference(5, 0, Some(ObjectId::new(6, 0)))
        .expect_err("past-last page refused");
    assert!(matches!(error, Error::Malformed { .. }), "{error:?}");
    let error = edit
        .clear_page_annotation_page_reference(0, 2)
        .expect_err("clear past-last annotation refused");
    assert!(matches!(error, Error::Malformed { .. }), "{error:?}");

    let saved = edit.save_incremental().expect("save unchanged");
    let reopened = Document::open(&saved[..]).expect("reopen");
    let references = reopened
        .page_annotation_page_references(0)
        .expect("references");
    assert_eq!(
        references[0],
        Some(pdf2::AnnotationPageReference {
            page: ObjectId::new(3, 0),
            page_index: Some(0),
        })
    );
    assert_custom_key_preserved(&reopened);
    assert_eq!(
        annotation_dict(&reopened, ObjectId::new(4, 0)).get(b"P"),
        Some(&Object::Reference(ObjectId::new(3, 0)))
    );
}
