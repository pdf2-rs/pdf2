//! Annotation `/RC` rich-text reading and authoring (§12.5.2, §12.5.6).

use pdf2::{AnnotationRichText, Document, Error, MAX_RICH_TEXT_BYTES, MutableDocument};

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

fn reopened(edit: MutableDocument) -> Document {
    Document::open(edit.save_incremental().expect("saves")).expect("opens")
}

#[test]
fn rich_text_reads_string_indirect_stream_absent_and_null() {
    let stream = "<p>stream <b>text</b></p>";
    let stream_object = format!(
        "<< /Length {} >>\nstream\n{}\nendstream",
        stream.len(),
        stream
    );
    let document = Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R 5 0 R 6 0 R 7 0 R 8 0 R] >>",
        "<< /Type /Annot /Subtype /Highlight /Rect [10 10 50 30] /RC (<p>direct</p>) >>",
        "<< /Type /Annot /Subtype /Highlight /Rect [10 10 50 30] /RC 9 0 R >>",
        "<< /Type /Annot /Subtype /Text /Rect [10 10 50 30] /RC 10 0 R >>",
        "<< /Type /Annot /Subtype /Highlight /Rect [10 10 50 30] >>",
        "<< /Type /Annot /Subtype /Highlight /Rect [10 10 50 30] /RC null >>",
        "(<p>indirect</p>)",
        stream_object.as_str(),
    ]))
    .expect("opens");
    let rich = document.page_annotation_rich_text(0).expect("reads");
    assert_eq!(
        rich,
        vec![
            Some(AnnotationRichText {
                text: "<p>direct</p>".into(),
                from_stream: false,
            }),
            Some(AnnotationRichText {
                text: "<p>indirect</p>".into(),
                from_stream: false,
            }),
            Some(AnnotationRichText {
                text: stream.into(),
                from_stream: true,
            }),
            None,
            None,
        ]
    );
}

#[test]
fn rich_text_refuses_non_string_and_malformed_streams() {
    let document = Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R] >>",
        "<< /Type /Annot /Subtype /Highlight /Rect [10 10 50 30] /RC 42 >>",
    ]))
    .expect("opens");
    assert!(matches!(
        document.page_annotation_rich_text(0),
        Err(Error::Malformed { .. })
    ));

    let document = Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R] >>",
        "<< /Type /Annot /Subtype /Highlight /Rect [10 10 50 30] /RC /Name >>",
    ]))
    .expect("opens");
    assert!(matches!(
        document.page_annotation_rich_text(0),
        Err(Error::Malformed { .. })
    ));

    let document = Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R] >>",
        "<< /Type /Annot /Subtype /Highlight /Rect [10 10 50 30] /RC 5 0 R >>",
        "<< /Length 4 /Filter /FlateDecode >>\nstream\nxxxx\nendstream",
    ]))
    .expect("opens");
    assert!(document.page_annotation_rich_text(0).is_err());
}

#[test]
fn rich_text_refuses_oversized_strings_and_streams() {
    let over_text = "a".repeat(MAX_RICH_TEXT_BYTES + 1);
    let string_pdf = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R] >>",
        &format!("<< /Type /Annot /Subtype /Highlight /Rect [10 10 50 30] /RC ({over_text}) >>"),
    ]);
    let document = Document::open(string_pdf).expect("opens");
    assert!(matches!(
        document.page_annotation_rich_text(0),
        Err(Error::TooMany {
            limit: MAX_RICH_TEXT_BYTES,
            ..
        })
    ));

    let stream_text = "b".repeat(MAX_RICH_TEXT_BYTES + 1);
    let stream_pdf = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R] >>",
        "<< /Type /Annot /Subtype /Highlight /Rect [10 10 50 30] /RC 5 0 R >>",
        &format!(
            "<< /Length {} >>\nstream\n{}\nendstream",
            stream_text.len(),
            stream_text
        ),
    ]);
    let document = Document::open(stream_pdf).expect("opens");
    assert!(matches!(
        document.page_annotation_rich_text(0),
        Err(Error::TooMany {
            limit: MAX_RICH_TEXT_BYTES,
            ..
        })
    ));

    let decode_cap = MAX_RICH_TEXT_BYTES * 2 + 3;
    let long = "c".repeat(decode_cap);
    let decode_pdf = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R] >>",
        "<< /Type /Annot /Subtype /Highlight /Rect [10 10 50 30] /RC 5 0 R >>",
        &format!("<< /Length {} >>\nstream\n{}\nendstream", long.len(), long),
    ]);
    let document = Document::open(decode_pdf).expect("opens");
    assert!(matches!(
        document.page_annotation_rich_text(0),
        Err(Error::Limit { limit, .. }) if limit == MAX_RICH_TEXT_BYTES * 2 + 2
    ));
}

#[test]
fn rich_text_authoring_round_trips_clears_and_preserves_keys() {
    let base = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R] >>",
        "<< /Type /Annot /Subtype /Highlight /Rect [10 10 50 30] /Contents (keep) /T (Reviewer) >>",
    ]);
    let document = Document::open(base.clone()).expect("opens");
    assert_eq!(
        document.page_annotation_rich_text(0).expect("reads"),
        vec![None]
    );

    let rich_text = "<p>Hi <span style=\"color:#ff0000\">there</span> — é</p>";
    let mut edit = MutableDocument::new(Document::open(base.clone()).expect("opens"));
    edit.set_page_annotation_rich_text(0, 0, Some(rich_text))
        .expect("sets");
    let document = reopened(edit);
    assert_eq!(
        document.page_annotation_rich_text(0).expect("reads"),
        vec![Some(AnnotationRichText {
            text: rich_text.into(),
            from_stream: false,
        })]
    );
    let details = document.page_annotation_details(0).expect("details");
    assert_eq!(details[0].contents.as_deref(), Some("keep"));
    assert_eq!(details[0].title.as_deref(), Some("Reviewer"));

    let mut edit = MutableDocument::new(document);
    edit.set_page_annotation_rich_text(0, 0, None)
        .expect("clears");
    let document = reopened(edit);
    assert_eq!(
        document.page_annotation_rich_text(0).expect("reads"),
        vec![None]
    );
    let details = document.page_annotation_details(0).expect("details");
    assert_eq!(details[0].contents.as_deref(), Some("keep"));
    assert_eq!(details[0].title.as_deref(), Some("Reviewer"));
}

#[test]
fn rich_text_authoring_refuses_invalid_targets_and_text_atomically() {
    let base = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R] >>",
        "<< /Type /Annot /Subtype /Highlight /Rect [10 10 50 30] >>",
    ]);
    let long = "x".repeat(MAX_RICH_TEXT_BYTES + 1);
    let mut edit = MutableDocument::new(Document::open(base.clone()).expect("opens"));
    let before = edit.save_incremental().expect("saves");
    assert!(
        edit.set_page_annotation_rich_text(0, 0, Some(&long))
            .is_err()
    );
    assert!(
        edit.set_page_annotation_rich_text(0, 3, Some("<p>x</p>"))
            .is_err()
    );
    assert!(
        edit.set_page_annotation_rich_text(4, 0, Some("<p>x</p>"))
            .is_err()
    );
    assert!(edit.set_page_annotation_rich_text(4, 0, None).is_err());
    assert_eq!(
        edit.save_incremental().expect("saves"),
        before,
        "refusals leave the document unchanged"
    );

    let mut edit = MutableDocument::new(Document::open(base.clone()).expect("opens"));
    edit.set_page_annotation_rich_text(0, 0, Some("<p>x</p>"))
        .expect("sets");
    let set = edit.save_incremental().expect("saves");
    assert!(
        edit.set_page_annotation_rich_text(0, 3, Some("<p>y</p>"))
            .is_err()
    );
    assert!(
        edit.set_page_annotation_rich_text(4, 0, Some("<p>y</p>"))
            .is_err()
    );
    assert_eq!(edit.save_incremental().expect("saves"), set);
}
