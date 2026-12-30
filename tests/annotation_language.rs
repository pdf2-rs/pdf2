//! Page annotation `/Lang` strings (§12.5.2 Table 166): reading, authoring,
//! clearing, key preservation and bounded refusals.

use pdf2::{Document, Error, MutableDocument, ObjectId};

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
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Annots [4 0 R 5 0 R] >>".into(),
        "<< /Type /Annot /Subtype /Text /Rect [0 0 10 10] /Lang (en-US) /Custom (keep me) >>"
            .into(),
        "<< /Type /Annot /Subtype /Square /Rect [0 0 20 20] >>".into(),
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
fn reads_languages_in_annots_order_and_none_when_absent() {
    let document = Document::open(base_pdf()).expect("opens");
    assert_eq!(
        document.page_annotation_languages(0).expect("languages"),
        vec![Some("en-US".into()), None]
    );

    let no_annots = build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>".into(),
    ]);
    let document = Document::open(no_annots).expect("opens");
    assert!(
        document
            .page_annotation_languages(0)
            .expect("languages")
            .is_empty()
    );
}

#[test]
fn malformed_non_string_lang_is_refused() {
    for value in ["/English", "42", "[ (en-US) ]"] {
        let pdf = build_pdf(&[
            "<< /Type /Catalog /Pages 2 0 R >>".into(),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Annots [4 0 R] >>".into(),
            format!("<< /Type /Annot /Subtype /Text /Rect [0 0 10 10] /Lang {value} >>"),
        ]);
        let document = Document::open(pdf).expect("opens");
        let error = document
            .page_annotation_languages(0)
            .expect_err("non-string /Lang refused");
        assert!(matches!(error, Error::Malformed { .. }), "{error:?}");
    }
}

#[test]
fn overlong_lang_is_refused_when_reading() {
    let long = "x".repeat(4097);
    let pdf = build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Annots [4 0 R] >>".into(),
        format!("<< /Type /Annot /Subtype /Text /Rect [0 0 10 10] /Lang ({long}) >>"),
    ]);
    let document = Document::open(pdf).expect("opens");
    let error = document
        .page_annotation_languages(0)
        .expect_err("overlong /Lang refused");
    assert!(
        matches!(
            error,
            Error::TooMany {
                what: "a text string",
                limit: 4096
            }
        ),
        "{error:?}"
    );
}

#[test]
fn set_and_clear_round_trip_through_incremental_save() {
    let mut edit = MutableDocument::new(Document::open(base_pdf()).expect("opens"));
    edit.set_page_annotation_language(0, 0, None)
        .expect("clear language");
    let saved = edit.save_incremental().expect("save clear");
    let reopened = Document::open(&saved[..]).expect("reopen clear");
    assert_eq!(
        reopened.page_annotation_languages(0).expect("languages"),
        vec![None, None]
    );
    assert_custom_key_preserved(&reopened);

    let mut edit = MutableDocument::new(reopened);
    edit.set_page_annotation_language(0, 0, Some("fr-CA"))
        .expect("set language");
    edit.set_page_annotation_language(0, 1, Some("ja"))
        .expect("set second language");
    let saved = edit.save_incremental().expect("save set");
    let reopened = Document::open(&saved[..]).expect("reopen set");
    assert_eq!(
        reopened.page_annotation_languages(0).expect("languages"),
        vec![Some("fr-CA".into()), Some("ja".into())]
    );
    assert_custom_key_preserved(&reopened);

    let mut edit = MutableDocument::new(reopened);
    edit.set_page_annotation_language(0, 0, None)
        .expect("clear again");
    let saved = edit.save_incremental().expect("save second clear");
    let reopened = Document::open(&saved[..]).expect("reopen second clear");
    assert_eq!(
        reopened.page_annotation_languages(0).expect("languages"),
        vec![None, Some("ja".into())]
    );
    assert_custom_key_preserved(&reopened);
}

#[test]
fn invalid_values_are_refused_before_changing_the_annotation() {
    let mut edit = MutableDocument::new(Document::open(base_pdf()).expect("opens"));
    for value in ["", "en\nUS", "en\0US"] {
        let error = edit
            .set_page_annotation_language(0, 0, Some(value))
            .expect_err("invalid language refused");
        assert!(matches!(error, Error::Malformed { .. }), "{error:?}");
    }
    let overlong = "x".repeat(4097);
    let error = edit
        .set_page_annotation_language(0, 0, Some(&overlong))
        .expect_err("overlong language refused");
    assert!(
        matches!(
            error,
            Error::TooMany {
                what: "a text string",
                limit: 4096
            }
        ),
        "{error:?}"
    );
    assert!(
        edit.changes().is_empty(),
        "failed edits changed the overlay"
    );

    edit.set_page_annotation_language(0, 0, Some("de-DE"))
        .expect("valid language");
    let saved = edit.save_incremental().expect("save");
    let reopened = Document::open(&saved[..]).expect("reopen");
    assert_eq!(
        reopened.page_annotation_languages(0).expect("languages"),
        vec![Some("de-DE".into()), None]
    );
}

#[test]
fn invalid_annotation_index_and_type_are_refused() {
    let mut edit = MutableDocument::new(Document::open(base_pdf()).expect("opens"));
    let error = edit
        .set_page_annotation_language(0, 2, Some("en-US"))
        .expect_err("annotation index out of range");
    assert!(matches!(error, Error::Malformed { .. }), "{error:?}");
    let error = edit
        .set_page_annotation_language(1, 0, Some("en-US"))
        .expect_err("page index out of range");
    assert!(matches!(error, Error::Malformed { .. }), "{error:?}");

    let non_dict = build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Annots [4 0 R] >>".into(),
        "42".into(),
    ]);
    let mut edit = MutableDocument::new(Document::open(non_dict).expect("opens"));
    let error = edit
        .set_page_annotation_language(0, 0, Some("en-US"))
        .expect_err("non-dictionary annotation refused");
    assert!(matches!(error, Error::Malformed { .. }), "{error:?}");
    assert!(edit.changes().is_empty(), "failed edit changed the overlay");
}

#[test]
fn empty_and_control_lang_strings_are_refused_when_reading() {
    for value in ["()", "<656E095553>"] {
        let pdf = build_pdf(&[
            "<< /Type /Catalog /Pages 2 0 R >>".into(),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Annots [4 0 R] >>".into(),
            format!("<< /Type /Annot /Subtype /Text /Rect [0 0 10 10] /Lang {value} >>"),
        ]);
        let document = Document::open(pdf).expect("opens");
        let error = document
            .page_annotation_languages(0)
            .expect_err("empty or control /Lang refused");
        assert!(
            matches!(error, Error::Malformed { .. }),
            "{value}: {error:?}"
        );
    }
}
