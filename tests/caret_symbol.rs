//! Caret annotation `/Sy` symbol reading and authoring (§12.5.6.5, Table 176).

use pdf2::{CARET_SYMBOLS, Document, MutableDocument, Object, ObjectId, Rect};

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

fn plain() -> Vec<u8> {
    build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] >>".into(),
    ])
}

fn read_pdf(annots: &[&str], extra: &[&str]) -> Vec<u8> {
    let mut objects = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Annots [{}] >>",
            annots
                .iter()
                .enumerate()
                .map(|(index, _)| format!("{} 0 R", index + 4))
                .collect::<Vec<_>>()
                .join(" ")
        ),
    ];
    objects.extend(annots.iter().map(|body| (*body).to_string()));
    objects.extend(extra.iter().map(|body| (*body).to_string()));
    build_pdf(&objects)
}

fn reopened(edit: MutableDocument) -> Document {
    Document::open(edit.save_incremental().expect("saves")).expect("opens")
}

#[test]
fn caret_symbols_read_p_none_absent_null_and_indirect() {
    let pdf = read_pdf(
        &[
            "<< /Type /Annot /Subtype /Caret /Rect [10 10 20 20] /Sy /P >>",
            "<< /Type /Annot /Subtype /Caret /Rect [30 10 40 20] /Sy /None >>",
            "<< /Type /Annot /Subtype /Caret /Rect [50 10 60 20] >>",
            "<< /Type /Annot /Subtype /Caret /Rect [70 10 80 20] /Sy null >>",
            "<< /Type /Annot /Subtype /Caret /Rect [90 10 100 20] /Sy 10 0 R >>",
            "<< /Type /Annot /Subtype /Square /Rect [110 10 120 20] /Sy /P >>",
        ],
        &["/P"],
    );
    let doc = Document::open(pdf).expect("opens");
    let carets = doc.page_caret_annotations(0).expect("carets");
    assert_eq!(carets.len(), 5);
    assert_eq!(
        carets
            .iter()
            .map(|caret| caret.symbol.as_deref())
            .collect::<Vec<_>>(),
        vec![Some("P"), Some("None"), None, None, Some("P")]
    );
    assert_eq!(carets[0].id, Some(ObjectId::new(4, 0)));
    assert_eq!(carets[0].rect, Rect::new(10.0, 10.0, 20.0, 20.0));
    assert_eq!(CARET_SYMBOLS, ["P", "None"]);
}

#[test]
fn malformed_caret_symbols_are_refused() {
    for entry in ["/Sy /Paragraph", "/Sy (P)", "/Sy 1", "/Sy [/P]"] {
        let pdf = read_pdf(
            &[&format!(
                "<< /Type /Annot /Subtype /Caret /Rect [10 10 20 20] {entry} >>"
            )],
            &[],
        );
        let doc = Document::open(pdf).expect("opens");
        assert!(
            doc.page_caret_annotations(0).is_err(),
            "{entry} should be refused"
        );
    }
}

fn annotated_caret_pdf() -> Vec<u8> {
    build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Annots [4 0 R 5 0 R] >>".into(),
        "<< /Type /Annot /Subtype /Caret /Rect [10 10 40 40] /Contents (caret here) /RD [1 2 3 4] /Custom (keep) >>".into(),
        "<< /Type /Annot /Subtype /Square /Rect [50 10 80 40] >>".into(),
    ])
}

#[test]
fn caret_symbol_authors_round_trip_and_preserves_other_keys() {
    let mut edit = MutableDocument::new(Document::open(annotated_caret_pdf()).expect("opens"));
    let id = edit.base().page_caret_annotations(0).expect("carets")[0]
        .id
        .expect("indirect");
    let original = edit
        .get_object(id)
        .expect("object")
        .as_dict()
        .cloned()
        .expect("dict");
    let contents = original.get(b"Contents").cloned();
    let rect_diff = original.get(b"RD").cloned();
    let custom = original.get(b"Custom").cloned();

    for symbol in [Some("P"), Some("None")] {
        edit.set_page_annotation_caret_symbol(0, 0, symbol)
            .expect("set symbol");
        let reopened = reopened(edit);
        let carets = reopened.page_caret_annotations(0).expect("carets");
        assert_eq!(carets.len(), 1);
        assert_eq!(carets[0].symbol.as_deref(), symbol);
        let updated = reopened
            .get_object(id)
            .expect("object")
            .as_dict()
            .cloned()
            .expect("dict");
        assert_eq!(updated.get(b"Contents"), contents.as_ref());
        assert_eq!(updated.get(b"RD"), rect_diff.as_ref());
        assert_eq!(updated.get(b"Custom"), custom.as_ref());
        edit = MutableDocument::new(reopened);
    }

    edit.set_page_annotation_caret_symbol(0, 0, None)
        .expect("clear symbol");
    let reopened = reopened(edit);
    let carets = reopened.page_caret_annotations(0).expect("carets");
    assert_eq!(carets[0].symbol, None);
    let updated = reopened
        .get_object(id)
        .expect("object")
        .as_dict()
        .cloned()
        .expect("dict");
    assert!(updated.get(b"Sy").is_none());
    assert_eq!(updated.get(b"Contents"), contents.as_ref());
    assert_eq!(updated.get(b"RD"), rect_diff.as_ref());
    assert_eq!(updated.get(b"Custom"), custom.as_ref());
}

#[test]
fn added_caret_annotation_accepts_and_clears_symbol() {
    let mut edit = MutableDocument::new(Document::open(plain()).expect("opens"));
    let id = edit
        .add_caret_annotation(
            0,
            Rect::new(20.0, 30.0, 40.0, 50.0),
            [0.0, 0.0, 1.0],
            Some("caret here"),
        )
        .expect("caret");
    edit.set_page_annotation_caret_symbol(0, 0, Some("P"))
        .expect("symbol");
    let reopened = reopened(edit);
    let carets = reopened.page_caret_annotations(0).expect("carets");
    assert_eq!(carets.len(), 1);
    assert_eq!(carets[0].id, Some(id));
    assert_eq!(carets[0].symbol.as_deref(), Some("P"));
    let Object::Dictionary(dict) = reopened.get_object(id).expect("object") else {
        panic!("caret dict");
    };
    assert_eq!(dict.get(b"Sy"), Some(&Object::name("P")));
    assert!(dict.get(b"Contents").is_some());
    assert!(dict.get(b"AP").is_some());
}

#[test]
fn caret_symbol_refusals_are_atomic() {
    let mut edit = MutableDocument::new(Document::open(annotated_caret_pdf()).expect("opens"));
    let caret = edit.base().page_caret_annotations(0).expect("carets")[0]
        .id
        .expect("indirect");
    let before = edit
        .get_object(caret)
        .expect("object")
        .as_dict()
        .cloned()
        .expect("dict");

    assert!(
        edit.set_page_annotation_caret_symbol(0, 0, Some("Paragraph"))
            .is_err()
    );
    assert!(
        edit.set_page_annotation_caret_symbol(0, 0, Some(""))
            .is_err()
    );
    assert!(
        edit.set_page_annotation_caret_symbol(0, 1, Some("P"))
            .is_err()
    );
    assert!(
        edit.set_page_annotation_caret_symbol(0, 9, Some("P"))
            .is_err()
    );
    assert!(
        edit.set_page_annotation_caret_symbol(1, 0, Some("P"))
            .is_err()
    );
    assert!(edit.changes().is_empty(), "refusals left no changes");
    let after = edit
        .get_object(caret)
        .expect("object")
        .as_dict()
        .cloned()
        .expect("dict");
    assert_eq!(after, before);
}
