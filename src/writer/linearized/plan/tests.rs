//! Fixtures for catalog and page features without public builder mutators.

use crate::writer::DocumentBuilder;
use crate::{Dictionary, Document, Object, ObjectId, Parser, Rect, Stream, XrefEntry};

pub(super) fn builder(pages: usize) -> DocumentBuilder {
    let mut builder = DocumentBuilder::new();
    for index in 0..pages {
        builder.add_page(
            Rect::new(0.0, 0.0, 200.0, 200.0),
            format!("BT /F1 12 Tf 10 180 Td (Page {index}) Tj ET"),
        );
    }
    builder
}

pub(super) fn private_builder(pages: usize) -> DocumentBuilder {
    let source = Document::open(builder(pages).save().expect("source save")).expect("source open");
    let mut target = DocumentBuilder::new();
    for index in 0..pages {
        target
            .import_page(&source, index)
            .expect("private page import");
    }
    target
}

pub(super) fn catalog_mut(builder: &mut DocumentBuilder) -> &mut Dictionary {
    let catalog = builder.catalog;
    match builder.objects.get_mut(&catalog) {
        Some(Object::Dictionary(dict)) => dict,
        _ => panic!("catalog"),
    }
}

pub(super) fn page_numbers(builder: &DocumentBuilder) -> Vec<u32> {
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

pub(super) fn assert_refusal(builder: &DocumentBuilder, expected: &str) {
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
fn type_only_embedded_file_stream_is_refused_without_references() {
    let mut builder = builder(1);
    let mut dict = Dictionary::new();
    dict.insert("Type", Object::name("EmbeddedFile"));
    builder.add_object(Object::Stream(Stream::new(dict, Vec::new())));
    assert_refusal(
        &builder,
        "linearized output with associated or embedded files requires an embedded-file hint table",
    );
}

#[test]
fn page_reachable_embedded_file_type_is_refused() {
    let mut builder = builder(1);
    let type_name = builder.add_object(Object::name("EmbeddedFile"));
    let mut dict = Dictionary::new();
    dict.insert("Type", Object::reference(ObjectId::new(type_name, 0)));
    let stream = builder.add_object(Object::Stream(Stream::new(dict, Vec::new())));
    let page = page_numbers(&builder)[0];
    match builder.objects.get_mut(&page) {
        Some(Object::Dictionary(page)) => {
            let Some(Object::Dictionary(resources)) = page.get_mut(b"Resources") else {
                panic!("resources");
            };
            let mut xobjects = Dictionary::new();
            xobjects.insert("Im1", Object::reference(ObjectId::new(stream, 0)));
            resources.insert("XObject", Object::Dictionary(xobjects));
        }
        _ => panic!("page"),
    }
    assert_refusal(
        &builder,
        "linearized output with associated or embedded files requires an embedded-file hint table",
    );
}

#[test]
fn page_local_af_only_files_are_refused() {
    let mut builder = builder(1);
    let filespec = builder.add_object(Object::Dictionary(Dictionary::new()));
    let page = page_numbers(&builder)[0];
    match builder.objects.get_mut(&page) {
        Some(Object::Dictionary(dict)) => {
            dict.insert(
                "AF",
                Object::array([Object::reference(ObjectId::new(filespec, 0))]),
            );
        }
        _ => panic!("page"),
    }
    assert_refusal(
        &builder,
        "linearized output with associated or embedded files requires an embedded-file hint table",
    );
}

#[test]
fn annotation_local_ef_streams_are_refused() {
    let mut builder = builder(1);
    let embedded = builder.add_object(Object::Stream(Stream::new(Dictionary::new(), Vec::new())));
    let mut ef = Dictionary::new();
    ef.insert("F", Object::reference(ObjectId::new(embedded, 0)));
    let mut filespec = Dictionary::new();
    filespec.insert("EF", Object::Dictionary(ef));
    let filespec = builder.add_object(Object::Dictionary(filespec));
    let mut annotation = Dictionary::new();
    annotation.insert("Subtype", Object::name("FileAttachment"));
    annotation.insert("FS", Object::reference(ObjectId::new(filespec, 0)));
    let annotation = builder.add_object(Object::Dictionary(annotation));
    let page = page_numbers(&builder)[0];
    match builder.objects.get_mut(&page) {
        Some(Object::Dictionary(dict)) => {
            dict.insert(
                "Annots",
                Object::array([Object::reference(ObjectId::new(annotation, 0))]),
            );
        }
        _ => panic!("page"),
    }
    assert_refusal(
        &builder,
        "linearized output with associated or embedded files requires an embedded-file hint table",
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

pub(super) fn offset(document: &Document, number: u32) -> usize {
    match document.xref().get(&number).expect("xref entry") {
        XrefEntry::InUse { offset, .. } => *offset,
        other => panic!("not in use: {other:?}"),
    }
}

#[test]
fn indirect_open_action_and_destination_stay_in_part_four() {
    let mut builder = private_builder(2);
    let pages = page_numbers(&builder);
    let destination = builder.add_object(Object::array([
        Object::reference(ObjectId::new(pages[1], 0)),
        Object::name("Fit"),
    ]));
    let mut wrapper = Dictionary::new();
    wrapper.insert("D", Object::reference(ObjectId::new(destination, 0)));
    let wrapper = builder.add_object(Object::Dictionary(wrapper));
    let go_to = builder.add_object(Object::name("GoTo"));
    let mut action = Dictionary::new();
    action.insert("S", Object::reference(ObjectId::new(go_to, 0)));
    action.insert("D", Object::reference(ObjectId::new(wrapper, 0)));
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
    let wrapper_id = action
        .get(b"D")
        .and_then(Object::as_reference)
        .expect("indirect destination wrapper");
    let Object::Dictionary(wrapper) = document.get_object(wrapper_id).expect("wrapper") else {
        panic!("destination wrapper");
    };
    let destination_id = wrapper
        .get(b"D")
        .and_then(Object::as_reference)
        .expect("indirect destination");
    let page_tree_id = catalog
        .get(b"Pages")
        .and_then(Object::as_reference)
        .expect("page tree");

    assert!(action_id.number > first.id.number);
    assert!(wrapper_id.number > action_id.number);
    assert!(destination_id.number > wrapper_id.number);
    assert!(destination_id.number < first_page);
    assert!(
        page_tree_id.number < first.id.number,
        "page tree stays in part 9"
    );
    assert!(offset(&document, action_id.number) < offset(&document, wrapper_id.number));
    assert!(offset(&document, wrapper_id.number) < offset(&document, destination_id.number));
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

#[test]
fn cyclic_open_action_references_are_refused() {
    let mut builder = builder(2);
    let action = builder.add_object(Object::Dictionary(Dictionary::new()));
    match builder.objects.get_mut(&action) {
        Some(Object::Dictionary(dict)) => {
            dict.insert("S", Object::name("GoTo"));
            dict.insert("D", Object::reference(ObjectId::new(action, 0)));
        }
        _ => panic!("action"),
    }
    catalog_mut(&mut builder).insert("OpenAction", Object::reference(ObjectId::new(action, 0)));
    assert_refusal(&builder, "a cyclic OpenAction reference chain");
}

#[test]
fn open_action_reference_depth_is_bounded() {
    let mut builder = builder(2);
    let pages = page_numbers(&builder);
    let mut next = builder.add_object(Object::array([
        Object::reference(ObjectId::new(pages[1], 0)),
        Object::name("Fit"),
    ]));
    for _ in 0..40 {
        let mut wrapper = Dictionary::new();
        wrapper.insert("D", Object::reference(ObjectId::new(next, 0)));
        next = builder.add_object(Object::Dictionary(wrapper));
    }
    catalog_mut(&mut builder).insert("OpenAction", Object::reference(ObjectId::new(next, 0)));
    assert_refusal(&builder, "an OpenAction chain exceeding 64 levels");
}

#[test]
fn local_integer_open_action_destinations_are_refused() {
    let mut builder = builder(2);
    catalog_mut(&mut builder).insert(
        "OpenAction",
        Object::array([Object::Integer(1), Object::name("Fit")]),
    );
    assert_refusal(
        &builder,
        "a local OpenAction destination without an indirect page reference",
    );
}

#[test]
fn object_number_exhaustion_is_refused() {
    let mut next = u32::MAX;
    assert!(matches!(
        super::advance(&mut next),
        Err(crate::Error::TooMany {
            what: "object numbers",
            ..
        })
    ));
}
