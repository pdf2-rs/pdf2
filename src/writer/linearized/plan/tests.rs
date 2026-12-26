//! Fixtures for catalog and page features without public builder mutators.

use crate::writer::DocumentBuilder;
use crate::{Dictionary, Document, Object, ObjectId, Parser, Rect, Stream, XrefEntry};

fn builder(pages: usize) -> DocumentBuilder {
    let mut builder = DocumentBuilder::new();
    for index in 0..pages {
        builder.add_page(
            Rect::new(0.0, 0.0, 200.0, 200.0),
            format!("BT /F1 12 Tf 10 180 Td (Page {index}) Tj ET"),
        );
    }
    builder
}

fn catalog_mut(builder: &mut DocumentBuilder) -> &mut Dictionary {
    let catalog = builder.catalog;
    match builder.objects.get_mut(&catalog) {
        Some(Object::Dictionary(dict)) => dict,
        _ => panic!("catalog"),
    }
}

fn page_numbers(builder: &DocumentBuilder) -> Vec<u32> {
    let Some(Object::Dictionary(root)) = builder.objects.get(&builder.pages) else {
        panic!("page tree");
    };
    let Some(Object::Array(kids)) = root.get(b"Kids") else {
        panic!("kids");
    };
    kids.iter()
        .map(|kid| kid.as_reference().expect("page reference").number)
        .collect()
}

fn assert_refusal(builder: &DocumentBuilder, expected: &str) {
    match builder.save_linearized() {
        Err(crate::Error::Unsupported { what }) => assert_eq!(what, expected),
        other => panic!("expected refusal, got {other:?}"),
    }
}

fn set_names_entry(builder: &mut DocumentBuilder, key: &str, indirect: bool) {
    let mut names = Dictionary::new();
    names.insert(key, Object::Dictionary(Dictionary::new()));
    let value = if indirect {
        let number = builder.add_object(Object::Dictionary(names));
        Object::reference(ObjectId::new(number, 0))
    } else {
        Object::Dictionary(names)
    };
    catalog_mut(builder).insert("Names", value);
}

#[test]
fn article_threads_require_their_hint_table() {
    let mut builder = builder(1);
    let thread = builder.add_object(Object::Dictionary(Dictionary::new()));
    catalog_mut(&mut builder).insert(
        "Threads",
        Object::array([Object::reference(ObjectId::new(thread, 0))]),
    );
    assert_refusal(
        &builder,
        "linearized output with article threads requires a thread hint table",
    );
}

#[test]
fn interactive_forms_require_their_hint_table() {
    let mut builder = builder(1);
    catalog_mut(&mut builder).insert("AcroForm", Object::Dictionary(Dictionary::new()));
    assert_refusal(
        &builder,
        "linearized output with an interactive form requires a form hint table",
    );
}

#[test]
fn thumbnails_require_their_hint_table() {
    let mut builder = builder(1);
    let thumb = builder.add_object(Object::Stream(Stream::new(Dictionary::new(), Vec::new())));
    let page = page_numbers(&builder)[0];
    match builder.objects.get_mut(&page) {
        Some(Object::Dictionary(dict)) => {
            dict.insert("Thumb", Object::reference(ObjectId::new(thumb, 0)));
        }
        _ => panic!("page"),
    }
    assert_refusal(
        &builder,
        "linearized output with thumbnails requires a thumbnail hint table",
    );
}

#[test]
fn logical_structures_require_their_hint_table() {
    let mut builder = builder(1);
    catalog_mut(&mut builder).insert("StructTreeRoot", Object::Dictionary(Dictionary::new()));
    assert_refusal(
        &builder,
        "linearized output with a logical structure hierarchy requires a structure hint table",
    );
}

#[test]
fn indirect_renditions_name_trees_require_their_hint_table() {
    let mut builder = builder(1);
    set_names_entry(&mut builder, "Renditions", true);
    assert_refusal(
        &builder,
        "linearized output with renditions requires a renditions hint table",
    );
}

#[test]
fn embedded_files_require_their_hint_table() {
    let mut builder = builder(1);
    set_names_entry(&mut builder, "EmbeddedFiles", false);
    assert_refusal(
        &builder,
        "linearized output with embedded files requires an embedded-file hint table",
    );
}

#[test]
fn legacy_and_indirect_named_destinations_are_refused_before_ownership() {
    let mut legacy = builder(1);
    catalog_mut(&mut legacy).insert("Dests", Object::Dictionary(Dictionary::new()));
    assert_refusal(
        &legacy,
        "linearized output with named destinations requires a named-destination hint table",
    );

    let mut indirect = builder(1);
    set_names_entry(&mut indirect, "Dests", true);
    assert_refusal(
        &indirect,
        "linearized output with named destinations requires a named-destination hint table",
    );
}

fn offset(document: &Document, number: u32) -> usize {
    match document.xref().get(&number).expect("xref entry") {
        XrefEntry::InUse { offset, .. } => *offset,
        other => panic!("not in use: {other:?}"),
    }
}

#[test]
fn indirect_open_action_and_destination_stay_in_part_four() {
    let mut builder = builder(2);
    let pages = page_numbers(&builder);
    let destination = builder.add_object(Object::array([
        Object::reference(ObjectId::new(pages[1], 0)),
        Object::name("Fit"),
    ]));
    let mut action = Dictionary::new();
    action.insert("S", Object::name("GoTo"));
    action.insert("D", Object::reference(ObjectId::new(destination, 0)));
    let action = builder.add_object(Object::Dictionary(action));
    catalog_mut(&mut builder).insert("OpenAction", Object::reference(ObjectId::new(action, 0)));

    let bytes = builder.save_linearized().expect("linearized save");
    let document = Document::open(bytes.clone()).expect("open");
    let first_offset = document
        .xref()
        .values()
        .filter_map(|entry| match entry {
            XrefEntry::InUse { offset, .. } => Some(*offset),
            _ => None,
        })
        .min()
        .expect("first object");
    let mut parser = Parser::new(&bytes[first_offset..]);
    let first = parser.parse_indirect_object().expect("linearization dict");
    let Object::Dictionary(linearization) = first.object else {
        panic!("linearization dictionary");
    };
    assert_eq!(
        linearization.get(b"P").and_then(Object::as_integer),
        Some(1)
    );
    let first_page = linearization
        .get(b"O")
        .and_then(Object::as_integer)
        .expect("/O") as u32;
    let Some(Object::Array(hint)) = linearization.get(b"H") else {
        panic!("/H");
    };
    let hint_offset = hint[0].as_integer().expect("hint offset") as usize;
    let document_pages = document.pages().expect("pages");
    assert_eq!(first_page, document_pages[1].id.expect("page id").number);

    let root = document
        .trailer()
        .get(b"Root")
        .and_then(Object::as_reference)
        .expect("root");
    let Object::Dictionary(catalog) = document.get_object(root).expect("catalog") else {
        panic!("catalog dictionary");
    };
    let action_id = catalog
        .get(b"OpenAction")
        .and_then(Object::as_reference)
        .expect("indirect OpenAction");
    let Object::Dictionary(action) = document.get_object(action_id).expect("action") else {
        panic!("action dictionary");
    };
    let destination_id = action
        .get(b"D")
        .and_then(Object::as_reference)
        .expect("indirect destination");
    let page_tree_id = catalog
        .get(b"Pages")
        .and_then(Object::as_reference)
        .expect("page tree");

    assert!(action_id.number > first.id.number);
    assert!(destination_id.number > action_id.number);
    assert!(destination_id.number < first_page);
    assert!(
        page_tree_id.number < first.id.number,
        "page tree stays in part 9"
    );
    assert!(offset(&document, action_id.number) < offset(&document, destination_id.number));
    assert!(offset(&document, destination_id.number) < hint_offset);
    assert!(hint_offset < offset(&document, first_page));
    assert!(
        bytes[offset(&document, action_id.number)..]
            .starts_with(format!("{} 0 obj\n", action_id.number).as_bytes())
    );
    assert_eq!(
        document
            .extract_text(&document_pages[1])
            .expect("selected text"),
        "Page 1"
    );
}
