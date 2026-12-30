//! FreeText `/DS` default style reading and authoring (§12.5.6.6 Table 174).

use pdf2::{Document, Error, FreeTextProperties, MutableDocument};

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

fn page(annotations: &str) -> String {
    format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Annots [{annotations}] >>")
}

fn styles_pdf() -> Vec<u8> {
    build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        page("4 0 R 5 0 R 6 0 R 7 0 R"),
        "<< /Type /Annot /Subtype /FreeText /Rect [10 10 120 50] \
         /Contents (Note) /DS (font: 10pt Helvetica; color: #000000) >>"
            .into(),
        "<< /Type /Annot /Subtype /Square /Rect [150 10 220 80] >>".into(),
        "<< /Type /Annot /Subtype /FreeText /Rect [10 80 120 120] /DS 8 0 R >>".into(),
        "<< /Type /Annot /Subtype /FreeText /Rect [10 150 120 190] /DS null >>".into(),
        "(font: 12pt sans-serif)".into(),
    ])
}

fn detail_pdf() -> Vec<u8> {
    build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        page("4 0 R 5 0 R"),
        "<< /Type /Annot /Subtype /FreeText /Rect [10 10 120 50] \
         /Contents (Note) /C [1 0 0] /DA (/Helv 12 Tf 0 g) /Q 1 \
         /IT /FreeTextCallout /CL [10 10 60 70] /DS (font: 8pt serif) >>"
            .into(),
        "<< /Type /Annot /Subtype /Square /Rect [150 10 220 80] >>".into(),
    ])
}

#[test]
fn reads_absent_null_direct_and_indirect_styles_in_freetext_order() {
    let doc = Document::open(styles_pdf()).expect("opens");
    assert_eq!(
        doc.free_text_default_styles(0).expect("styles"),
        vec![
            Some("font: 10pt Helvetica; color: #000000".into()),
            Some("font: 12pt sans-serif".into()),
            None,
        ]
    );
    assert_eq!(doc.free_text_annotations(0).expect("free text").len(), 3);
}

#[test]
fn refuses_non_string_and_oversized_styles() {
    for value in ["42", "/Helv", "[1 2]"] {
        let pdf = build_pdf(&[
            "<< /Type /Catalog /Pages 2 0 R >>".into(),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
            page("4 0 R"),
            format!("<< /Type /Annot /Subtype /FreeText /Rect [10 10 120 50] /DS {value} >>"),
        ]);
        let doc = Document::open(pdf).expect("opens");
        assert!(
            doc.free_text_default_styles(0).is_err(),
            "/DS {value} must be refused"
        );
    }
    let oversized = "a".repeat(4097);
    let pdf = build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        page("4 0 R"),
        format!("<< /Type /Annot /Subtype /FreeText /Rect [10 10 120 50] /DS ({oversized}) >>"),
    ]);
    let doc = Document::open(pdf).expect("opens");
    assert!(doc.free_text_default_styles(0).is_err());
}

#[test]
fn authoring_and_clearing_preserve_other_entries() {
    let mut edit = MutableDocument::new(Document::open(detail_pdf()).expect("opens"));
    edit.set_free_text_default_style(0, 0, Some("font: 9pt Courier"))
        .expect("set style");
    let saved = edit.save_incremental().expect("save");
    let reopened = Document::open(&saved[..]).expect("reopen");
    assert_eq!(
        reopened.free_text_default_styles(0).expect("styles"),
        vec![Some("font: 9pt Courier".into())]
    );
    let items = reopened.free_text_annotations(0).expect("free text");
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].contents.as_deref(), Some("Note"));
    assert_eq!(
        items[0].default_appearance.as_deref(),
        Some("/Helv 12 Tf 0 g")
    );
    assert_eq!(items[0].quadding, 1);
    assert_eq!(items[0].intent.as_deref(), Some("FreeTextCallout"));
    assert_eq!(items[0].callout, vec![(10.0, 10.0), (60.0, 70.0)]);
    let details = reopened.page_annotation_details(0).expect("details");
    assert_eq!(details[0].colour, vec![1.0, 0.0, 0.0]);

    let mut clear = MutableDocument::new(Document::open(&saved[..]).expect("reopen"));
    clear
        .set_free_text_default_style(0, 0, None)
        .expect("clear style");
    let saved = clear.save_incremental().expect("save clear");
    let reopened = Document::open(&saved[..]).expect("reopen");
    assert_eq!(
        reopened.free_text_default_styles(0).expect("styles"),
        vec![None]
    );
    let items = reopened.free_text_annotations(0).expect("free text");
    assert_eq!(items[0].contents.as_deref(), Some("Note"));
    assert_eq!(
        items[0].default_appearance.as_deref(),
        Some("/Helv 12 Tf 0 g")
    );
    assert_eq!(items[0].quadding, 1);
    assert_eq!(items[0].intent.as_deref(), Some("FreeTextCallout"));
    assert_eq!(items[0].callout, vec![(10.0, 10.0), (60.0, 70.0)]);
    let details = reopened.page_annotation_details(0).expect("details");
    assert_eq!(details[0].colour, vec![1.0, 0.0, 0.0]);
}

#[test]
fn callout_authoring_matches_reader_coordinate_cap() {
    let max_points: Vec<(f64, f64)> = (0..2048)
        .map(|index| (f64::from(index), f64::from(index) + 0.5))
        .collect();
    let mut edit = MutableDocument::new(Document::open(detail_pdf()).expect("opens"));
    edit.set_free_text_annotation(
        0,
        0,
        &FreeTextProperties {
            callout: max_points.clone(),
            ..FreeTextProperties::default()
        },
    )
    .expect("2048 points are writable and readable");
    let saved = edit.save_incremental().expect("save");
    let reopened = Document::open(&saved[..]).expect("reopen");
    let items = reopened.free_text_annotations(0).expect("free text");
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].callout, max_points);

    let mut edit = MutableDocument::new(Document::open(&saved[..]).expect("reopen"));
    let too_many: Vec<(f64, f64)> = (0..2049)
        .map(|index| (f64::from(index), f64::from(index) + 0.5))
        .collect();
    let error = edit
        .set_free_text_annotation(
            0,
            0,
            &FreeTextProperties {
                callout: too_many,
                ..FreeTextProperties::default()
            },
        )
        .expect_err("2049 points exceed the 4096-coordinate reader cap");
    assert!(matches!(
        error,
        Error::TooMany {
            what: "FreeText callout points",
            limit: 2048
        }
    ));
    let saved = edit.save_incremental().expect("save unchanged");
    let reopened = Document::open(&saved[..]).expect("reopen");
    let items = reopened.free_text_annotations(0).expect("free text");
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].callout, max_points);
}

#[test]
fn uses_freetext_ordinal_and_refuses_invalid_targets_atomically() {
    let mut edit = MutableDocument::new(Document::open(detail_pdf()).expect("opens"));
    // Ordinal 1 is past the single FreeText annotation even though the page
    // has a second annotation (a Square).
    assert!(edit.set_free_text_default_style(0, 1, Some("x")).is_err());
    // Ordinal 0 is the FreeText, not the preceding Square on a reordered page.
    let reordered = build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        page("5 0 R 4 0 R"),
        "<< /Type /Annot /Subtype /FreeText /Rect [10 10 120 50] /DS (old) >>".into(),
        "<< /Type /Annot /Subtype /Square /Rect [150 10 220 80] >>".into(),
    ]);
    let mut edit = MutableDocument::new(Document::open(reordered).expect("opens"));
    let oversized = "a".repeat(4097);
    assert!(
        edit.set_free_text_default_style(0, 0, Some(&oversized))
            .is_err()
    );
    assert!(edit.set_free_text_default_style(0, 1, Some("new")).is_err());
    edit.set_free_text_default_style(0, 0, Some("fresh"))
        .expect("set style");
    let saved = edit.save_incremental().expect("save");
    let reopened = Document::open(&saved[..]).expect("reopen");
    assert_eq!(
        reopened.free_text_default_styles(0).expect("styles"),
        vec![Some("fresh".into())]
    );
    let details = reopened.page_annotation_details(0).expect("details");
    assert_eq!(details[0].subtype, "Square");
    assert_eq!(details[0].rect, pdf2::Rect::new(150.0, 10.0, 220.0, 80.0));

    // A page whose only annotation is not FreeText has no target at ordinal 0.
    let no_freetext = build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        page("4 0 R"),
        "<< /Type /Annot /Subtype /Square /Rect [10 10 120 50] >>".into(),
    ]);
    let mut edit = MutableDocument::new(Document::open(no_freetext).expect("opens"));
    assert!(edit.set_free_text_default_style(0, 0, Some("new")).is_err());

    // The failed oversized write left the existing style readable unchanged.
    let original = build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        page("4 0 R"),
        "<< /Type /Annot /Subtype /FreeText /Rect [10 10 120 50] /DS (old) >>".into(),
    ]);
    let mut edit = MutableDocument::new(Document::open(original).expect("opens"));
    assert!(
        edit.set_free_text_default_style(0, 0, Some(&oversized))
            .is_err()
    );
    let saved = edit.save_incremental().expect("save unchanged");
    let reopened = Document::open(&saved[..]).expect("reopen");
    assert_eq!(
        reopened.free_text_default_styles(0).expect("styles"),
        vec![Some("old".into())]
    );
}
