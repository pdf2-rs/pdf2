fn pdf(objects: &[&str]) -> Vec<u8> {
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::new();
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

#[test]
fn annotation_dates_parse_modification_dates() {
    let document = pdf2::Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Annots [4 0 R 5 0 R] >>",
        "<< /Type /Annot /Subtype /Text /Rect [0 0 10 10] /M (D:20260102030405Z) >>",
        "<< /Type /Annot /Subtype /Square /Rect [0 0 10 10] >>",
    ]))
    .expect("opens");
    assert_eq!(
        document.page_annotation_dates(0).expect("dates"),
        vec![
            Some(pdf2::PdfDate::parse("D:20260102030405Z").unwrap()),
            None
        ]
    );
}

#[test]
fn a_malformed_modification_date_is_none_not_a_page_error() {
    let document = pdf2::Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Annots [4 0 R 5 0 R] >>",
        "<< /Type /Annot /Subtype /Text /Rect [0 0 10 10] /M (D:20260102030405Z) >>",
        "<< /Type /Annot /Subtype /Square /Rect [10 10 20 20] /M (not-a-date) >>",
    ]))
    .expect("opens");
    assert_eq!(
        document.page_annotation_dates(0).expect("dates"),
        vec![
            Some(pdf2::PdfDate::parse("D:20260102030405Z").unwrap()),
            None
        ]
    );
    let details = document.page_annotation_details(0).expect("details");
    assert_eq!(details.len(), 2);
    assert!(details[0].modification_date.is_some());
    assert_eq!(details[1].modification_date, None);
}

#[test]
fn annotation_creation_dates_parse_and_ignore_malformed() {
    let document = pdf2::Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Annots [4 0 R 5 0 R 6 0 R] >>",
        "<< /Type /Annot /Subtype /Text /Rect [0 0 10 10] /CreationDate (D:20260102030405Z) /M (D:20260203040506Z) >>",
        "<< /Type /Annot /Subtype /Square /Rect [10 10 20 20] /CreationDate (not-a-date) >>",
        "<< /Type /Annot /Subtype /Circle /Rect [20 20 30 30] >>",
    ]))
    .expect("opens");
    assert_eq!(
        document
            .page_annotation_creation_dates(0)
            .expect("creation dates"),
        vec![
            Some(pdf2::PdfDate::parse("D:20260102030405Z").unwrap()),
            None,
            None
        ]
    );
    assert_eq!(
        document
            .page_annotation_dates(0)
            .expect("modification dates"),
        vec![
            Some(pdf2::PdfDate::parse("D:20260203040506Z").unwrap()),
            None,
            None
        ]
    );
}

#[test]
fn annotation_creation_date_authoring_round_trips_clears_and_refuses_atomically() {
    let source = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Annots [4 0 R] >>",
        "<< /Type /Annot /Subtype /Text /Rect [0 0 10 10] /M (D:20260102030405Z) >>",
    ]);
    let mut edit = pdf2::MutableDocument::new(pdf2::Document::open(source).expect("opens"));
    edit.set_page_annotation_creation_date(0, 0, Some("D:20261222120000Z"))
        .expect("sets creation date");
    let created = edit.save_incremental().expect("saves");
    let document = pdf2::Document::open(created.clone()).expect("opens");
    assert_eq!(
        document
            .page_annotation_creation_dates(0)
            .expect("creation dates"),
        vec![Some(
            pdf2::PdfDate::parse("D:20261222120000Z").expect("date")
        )]
    );
    assert_eq!(
        document
            .page_annotation_dates(0)
            .expect("modification dates"),
        vec![Some(
            pdf2::PdfDate::parse("D:20260102030405Z").expect("date")
        )]
    );

    let mut edit =
        pdf2::MutableDocument::new(pdf2::Document::open(created.clone()).expect("opens"));
    assert!(
        edit.set_page_annotation_creation_date(0, 0, Some("not-a-date"))
            .is_err()
    );
    let long = "x".repeat(65);
    assert!(matches!(
        edit.set_page_annotation_creation_date(0, 0, Some(&long)),
        Err(pdf2::Error::TooMany {
            what: "an annotation /CreationDate date",
            limit: 64,
        })
    ));
    let unchanged = pdf2::Document::open(edit.save_incremental().expect("saves")).expect("opens");
    assert_eq!(
        unchanged
            .page_annotation_creation_dates(0)
            .expect("creation dates"),
        vec![Some(
            pdf2::PdfDate::parse("D:20261222120000Z").expect("date")
        )]
    );
    assert_eq!(
        unchanged
            .page_annotation_dates(0)
            .expect("modification dates"),
        vec![Some(
            pdf2::PdfDate::parse("D:20260102030405Z").expect("date")
        )]
    );

    let mut edit = pdf2::MutableDocument::new(pdf2::Document::open(created).expect("opens"));
    edit.set_page_annotation_creation_date(0, 0, None)
        .expect("clears creation date");
    let cleared = pdf2::Document::open(edit.save_incremental().expect("saves")).expect("opens");
    assert_eq!(
        cleared
            .page_annotation_creation_dates(0)
            .expect("creation dates"),
        vec![None]
    );
    assert_eq!(
        cleared
            .page_annotation_dates(0)
            .expect("modification dates"),
        vec![Some(
            pdf2::PdfDate::parse("D:20260102030405Z").expect("date")
        )]
    );
}
