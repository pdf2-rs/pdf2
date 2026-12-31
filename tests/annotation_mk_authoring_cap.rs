use pdf2::{Document, Error, MutableDocument, Object, ObjectId, WidgetAppearanceEntries};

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

fn widget_pdf(mk: &str) -> Vec<u8> {
    let annot = format!("<< /Type /Annot /Subtype /Widget /Rect [10 10 80 40] /MK << {mk} >> >>");
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R] >>",
        &annot,
    ])
}

fn extras(count: usize) -> String {
    let mut entries = String::new();
    for index in 0..count {
        entries.push_str(&format!(" /K{index} 1"));
    }
    entries
}

fn entries_with_tp() -> WidgetAppearanceEntries {
    WidgetAppearanceEntries {
        caption_position: Some(2),
        ..WidgetAppearanceEntries::default()
    }
}

fn mk_of(document: &Document) -> pdf2::Dictionary {
    document
        .get_object(ObjectId::new(4, 0))
        .expect("object")
        .as_dict()
        .expect("dict")
        .get(b"MK")
        .and_then(Object::as_dict)
        .cloned()
        .expect("/MK")
}

fn saved(document: MutableDocument) -> Document {
    Document::open(document.save_incremental().expect("saves")).expect("opens")
}

#[test]
fn authoring_rejects_resulting_mk_over_entry_cap() {
    let bytes = widget_pdf(&extras(4096));
    let mut edit = MutableDocument::new(Document::open(bytes).expect("opens"));
    assert!(matches!(
        edit.set_page_annotation_mk_entries(0, 0, Some(&entries_with_tp())),
        Err(Error::TooMany { .. })
    ));

    let document = saved(edit);
    assert!(document.page_annotation_mk_entries(0).is_ok());
    let mk = mk_of(&document);
    assert_eq!(mk.entries().len(), 4096);
    assert!(mk.get(b"TP").is_none());
}

#[test]
fn authoring_rejects_existing_mk_over_entry_cap() {
    let bytes = widget_pdf(&extras(4097));
    let mut edit = MutableDocument::new(Document::open(bytes).expect("opens"));
    assert!(matches!(
        edit.set_page_annotation_mk_entries(0, 0, Some(&entries_with_tp())),
        Err(Error::TooMany { .. })
    ));
    let document = saved(edit);
    let mk = mk_of(&document);
    assert_eq!(mk.entries().len(), 4097);
    assert!(mk.get(b"TP").is_none());
}

#[test]
fn authoring_accepts_resulting_mk_at_entry_cap() {
    let bytes = widget_pdf(&extras(4095));
    let mut edit = MutableDocument::new(Document::open(bytes).expect("opens"));
    edit.set_page_annotation_mk_entries(0, 0, Some(&entries_with_tp()))
        .expect("writes");
    let document = saved(edit);
    let read = document.page_annotation_mk_entries(0).expect("reads");
    assert_eq!(read[0].as_ref().expect("entries").caption_position, Some(2));
    assert_eq!(mk_of(&document).entries().len(), 4096);
}
