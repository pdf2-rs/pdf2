//! FreeText `/LE` callout line endings read and authored (§12.5.6.6 Table 174).

use pdf2::{Document, LineEndings, MutableDocument};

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

fn with_annotations() -> Vec<u8> {
    build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Annots [4 0 R 5 0 R 6 0 R 7 0 R 8 0 R] >>".into(),
        "<< /Type /Annot /Subtype /FreeText /Rect [10 10 120 50] /Contents (keep) /DA (/Helv 12 Tf 0 g) /Q 1 /IT /FreeTextCallout /CL [10 10 60 70] /LE [/OpenArrow /ClosedArrow] /C [1 0 0] >>".into(),
        "<< /Type /Annot /Subtype /Square /Rect [150 10 220 80] /LE [/Slash /None] >>".into(),
        "<< /Type /Annot /Subtype /FreeText /Rect [10 60 120 100] >>".into(),
        "<< /Type /Annot /Subtype /FreeText /Rect [130 60 220 100] /LE null >>".into(),
        "<< /Type /Annot /Subtype /FreeText /Rect [10 120 120 160] /LE 9 0 R >>".into(),
        "[ /Square 10 0 R ]".into(),
        "/Diamond".into(),
    ])
}

fn malformed(le: &str) -> Vec<u8> {
    build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R] >>".into(),
        format!("<< /Type /Annot /Subtype /FreeText /Rect [10 10 100 50] {le} >>"),
    ])
}

fn endings(start: &str, end: &str) -> LineEndings {
    LineEndings {
        start: start.into(),
        end: end.into(),
    }
}

#[test]
fn reads_pairs_absent_null_and_indirect_in_free_text_order() {
    let doc = Document::open(with_annotations()).expect("opens");
    let items = doc.free_text_annotations(0).expect("free text");
    assert_eq!(items.len(), 4);
    assert_eq!(
        doc.free_text_callout_endings(0).expect("ends"),
        vec![
            endings("OpenArrow", "ClosedArrow"),
            endings("None", "None"),
            endings("None", "None"),
            endings("Square", "Diamond"),
        ]
    );
}

#[test]
fn malformed_callout_endings_are_refused() {
    for le in [
        "/LE /None",
        "/LE [/None]",
        "/LE [/None /None /None]",
        "/LE [/Arrow /None]",
        "/LE [/None 1]",
    ] {
        let doc = Document::open(malformed(le)).expect("opens");
        assert!(
            doc.free_text_callout_endings(0).is_err(),
            "{le} must be refused"
        );
    }
}

#[test]
fn author_clear_round_trip_preserves_other_keys() {
    let base = with_annotations();
    let mut edit = MutableDocument::new(Document::open(base.clone()).expect("opens"));
    let updated = endings("ClosedArrow", "Circle");
    edit.set_free_text_callout_line_endings(0, 0, &updated)
        .expect("sets");
    let saved = edit.save_incremental().expect("save");
    let reopened = Document::open(&saved[..]).expect("reopen");
    assert_eq!(
        reopened.free_text_callout_endings(0).expect("ends")[0],
        updated
    );
    let items = reopened.free_text_annotations(0).expect("free text");
    assert_eq!(items[0].contents.as_deref(), Some("keep"));
    assert_eq!(
        items[0].default_appearance.as_deref(),
        Some("/Helv 12 Tf 0 g")
    );
    assert_eq!(items[0].quadding, 1);
    assert_eq!(items[0].intent.as_deref(), Some("FreeTextCallout"));
    assert_eq!(items[0].callout, vec![(10.0, 10.0), (60.0, 70.0)]);
    assert_eq!(
        reopened.page_annotation_line_endings(0).expect("all ends"),
        vec![
            Some(updated.clone()),
            Some(endings("Slash", "None")),
            None,
            None,
            Some(endings("Square", "Diamond")),
        ]
    );

    let mut clear = MutableDocument::new(Document::open(&saved[..]).expect("reopen"));
    clear
        .clear_free_text_callout_line_endings(0, 0)
        .expect("clears");
    let saved = clear.save_incremental().expect("save clear");
    let reopened = Document::open(&saved[..]).expect("reopen");
    assert_eq!(
        reopened.free_text_callout_endings(0).expect("ends")[0],
        endings("None", "None")
    );
    let items = reopened.free_text_annotations(0).expect("free text");
    assert_eq!(items[0].contents.as_deref(), Some("keep"));
    assert_eq!(items[0].intent.as_deref(), Some("FreeTextCallout"));
    assert_eq!(items[0].callout, vec![(10.0, 10.0), (60.0, 70.0)]);
}

#[test]
fn authoring_a_direct_free_text_annotation_works() {
    let base = build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [<< /Type /Annot /Subtype /FreeText /Rect [10 10 100 50] /Contents (direct) >>] >>".into(),
    ]);
    let mut edit = MutableDocument::new(Document::open(base).expect("opens"));
    let updated = endings("ROpenArrow", "RClosedArrow");
    edit.set_free_text_callout_line_endings(0, 0, &updated)
        .expect("sets direct");
    let saved = edit.save_incremental().expect("save");
    let reopened = Document::open(&saved[..]).expect("reopen");
    assert_eq!(
        reopened.free_text_callout_endings(0).expect("ends"),
        vec![updated]
    );
    let items = reopened.free_text_annotations(0).expect("free text");
    assert_eq!(items[0].contents.as_deref(), Some("direct"));
}

#[test]
fn refusals_are_atomic() {
    let base = with_annotations();
    let mut edit = MutableDocument::new(Document::open(base).expect("opens"));
    let before = edit.save_incremental().expect("saves");
    assert!(
        edit.set_free_text_callout_line_endings(0, 0, &endings("Arrow", "None"))
            .is_err()
    );
    assert!(
        edit.set_free_text_callout_line_endings(0, 1, &endings("None", "None"))
            .is_err()
    );
    assert!(
        edit.set_free_text_callout_line_endings(0, 9, &endings("None", "None"))
            .is_err()
    );
    assert!(
        edit.set_free_text_callout_line_endings(4, 0, &endings("None", "None"))
            .is_err()
    );
    assert!(edit.clear_free_text_callout_line_endings(0, 1).is_err());
    assert!(edit.clear_free_text_callout_line_endings(0, 9).is_err());
    assert!(edit.clear_free_text_callout_line_endings(4, 0).is_err());
    assert_eq!(edit.save_incremental().expect("saves again"), before);
}
