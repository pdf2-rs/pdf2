use pdf2::{
    Document, DocumentBuilder, MarkInfo, MutableDocument, PageLabelRange, Rect, ViewerPreferences,
    ViewerPrintPreferences,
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

fn built_document() -> DocumentBuilder {
    let mut builder = DocumentBuilder::new();
    builder.add_page(Rect::new(0.0, 0.0, 200.0, 200.0), "");
    builder.add_page(Rect::new(0.0, 0.0, 200.0, 200.0), "");
    builder
}

#[test]
fn viewer_preferences_print_fields_round_trip_and_refuse_invalid() {
    let prefs = ViewerPreferences {
        hide_toolbar: true,
        ..ViewerPreferences::default()
    };
    let mut print = ViewerPrintPreferences {
        print_page_range: vec![(0, 1), (3, 3)],
        num_copies: Some(2),
        enforce: vec!["HideToolbar".into(), "NumCopies".into()],
    };
    let mut builder = built_document();
    builder.set_viewer_preferences(&prefs).expect("writes");
    builder
        .set_viewer_print_preferences(&print)
        .expect("writes");
    let bytes = builder.save().expect("saves");
    let doc = Document::open(bytes.clone()).expect("opens");
    assert_eq!(
        doc.viewer_preferences().expect("reads"),
        Some(prefs.clone())
    );
    assert_eq!(
        doc.viewer_print_preferences().expect("reads"),
        Some(print.clone())
    );

    let mut edit = MutableDocument::new(doc);
    print.print_page_range = vec![(0, 0)];
    print.num_copies = None;
    print.enforce = vec!["DisplayDocTitle".into()];
    edit.set_viewer_print_preferences(&print).expect("updates");
    let updated = Document::open(edit.save_incremental().expect("saves")).expect("opens");
    assert_eq!(updated.viewer_preferences().expect("reads"), Some(prefs));
    assert_eq!(
        updated.viewer_print_preferences().expect("reads"),
        Some(print.clone())
    );

    let mut bad = ViewerPrintPreferences {
        print_page_range: vec![(0, 1), (1, 2)],
        ..ViewerPrintPreferences::default()
    };
    let mut builder = built_document();
    builder.add_page(Rect::new(0.0, 0.0, 100.0, 100.0), "");
    let before = builder.save().expect("saves");
    assert!(builder.set_viewer_print_preferences(&bad).is_err());
    assert_eq!(builder.save().expect("saves"), before);

    bad.print_page_range = vec![(2, 1)];
    assert!(builder.set_viewer_print_preferences(&bad).is_err());
    bad.print_page_range = vec![(0, 0)];
    bad.num_copies = Some(0);
    assert!(builder.set_viewer_print_preferences(&bad).is_err());
    bad.num_copies = Some(1);
    bad.enforce = vec!["NotAKey".into()];
    assert!(builder.set_viewer_print_preferences(&bad).is_err());
    bad.enforce = vec!["HideToolbar".into(), "HideToolbar".into()];
    assert!(builder.set_viewer_print_preferences(&bad).is_err());
    assert_eq!(builder.save().expect("saves"), before);

    let malformed = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /ViewerPreferences << /PrintPageRange [0 1 2] >> >>",
        "<< /Type /Pages /Kids [] /Count 0 >>",
    ]);
    let doc = Document::open(malformed).expect("opens");
    assert!(doc.viewer_print_preferences().is_err());
}

#[test]
fn mark_info_reads_writes_and_clears_flags() {
    let doc = Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /MarkInfo << /Marked true /Suspects true /UserProperties true /Extra 1 >> >>",
        "<< /Type /Pages /Kids [] /Count 0 >>",
    ]))
    .expect("opens");
    assert_eq!(
        doc.mark_info().expect("reads"),
        Some(MarkInfo {
            marked: true,
            suspects: true,
            user_properties: true,
        })
    );
    let absent = Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [] /Count 0 >>",
    ]))
    .expect("opens");
    assert_eq!(absent.mark_info().expect("reads"), None);

    let mut builder = built_document();
    let info = MarkInfo {
        marked: true,
        suspects: false,
        user_properties: true,
    };
    builder.set_mark_info(&info).expect("writes");
    let doc = Document::open(builder.save().expect("saves")).expect("opens");
    assert_eq!(doc.mark_info().expect("reads"), Some(info));

    let mut edit = MutableDocument::new(doc);
    edit.set_mark_info(&MarkInfo::default())
        .expect("clears flags");
    let updated = Document::open(edit.save_incremental().expect("saves")).expect("opens");
    assert_eq!(updated.mark_info().expect("reads"), None);

    let malformed = Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /MarkInfo << /Suspects (yes) >> >>",
        "<< /Type /Pages /Kids [] /Count 0 >>",
    ]))
    .expect("opens");
    assert!(malformed.mark_info().is_err());
}

#[test]
fn page_metadata_reads_writes_clears_and_encrypts() {
    let mut builder = built_document();
    let packet = b"<?xpacket begin=\"\" id=\"W5M0MpCehiHzreSzNTczkc9d\"?><page-marker/>".to_vec();
    builder
        .set_page_metadata(0, packet.clone())
        .expect("writes page xmp");
    let bytes = builder.save().expect("saves");
    assert!(bytes.windows(13).any(|w| w == b"page-marker/>"));
    let doc = Document::open(bytes).expect("opens");
    assert_eq!(doc.page_metadata(0).expect("reads"), Some(packet.clone()));
    assert_eq!(doc.page_metadata(1).expect("reads"), None);

    let mut edit = MutableDocument::new(doc);
    edit.clear_page_metadata(0).expect("clears");
    let updated = Document::open(edit.save_incremental().expect("saves")).expect("opens");
    assert_eq!(updated.page_metadata(0).expect("reads"), None);

    let malformed = Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Metadata 42 >>",
    ]))
    .expect("opens");
    assert!(malformed.page_metadata(0).is_err());
    assert!(malformed.page_metadata(1).is_err());

    let mut encrypted = built_document();
    let secret = b"<?xpacket begin=\"\"?><secret-page-xmp/>".to_vec();
    encrypted.set_page_metadata(1, secret).expect("writes");
    encrypted.encrypt(b"user", b"owner", -4);
    let bytes = encrypted.save().expect("saves encrypted");
    assert!(!bytes.windows(16).any(|w| w == b"secret-page-xmp"));
    let doc = Document::open_with_password(bytes, b"user").expect("opens");
    assert!(
        doc.page_metadata(1)
            .expect("reads")
            .expect("present")
            .ends_with(b"secret-page-xmp/>")
    );
}

#[test]
fn page_label_ranges_read_structured_rules() {
    let doc = Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /PageLabels << /Nums [0 << /S /D /P (p-) /St 3 >> 2 << /S /r >>] >> >>",
        "<< /Type /Pages /Kids [3 0 R 4 0 R 5 0 R] /Count 3 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>",
    ]))
    .expect("opens");
    assert_eq!(
        doc.page_label_ranges().expect("reads"),
        vec![
            PageLabelRange {
                start: 0,
                style: Some("D".into()),
                prefix: Some("p-".into()),
                first: 3,
            },
            PageLabelRange {
                start: 2,
                style: Some("r".into()),
                prefix: None,
                first: 1,
            },
        ]
    );
    assert_eq!(doc.page_labels().expect("labels"), vec!["p-3", "p-4", "i"]);

    let mut builder = built_document();
    builder
        .set_page_labels(&[
            PageLabelRange {
                start: 0,
                style: Some("A".into()),
                prefix: None,
                first: 1,
            },
            PageLabelRange {
                start: 1,
                style: None,
                prefix: Some("cover".into()),
                first: 1,
            },
        ])
        .expect("writes");
    let doc = Document::open(builder.save().expect("saves")).expect("opens");
    let ranges = doc.page_label_ranges().expect("reads");
    assert_eq!(ranges.len(), 2);
    assert_eq!(ranges[0].style.as_deref(), Some("A"));
    assert_eq!(ranges[1].prefix.as_deref(), Some("cover"));
    assert_eq!(ranges[1].style, None);

    let absent = Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [] /Count 0 >>",
    ]))
    .expect("opens");
    assert!(absent.page_label_ranges().expect("reads").is_empty());
}

#[test]
fn encrypted_builder_round_trips_new_catalog_and_page_fields() {
    let mut builder = built_document();
    let prefs = ViewerPreferences {
        hide_toolbar: true,
        ..ViewerPreferences::default()
    };
    let print = ViewerPrintPreferences {
        print_page_range: vec![(0, 0)],
        num_copies: Some(3),
        enforce: vec!["NumCopies".into()],
    };
    builder.set_viewer_preferences(&prefs).expect("writes");
    builder
        .set_viewer_print_preferences(&print)
        .expect("writes");
    builder
        .set_mark_info(&MarkInfo {
            marked: true,
            suspects: true,
            user_properties: false,
        })
        .expect("writes");
    builder
        .set_page_metadata(
            0,
            b"<?xpacket begin=\"\" id=\"W5M0\"?><encrypted-page-meta/>".to_vec(),
        )
        .expect("writes");
    builder.encrypt(b"user", b"owner", -4);
    let bytes = builder.save().expect("saves encrypted");
    assert!(!bytes.windows(19).any(|w| w == b"encrypted-page-meta"));
    let doc = Document::open_with_password(bytes, b"user").expect("opens");
    assert_eq!(doc.viewer_preferences().expect("reads"), Some(prefs));
    assert_eq!(doc.viewer_print_preferences().expect("reads"), Some(print));
    assert_eq!(
        doc.mark_info().expect("reads"),
        Some(MarkInfo {
            marked: true,
            suspects: true,
            user_properties: false,
        })
    );
    assert!(
        doc.page_metadata(0)
            .expect("reads")
            .expect("present")
            .ends_with(b"encrypted-page-meta/>")
    );
}

#[test]
fn page_metadata_fields_parse_and_refuse_like_catalog_metadata() {
    let xmp = concat!(
        "<x:xmpmeta xmlns:x='adobe:ns:meta/'><rdf:RDF xmlns:rdf='http://www.w3.org/1999/02/22-rdf-syntax-ns#'>",
        "<rdf:Description xmlns:dc='http://purl.org/dc/elements/1.1/' xmlns:pdf='http://ns.adobe.com/pdf/1.3/' xmlns:xmp='http://ns.adobe.com/xap/1.0/'>",
        "<dc:title><rdf:Alt><rdf:li xml:lang='x-default'>Page &amp; Title</rdf:li></rdf:Alt></dc:title>",
        "<dc:creator><rdf:Seq><rdf:li>Page Author</rdf:li></rdf:Seq></dc:creator>",
        "<dc:description><rdf:Alt><rdf:li xml:lang='x-default'>Page description</rdf:li></rdf:Alt></dc:description>",
        "<pdf:Producer>pdf2-page</pdf:Producer>",
        "<xmp:CreateDate>2026-12-29T10:00:00Z</xmp:CreateDate>",
        "<xmp:ModifyDate>2026-12-29T11:00:00Z</xmp:ModifyDate>",
        "<dc:subject><rdf:Bag><rdf:li>page-tag</rdf:li><rdf:li>second</rdf:li></rdf:Bag></dc:subject>",
        "<dc:language><rdf:Bag><rdf:li>en-US</rdf:li></rdf:Bag></dc:language>",
        "</rdf:Description></rdf:RDF></x:xmpmeta>"
    );
    let opened = Document::open(built_document().save().expect("saves")).expect("opens");
    let mut edit = MutableDocument::new(opened);
    edit.set_metadata_fields(&pdf2::MetadataFields {
        title: Some("Catalog title".into()),
        ..Default::default()
    })
    .expect("writes catalog metadata");
    edit.set_page_metadata(0, xmp.as_bytes())
        .expect("writes page metadata");
    let document = Document::open(edit.save_incremental().expect("saves")).expect("opens edited");

    let fields = document
        .page_metadata_fields(0)
        .expect("reads fields")
        .expect("page has metadata");
    assert_eq!(fields.title.as_deref(), Some("Page & Title"));
    assert_eq!(fields.creator.as_deref(), Some("Page Author"));
    assert_eq!(fields.description.as_deref(), Some("Page description"));
    assert_eq!(fields.producer.as_deref(), Some("pdf2-page"));
    assert_eq!(
        fields.creation_date.as_deref(),
        Some("2026-12-29T10:00:00Z")
    );
    assert_eq!(
        fields.modification_date.as_deref(),
        Some("2026-12-29T11:00:00Z")
    );
    let extras = document
        .page_metadata_extras(0)
        .expect("reads extras")
        .expect("page has metadata");
    assert_eq!(extras.keywords, vec!["page-tag", "second"]);
    assert_eq!(extras.language.as_deref(), Some("en-US"));

    assert_eq!(document.page_metadata_fields(1).expect("reads"), None);
    assert_eq!(document.page_metadata_extras(1).expect("reads"), None);

    let catalog = document
        .metadata_fields()
        .expect("reads catalog")
        .expect("catalog has metadata");
    assert_eq!(catalog.title.as_deref(), Some("Catalog title"));
    assert_eq!(catalog.creator, None);
    assert_eq!(
        document.metadata_extras().expect("reads catalog extras"),
        Some(pdf2::MetadataExtras::default())
    );

    let malformed = Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Metadata 42 >>",
    ]))
    .expect("opens");
    assert!(malformed.page_metadata_fields(0).is_err());
    assert!(malformed.page_metadata_extras(0).is_err());
    assert!(malformed.page_metadata_fields(1).is_err());

    let big = "a".repeat((1 << 20) + 1);
    let stream = format!(
        "<< /Type /Metadata /Subtype /XML /Length {} >>\nstream\n{}\nendstream",
        big.len(),
        big
    );
    let oversized = Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Metadata 4 0 R >>",
        stream.as_str(),
    ]))
    .expect("opens");
    let error = oversized
        .page_metadata_fields(0)
        .expect_err("oversized page metadata refused");
    assert!(
        matches!(error, pdf2::Error::Limit { limit, .. } if limit == 1 << 20),
        "{error:?}"
    );
    let error = oversized
        .page_metadata_extras(0)
        .expect_err("oversized page metadata refused");
    assert!(
        matches!(error, pdf2::Error::Limit { limit, .. } if limit == 1 << 20),
        "{error:?}"
    );
}
