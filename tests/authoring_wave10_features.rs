use pdf2::{
    AnnotationBorderStyle, Document, DocumentBuilder, MutableDocument, PdfDate, Rect,
    ViewerBoundaryPreferences, ViewerPreferences,
};

fn pdf(objects: &[&str]) -> Vec<u8> {
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n{body}\nendobj\n", index + 1).as_bytes());
    }
    let xref = out.len();
    out.extend_from_slice(format!("xref\n0 {}\n", objects.len() + 1).as_bytes());
    out.extend_from_slice(b"0000000000 65535 f \n");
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

fn one_page_with_annotation() -> Vec<u8> {
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R] >>",
        "<< /Type /Annot /Subtype /Square /Rect [10 10 60 60] >>",
    ])
}

fn built_document() -> DocumentBuilder {
    let mut builder = DocumentBuilder::new();
    builder.add_page(Rect::new(0.0, 0.0, 200.0, 200.0), "");
    builder.add_page(Rect::new(0.0, 0.0, 200.0, 200.0), "");
    builder
}

#[test]
fn viewer_boundary_preferences_round_trip_preserve_and_refuse() {
    let absent = Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [] /Count 0 >>",
    ]))
    .expect("opens");
    assert_eq!(absent.viewer_boundary_preferences().expect("reads"), None);

    let boundaries = ViewerBoundaryPreferences {
        view_area: Some("MediaBox".into()),
        view_clip: Some("CropBox".into()),
        print_area: Some("TrimBox".into()),
        print_clip: Some("ArtBox".into()),
    };
    let mut builder = built_document();
    let preferences = ViewerPreferences {
        hide_toolbar: true,
        ..ViewerPreferences::default()
    };
    builder
        .set_viewer_preferences(&preferences)
        .expect("writes");
    builder
        .set_viewer_boundary_preferences(&boundaries)
        .expect("writes boundaries");
    let doc = Document::open(builder.save().expect("saves")).expect("opens");
    assert_eq!(
        doc.viewer_preferences().expect("reads"),
        Some(preferences.clone())
    );
    assert_eq!(
        doc.viewer_boundary_preferences().expect("reads"),
        Some(boundaries.clone())
    );

    let bad = ViewerBoundaryPreferences {
        view_area: Some("PageBox".into()),
        ..ViewerBoundaryPreferences::default()
    };
    let before = builder.save().expect("saves");
    assert!(builder.set_viewer_boundary_preferences(&bad).is_err());
    assert_eq!(builder.save().expect("saves"), before);

    let mut edit = MutableDocument::new(doc);
    edit.set_viewer_boundary_preferences(&ViewerBoundaryPreferences {
        view_area: Some("BleedBox".into()),
        ..ViewerBoundaryPreferences::default()
    })
    .expect("updates");
    edit.set_viewer_boundary_preferences(&bad)
        .expect_err("refuses");
    let updated = Document::open(edit.save_incremental().expect("saves")).expect("opens");
    assert_eq!(
        updated.viewer_boundary_preferences().expect("reads"),
        Some(ViewerBoundaryPreferences {
            view_area: Some("BleedBox".into()),
            ..ViewerBoundaryPreferences::default()
        })
    );
    assert_eq!(
        updated.viewer_preferences().expect("reads"),
        Some(preferences)
    );

    // Clearing every boundary leaves other preference entries intact.
    let mut edit = MutableDocument::new(updated);
    edit.set_viewer_boundary_preferences(&ViewerBoundaryPreferences::default())
        .expect("clears");
    let cleared = Document::open(edit.save_incremental().expect("saves")).expect("opens");
    assert_eq!(
        cleared.viewer_boundary_preferences().expect("reads"),
        Some(ViewerBoundaryPreferences::default())
    );

    let malformed = Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /ViewerPreferences << /ViewArea 7 >> >>",
        "<< /Type /Pages /Kids [] /Count 0 >>",
    ]))
    .expect("opens");
    assert!(malformed.viewer_boundary_preferences().is_err());
}

#[test]
fn annotation_visual_properties_round_trip_and_refuse_invalid() {
    let doc = Document::open(one_page_with_annotation()).expect("opens");
    let mut edit = MutableDocument::new(doc);
    edit.set_page_annotation_blend_mode(0, 0, Some("Multiply"))
        .expect("sets blend");
    edit.set_page_annotation_interior_color(0, 0, Some([0.25, 0.5, 0.75]))
        .expect("sets interior");
    let border = AnnotationBorderStyle {
        width: 2.5,
        style: "D".into(),
        dashes: vec![3.0, 1.0],
    };
    edit.set_page_annotation_border_style(0, 0, Some(&border))
        .expect("sets border");
    let bytes = edit.save_incremental().expect("saves");
    let doc = Document::open(bytes.clone()).expect("opens");
    assert_eq!(
        doc.page_annotation_blend_modes(0).expect("reads"),
        vec![Some("Multiply".into())]
    );
    let interior = doc.page_annotation_interior_colours(0).expect("reads");
    assert_eq!(interior.len(), 1);
    assert_eq!(interior[0].len(), 3);
    assert!((interior[0][0] - 0.25).abs() < 1e-9);
    assert!((interior[0][1] - 0.5).abs() < 1e-9);
    assert!((interior[0][2] - 0.75).abs() < 1e-9);
    assert_eq!(
        doc.page_annotation_border_styles(0).expect("reads"),
        vec![Some(border.clone())]
    );

    let mut edit = MutableDocument::new(doc);
    assert!(
        edit.set_page_annotation_blend_mode(0, 0, Some("Vivid"))
            .is_err()
    );
    assert!(
        edit.set_page_annotation_interior_color(0, 0, Some([1.5, 0.0, 0.0]))
            .is_err()
    );
    let odd = AnnotationBorderStyle {
        width: 1.0,
        style: "S".into(),
        dashes: vec![1.0],
    };
    assert!(
        edit.set_page_annotation_border_style(0, 0, Some(&odd))
            .is_err()
    );
    let negative = AnnotationBorderStyle {
        width: -1.0,
        style: "S".into(),
        dashes: Vec::new(),
    };
    assert!(
        edit.set_page_annotation_border_style(0, 0, Some(&negative))
            .is_err()
    );
    let unknown = AnnotationBorderStyle {
        width: 1.0,
        style: "X".into(),
        dashes: Vec::new(),
    };
    assert!(
        edit.set_page_annotation_border_style(0, 0, Some(&unknown))
            .is_err()
    );
    let unchanged = Document::open(edit.save_incremental().expect("saves")).expect("opens");
    assert_eq!(
        unchanged.page_annotation_blend_modes(0).expect("reads"),
        vec![Some("Multiply".into())]
    );
    assert_eq!(
        unchanged.page_annotation_border_styles(0).expect("reads"),
        vec![Some(border)]
    );

    let mut edit = MutableDocument::new(Document::open(bytes).expect("opens"));
    edit.set_page_annotation_blend_mode(0, 0, None)
        .expect("clears blend");
    edit.set_page_annotation_interior_color(0, 0, None)
        .expect("clears interior");
    edit.set_page_annotation_border_style(0, 0, None)
        .expect("clears border");
    let cleared = Document::open(edit.save_incremental().expect("saves")).expect("opens");
    assert_eq!(
        cleared.page_annotation_blend_modes(0).expect("reads"),
        vec![None]
    );
    assert_eq!(
        cleared.page_annotation_interior_colours(0).expect("reads"),
        vec![Vec::<f64>::new()]
    );
    assert_eq!(
        cleared.page_annotation_border_styles(0).expect("reads"),
        vec![None]
    );

    let defaults = Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R] >>",
        "<< /Type /Annot /Subtype /Square /Rect [10 10 60 60] /BS << >> >>",
    ]))
    .expect("opens");
    assert_eq!(
        defaults.page_annotation_border_styles(0).expect("reads"),
        vec![Some(AnnotationBorderStyle::default())]
    );
}

#[test]
fn annotation_underline_border_style_round_trips_and_refuses_unknown() {
    let doc = Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R] >>",
        "<< /Type /Annot /Subtype /Square /Rect [10 10 60 60] /BS << /W 2 /S /U >> >>",
    ]))
    .expect("opens");
    let underline = AnnotationBorderStyle {
        width: 2.0,
        style: "U".into(),
        dashes: Vec::new(),
    };
    assert_eq!(
        doc.page_annotation_border_styles(0).expect("reads"),
        vec![Some(underline.clone())]
    );

    let mut edit = MutableDocument::new(doc);
    edit.set_page_annotation_border_style(0, 0, Some(&underline))
        .expect("sets underline");
    let bytes = edit.save_incremental().expect("saves");
    let reopened = Document::open(bytes).expect("opens");
    assert_eq!(
        reopened.page_annotation_border_styles(0).expect("reads"),
        vec![Some(underline)]
    );

    let mut edit = MutableDocument::new(reopened);
    let unknown = AnnotationBorderStyle {
        width: 1.0,
        style: "Z".into(),
        dashes: Vec::new(),
    };
    assert!(
        edit.set_page_annotation_border_style(0, 0, Some(&unknown))
            .is_err(),
        "unknown writer styles stay refused"
    );

    let invalid = Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R] >>",
        "<< /Type /Annot /Subtype /Square /Rect [10 10 60 60] /BS << /W 1 /S /Z >> >>",
    ]))
    .expect("opens");
    assert!(
        invalid.page_annotation_border_styles(0).is_err(),
        "unknown reader styles stay refused"
    );
}

#[test]
fn annotation_metadata_round_trip_and_refuse_invalid_date() {
    let doc = Document::open(one_page_with_annotation()).expect("opens");
    let mut edit = MutableDocument::new(doc);
    edit.set_page_annotation_unique_name(0, 0, Some("annot-42"))
        .expect("sets name");
    edit.set_page_annotation_modification_date(0, 0, Some("D:20261222120000Z"))
        .expect("sets date");
    let bytes = edit.save_incremental().expect("saves");
    let doc = Document::open(bytes.clone()).expect("opens");
    assert_eq!(
        doc.page_annotation_unique_names(0).expect("reads"),
        vec![Some("annot-42".into())]
    );
    let dates = doc.page_annotation_dates(0).expect("reads");
    assert_eq!(
        dates,
        vec![Some(PdfDate::parse("D:20261222120000Z").expect("date"))]
    );

    let mut edit = MutableDocument::new(doc);
    assert!(
        edit.set_page_annotation_modification_date(0, 0, Some("not-a-date"))
            .is_err()
    );
    let long = "x".repeat(4097);
    assert!(
        edit.set_page_annotation_unique_name(0, 0, Some(&long))
            .is_err()
    );
    let unchanged = Document::open(edit.save_incremental().expect("saves")).expect("opens");
    assert_eq!(
        unchanged.page_annotation_unique_names(0).expect("reads"),
        vec![Some("annot-42".into())]
    );
    assert_eq!(
        unchanged.page_annotation_dates(0).expect("reads"),
        vec![Some(PdfDate::parse("D:20261222120000Z").expect("date"))]
    );

    let mut edit = MutableDocument::new(Document::open(bytes).expect("opens"));
    edit.set_page_annotation_unique_name(0, 0, None)
        .expect("clears name");
    edit.set_page_annotation_modification_date(0, 0, None)
        .expect("clears date");
    let cleared = Document::open(edit.save_incremental().expect("saves")).expect("opens");
    assert_eq!(
        cleared.page_annotation_unique_names(0).expect("reads"),
        vec![None]
    );
    assert_eq!(cleared.page_annotation_dates(0).expect("reads"), vec![None]);
}

#[test]
fn page_last_modified_and_user_unit_round_trip_and_refuse_invalid() {
    let date = "D:20261222143000+01'00'";
    let mut builder = built_document();
    builder
        .set_page_last_modified(0, Some(date))
        .expect("sets date");
    builder.set_page_user_unit(0, 2.5).expect("sets unit");
    let bytes = builder.save().expect("saves");
    let doc = Document::open(bytes.clone()).expect("opens");
    assert_eq!(
        doc.page_last_modified(0).expect("reads"),
        Some(PdfDate::parse(date).expect("date"))
    );
    assert_eq!(doc.page_last_modified(1).expect("reads"), None);
    assert_eq!(
        doc.page_user_unit(&doc.page(0).expect("page"))
            .expect("reads"),
        2.5
    );

    let before = builder.save().expect("saves");
    assert!(builder.set_page_last_modified(0, Some("nope")).is_err());
    assert!(builder.set_page_user_unit(0, 0.0).is_err());
    assert!(builder.set_page_user_unit(0, f64::NAN).is_err());
    assert!(builder.set_page_user_unit(5, 2.0).is_err());
    assert_eq!(builder.save().expect("saves"), before);

    let mut edit = MutableDocument::new(doc);
    edit.set_page_last_modified(0, None).expect("clears date");
    edit.clear_page_user_unit(0).expect("clears unit");
    let updated = Document::open(edit.save_incremental().expect("saves")).expect("opens");
    assert_eq!(updated.page_last_modified(0).expect("reads"), None);
    assert_eq!(
        updated
            .page_user_unit(&updated.page(0).expect("page"))
            .expect("reads"),
        1.0
    );

    let malformed = Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /LastModified 5 >>",
    ]))
    .expect("opens");
    assert!(malformed.page_last_modified(0).is_err());
}
