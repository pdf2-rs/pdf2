use pdf2::{Document, DocumentBuilder, MutableDocument, Object, Rect};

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

fn stream(content: &str) -> String {
    format!(
        "<< /Length {} >>\nstream\n{content}endstream",
        content.len()
    )
}

fn target_pdf() -> Vec<u8> {
    let green = stream("0 1 0 rg 0 0 100 100 re f\n");
    let red = stream("1 0 0 rg 0 0 110 100 re f\n");
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R 5 0 R] /Count 2 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 4 0 R >>",
        &green,
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 110 100] /Contents 6 0 R >>",
        &red,
    ])
}

fn source_pdf() -> Vec<u8> {
    let blue = stream("0 0 1 rg 10 10 40 40 re f\n");
    let yellow = stream("1 1 0 rg 20 20 30 30 re f\n");
    let magenta = stream("1 0 1 rg 0 0 50 50 re f\n");
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R 5 0 R 7 0 R] /Count 3 /MediaBox [0 0 300 200] >>",
        "<< /Type /Page /Parent 2 0 R /Contents 4 0 R /Annots [9 0 R] /Resources 8 0 R >>",
        &blue,
        "<< /Type /Page /Parent 2 0 R /Contents 6 0 R /Resources 8 0 R >>",
        &yellow,
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 320 200] /Contents 10 0 R /Resources 8 0 R >>",
        "<< /ProcSet [/PDF] >>",
        "<< /Type /Annot /Subtype /Text /Rect [10 10 40 40] /Contents (note) /P 3 0 R >>",
        &magenta,
    ])
}

fn nested_target_pdf() -> Vec<u8> {
    let green = stream("0 1 0 rg 0 0 100 100 re f\n");
    let red = stream("1 0 0 rg 0 0 110 100 re f\n");
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 2 >>",
        "<< /Type /Pages /Parent 2 0 R /Kids [4 0 R 6 0 R] /Count 2 >>",
        "<< /Type /Page /Parent 3 0 R /MediaBox [0 0 100 100] /Contents 5 0 R >>",
        &green,
        "<< /Type /Page /Parent 3 0 R /MediaBox [0 0 110 100] /Contents 7 0 R >>",
        &red,
    ])
}

fn direct_page_pdf() -> Vec<u8> {
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [<< /Type /Page /MediaBox [0 0 100 100] >>] /Count 1 >>",
    ])
}

fn reopened(edit: MutableDocument) -> Document {
    Document::open(edit.save_incremental().expect("saves")).expect("opens")
}

fn media_width(document: &Document, index: usize) -> f64 {
    let page = document.page(index).expect("page");
    document
        .page_boxes(&page)
        .expect("boxes")
        .media_box
        .expect("media box")
        .width()
}

fn content(document: &Document, index: usize) -> String {
    let page = document.page(index).expect("page");
    String::from_utf8_lossy(&document.page_content(&page).expect("content")).into_owned()
}

fn resources_ref(document: &Document, index: usize) -> Option<pdf2::ObjectId> {
    let page = document.page(index).expect("page");
    let id = page.id.expect("indirect page");
    let dict = document
        .get_object(id)
        .expect("object")
        .as_dict()
        .cloned()?;
    dict.get(b"Resources").and_then(Object::as_reference)
}

#[test]
fn import_page_at_inserts_at_a_position_and_appends_at_the_end() {
    let source = Document::open(source_pdf()).expect("source opens");
    let mut edit = MutableDocument::new(Document::open(target_pdf()).expect("target opens"));
    let id = edit
        .import_page_at(1, &source, 1)
        .expect("inserts imported page");
    assert_eq!(id.generation, 0);
    assert_eq!(edit.page_count().expect("count"), 3);
    let document = reopened(edit);
    assert_eq!(media_width(&document, 0), 100.0);
    assert_eq!(media_width(&document, 1), 300.0);
    assert_eq!(media_width(&document, 2), 110.0);
    assert!(content(&document, 0).contains("0 1 0 rg"));
    assert!(content(&document, 1).contains("1 1 0 rg"));
    assert!(content(&document, 2).contains("1 0 0 rg"));

    let mut edit = MutableDocument::new(Document::open(target_pdf()).expect("target opens"));
    edit.import_page_at(2, &source, 2)
        .expect("appends at page count");
    let document = reopened(edit);
    assert_eq!(document.page_count().expect("count"), 3);
    assert_eq!(media_width(&document, 2), 320.0);
    assert!(content(&document, 2).contains("1 0 1 rg"));
}

#[test]
fn import_page_at_refuses_bad_positions_and_pages_atomically() {
    let source = Document::open(source_pdf()).expect("source opens");
    let target_bytes = target_pdf();
    let mut edit = MutableDocument::new(Document::open(target_bytes.clone()).expect("target"));
    let before_next = edit.next_object();
    assert!(edit.import_page_at(3, &source, 0).is_err());
    assert!(edit.import_page_at(0, &source, 9).is_err());
    assert_eq!(edit.page_count().expect("count"), 2);
    assert_eq!(edit.next_object(), before_next);
    assert!(edit.changes().is_empty());
    assert!(
        edit.save_incremental()
            .expect("saves")
            .starts_with(&target_bytes)
    );

    let direct = Document::open(direct_page_pdf()).expect("direct page opens");
    let mut edit = MutableDocument::new(Document::open(target_pdf()).expect("target opens"));
    assert!(edit.import_page_at(0, &direct, 0).is_err());
    assert_eq!(edit.page_count().expect("count"), 2);
    assert!(edit.changes().is_empty());
}

#[test]
fn import_pages_shares_objects_and_refuses_invalid_lists_atomically() {
    let source = Document::open(source_pdf()).expect("source opens");
    let target_bytes = target_pdf();
    let mut edit = MutableDocument::new(Document::open(target_bytes.clone()).expect("target"));
    let before_next = edit.next_object();
    assert!(edit.import_pages(&source, &[0, 0]).is_err());
    assert!(edit.import_pages(&source, &[0, 9]).is_err());
    assert!(edit.import_page(&source, 9).is_err());
    assert_eq!(edit.page_count().expect("count"), 2);
    assert_eq!(edit.next_object(), before_next);
    assert!(edit.changes().is_empty());
    assert!(
        edit.save_incremental()
            .expect("saves")
            .starts_with(&target_bytes)
    );

    let ids = edit
        .import_pages(&source, &[0, 2])
        .expect("imports two pages");
    assert_eq!(ids.len(), 2);
    let document = reopened(edit);
    assert_eq!(document.page_count().expect("count"), 4);
    assert_eq!(media_width(&document, 2), 300.0);
    assert_eq!(media_width(&document, 3), 320.0);
    assert!(content(&document, 2).contains("0 0 1 rg"));
    assert!(content(&document, 3).contains("1 0 1 rg"));
    let annotations = document
        .annotations_on(&document.page(2).expect("page"))
        .expect("annotations");
    assert_eq!(annotations.len(), 1);
    assert_eq!(annotations[0].contents.as_deref(), Some("note"));
    let first_resources = resources_ref(&document, 2);
    assert!(first_resources.is_some());
    assert_eq!(first_resources, resources_ref(&document, 3));

    let mut edit = MutableDocument::new(Document::open(target_pdf()).expect("target"));
    assert!(
        edit.import_pages(&source, &[])
            .expect("empty list")
            .is_empty()
    );
    assert_eq!(edit.page_count().expect("count"), 2);
}

#[test]
fn merge_document_appends_every_page_and_enforces_the_page_limit() {
    let source = Document::open(source_pdf()).expect("source opens");
    let mut edit = MutableDocument::new(Document::open(target_pdf()).expect("target"));
    let ids = edit.merge_document(&source).expect("merges source");
    assert_eq!(ids.len(), 3);
    let document = reopened(edit);
    assert_eq!(document.page_count().expect("count"), 5);
    assert_eq!(media_width(&document, 0), 100.0);
    assert_eq!(media_width(&document, 1), 110.0);
    assert_eq!(media_width(&document, 2), 300.0);
    assert_eq!(media_width(&document, 3), 300.0);
    assert_eq!(media_width(&document, 4), 320.0);
    assert!(content(&document, 4).contains("1 0 1 rg"));

    let target = Document::open(target_pdf()).expect("target");
    target.set_page_limit(2);
    let mut edit = MutableDocument::new(target);
    assert!(edit.import_page(&source, 0).is_err());
    assert!(edit.merge_document(&source).is_err());
    assert_eq!(edit.page_count().expect("count"), 2);
    assert!(edit.changes().is_empty());
}

#[test]
fn import_page_at_updates_nested_page_tree_ancestors() {
    let source = Document::open(source_pdf()).expect("source opens");
    let mut edit = MutableDocument::new(Document::open(nested_target_pdf()).expect("target"));
    edit.import_page_at(1, &source, 0)
        .expect("inserts into nested tree");
    let document = reopened(edit);
    assert_eq!(document.page_count().expect("count"), 3);
    assert_eq!(media_width(&document, 0), 100.0);
    assert_eq!(media_width(&document, 1), 300.0);
    assert_eq!(media_width(&document, 2), 110.0);
    for number in [2_u32, 3_u32] {
        let node = document
            .get_object_by_number(number)
            .expect("node")
            .as_dict()
            .cloned()
            .expect("dictionary");
        assert_eq!(node.get(b"Count"), Some(&Object::Integer(3)));
    }
    let parent = document
        .page(1)
        .expect("page")
        .id
        .and_then(|id| document.get_object(id).ok())
        .and_then(|object| object.as_dict().cloned())
        .and_then(|dict| dict.get(b"Parent").cloned());
    assert!(matches!(parent, Some(Object::Reference(id)) if id.number == 3));
}

#[test]
fn document_builder_imports_and_extracts_pages() {
    let source = Document::open(source_pdf()).expect("source opens");
    let mut builder = DocumentBuilder::new();
    builder.add_page(Rect::new(0.0, 0.0, 50.0, 50.0), b"BT ET");
    let number = builder
        .import_page(&source, 2)
        .expect("imports single page");
    assert!(number > 0);
    let numbers = builder
        .import_pages(&source, &[0, 1])
        .expect("imports page pair");
    assert_eq!(numbers.len(), 2);
    assert_eq!(builder.page_count(), 4);
    let saved = builder.save().expect("saves builder");
    let document = Document::open(saved).expect("builder output opens");
    assert_eq!(document.page_count().expect("count"), 4);
    assert_eq!(media_width(&document, 0), 50.0);
    assert_eq!(media_width(&document, 1), 320.0);
    assert_eq!(media_width(&document, 2), 300.0);
    assert_eq!(media_width(&document, 3), 300.0);
    assert!(content(&document, 1).contains("1 0 1 rg"));
    assert!(content(&document, 2).contains("0 0 1 rg"));
    let annotations = document
        .annotations_on(&document.page(2).expect("page"))
        .expect("annotations");
    assert_eq!(annotations.len(), 1);
    assert_eq!(annotations[0].contents.as_deref(), Some("note"));
    let first_resources = resources_ref(&document, 2);
    assert!(first_resources.is_some());
    assert_eq!(first_resources, resources_ref(&document, 3));

    let extracted = DocumentBuilder::extract_pages(&source, &[2, 0])
        .expect("extracts pages")
        .save()
        .expect("saves extraction");
    let document = Document::open(extracted).expect("extraction opens");
    assert_eq!(document.page_count().expect("count"), 2);
    assert_eq!(media_width(&document, 0), 320.0);
    assert_eq!(media_width(&document, 1), 300.0);
    assert!(content(&document, 0).contains("1 0 1 rg"));
    assert!(content(&document, 1).contains("0 0 1 rg"));
    assert_eq!(
        document
            .annotations_on(&document.page(1).expect("page"))
            .expect("annotations")
            .len(),
        1
    );
}

#[test]
fn document_builder_merges_sources_and_refuses_atomically() {
    let source = Document::open(source_pdf()).expect("source opens");
    let target = Document::open(target_pdf()).expect("target opens");
    let merged = DocumentBuilder::merge_documents(&[&source, &target])
        .expect("merges documents")
        .save()
        .expect("saves merge");
    let document = Document::open(merged).expect("merge opens");
    assert_eq!(document.page_count().expect("count"), 5);
    assert_eq!(media_width(&document, 0), 300.0);
    assert_eq!(media_width(&document, 2), 320.0);
    assert_eq!(media_width(&document, 3), 100.0);
    assert_eq!(media_width(&document, 4), 110.0);

    let mut builder = DocumentBuilder::new();
    builder.add_page(Rect::new(0.0, 0.0, 50.0, 50.0), b"BT ET");
    let before = builder.save().expect("saves");
    let object_count = builder.objects().count();
    assert!(builder.import_pages(&source, &[0, 9]).is_err());
    assert!(builder.import_pages(&source, &[0, 0]).is_err());
    assert!(builder.import_page(&source, 9).is_err());
    assert_eq!(builder.page_count(), 1);
    assert_eq!(builder.objects().count(), object_count);
    assert_eq!(builder.save().expect("saves"), before);
    let direct = Document::open(direct_page_pdf()).expect("direct page opens");
    assert!(builder.import_page(&direct, 0).is_err());
    assert_eq!(builder.page_count(), 1);
    assert!(DocumentBuilder::extract_pages(&source, &[]).is_err());
}

#[test]
fn encrypted_source_pages_extract_decrypted() {
    let mut builder = DocumentBuilder::new();
    builder.add_page(
        Rect::new(0.0, 0.0, 200.0, 100.0),
        b"BT /F1 12 Tf 10 50 Td (secret page) Tj ET",
    );
    builder.encrypt(b"user", b"owner", -4);
    let encrypted = builder.save().expect("encrypted source saves");
    let source = Document::open_with_password(encrypted, b"user").expect("encrypted source opens");
    let extracted = DocumentBuilder::extract_pages(&source, &[0])
        .expect("extracts encrypted page")
        .save()
        .expect("saves extraction");
    let document = Document::open(extracted).expect("plain extraction opens");
    assert!(!document.is_encrypted());
    assert_eq!(document.page_count().expect("count"), 1);
    let page = document.page(0).expect("page");
    assert!(
        document
            .extract_text(&page)
            .expect("text")
            .contains("secret page")
    );
}
