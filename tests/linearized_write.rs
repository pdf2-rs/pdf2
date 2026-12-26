//! Byte-level and round-trip tests for Annex F writer output.

#[path = "linearized_write/hints.rs"]
mod hints;

use std::collections::BTreeSet;

use pdf2::parser::IndirectObject;
use pdf2::{Dictionary, Document, DocumentBuilder, Error, Object, Parser, Rect, XrefEntry};

struct Info {
    dict: Dictionary,
    first_offset: usize,
    first_consumed: usize,
    first_xref: usize,
    main_xref: usize,
    hint_offset: usize,
    hint_length: usize,
    hint_number: u32,
    lin_number: u32,
}

fn shared_two_page() -> DocumentBuilder {
    let mut builder = Document::new();
    builder.add_page(
        Rect::new(0.0, 0.0, 200.0, 200.0),
        "BT /F1 12 Tf 10 180 Td (First linearized page) Tj ET",
    );
    builder.add_page(
        Rect::new(0.0, 0.0, 300.0, 300.0),
        "BT /F1 14 Tf 10 280 Td (Second linearized page) Tj ET",
    );
    builder
}

fn private_two_page() -> DocumentBuilder {
    let source =
        Document::open(shared_two_page().save().expect("source save")).expect("source open");
    let mut builder = Document::new();
    builder.import_page(&source, 0).expect("first private page");
    builder
        .import_page(&source, 1)
        .expect("second private page");
    builder
}

fn find(bytes: &[u8], needle: &[u8]) -> Option<usize> {
    bytes
        .windows(needle.len())
        .position(|window| window == needle)
}

fn line_offsets(bytes: &[u8], line: &[u8]) -> Vec<usize> {
    bytes
        .windows(line.len())
        .enumerate()
        .filter(|(index, window)| *window == line && (*index == 0 || bytes[*index - 1] == b'\n'))
        .map(|(index, _)| index)
        .collect()
}

fn startxref(bytes: &[u8]) -> usize {
    let at = *line_offsets(bytes, b"startxref\n")
        .last()
        .expect("final startxref");
    let rest = &bytes[at + b"startxref\n".len()..];
    let end = rest
        .iter()
        .position(|byte| !byte.is_ascii_digit())
        .unwrap_or(rest.len());
    std::str::from_utf8(&rest[..end])
        .expect("ascii offset")
        .parse()
        .expect("integer offset")
}

fn parse_at(bytes: &[u8], offset: usize) -> (IndirectObject, usize) {
    let mut parser = Parser::new(&bytes[offset..]);
    let object = parser.parse_indirect_object().expect("indirect object");
    let consumed = parser.position();
    (object, consumed)
}

fn offset(document: &Document, number: u32) -> usize {
    match document.xref().get(&number).expect("xref entry") {
        XrefEntry::InUse { offset, .. } => *offset,
        other => panic!("object {number} is not in use: {other:?}"),
    }
}

fn integer(dict: &Dictionary, key: &[u8]) -> i64 {
    dict.get(key)
        .and_then(Object::as_integer)
        .unwrap_or_else(|| panic!("missing integer /{key:?}"))
}

fn trailer(bytes: &[u8], xref: usize) -> Dictionary {
    let at = xref + find(&bytes[xref..], b"trailer\n").expect("trailer") + b"trailer\n".len();
    let mut parser = Parser::new(&bytes[at..]);
    match parser.parse_object().expect("trailer dictionary") {
        Object::Dictionary(dict) => dict,
        other => panic!("trailer is {other:?}"),
    }
}

fn info(bytes: &[u8], document: &Document) -> Info {
    let first_offset = document
        .xref()
        .values()
        .filter_map(|entry| match entry {
            XrefEntry::InUse { offset, .. } => Some(*offset),
            _ => None,
        })
        .min()
        .expect("first object");
    let (first, first_consumed) = parse_at(bytes, first_offset);
    let Object::Dictionary(dict) = first.object else {
        panic!("first object is not a dictionary");
    };
    let Object::Array(hint) = dict.get(b"H").expect("/H") else {
        panic!("/H is not an array");
    };
    let hint_offset = hint[0].as_integer().expect("hint offset") as usize;
    let hint_length = hint[1].as_integer().expect("hint length") as usize;
    let (hint, _) = parse_at(bytes, hint_offset);
    let sections = line_offsets(bytes, b"xref\n");
    assert_eq!(sections.len(), 2, "exactly two classic xref sections");
    let first_xref = startxref(bytes);
    assert!(sections.contains(&first_xref));
    let main_xref = sections
        .into_iter()
        .find(|section| *section != first_xref)
        .expect("main xref");
    Info {
        dict,
        first_offset,
        first_consumed,
        first_xref,
        main_xref,
        hint_offset,
        hint_length,
        hint_number: hint.id.number,
        lin_number: first.id.number,
    }
}

fn object_length(bytes: &[u8], document: &Document, number: u32, main_xref: usize) -> usize {
    let at = offset(document, number);
    let events: BTreeSet<usize> = document
        .xref()
        .values()
        .filter_map(|entry| match entry {
            XrefEntry::InUse { offset, .. } => Some(*offset),
            _ => None,
        })
        .chain(line_offsets(bytes, b"xref\n"))
        .chain([main_xref])
        .collect();
    let next = events.range(at + 1..).next().expect("next object or xref");
    next - at
}

fn physical_numbers(bytes: &[u8], document: &Document) -> Vec<u32> {
    let mut objects: Vec<(usize, u32)> = document
        .xref()
        .iter()
        .filter_map(|(number, entry)| match entry {
            XrefEntry::InUse { offset, .. } => Some((*offset, *number)),
            _ => None,
        })
        .collect();
    objects.sort_unstable();
    objects
        .into_iter()
        .map(|(at, expected)| {
            let (object, _) = parse_at(bytes, at);
            assert_eq!(object.id.number, expected);
            expected
        })
        .collect()
}

fn page_font(document: &Document, page: &pdf2::Page) -> u32 {
    let Object::Dictionary(dict) = document
        .get_object(page.id.expect("page id"))
        .expect("page")
    else {
        panic!("page is not a dictionary");
    };
    let Some(Object::Dictionary(resources)) = dict.get(b"Resources") else {
        panic!("no resources");
    };
    let Some(Object::Dictionary(fonts)) = resources.get(b"Font") else {
        panic!("no fonts");
    };
    fonts
        .get(b"F1")
        .and_then(Object::as_reference)
        .expect("shared font reference")
        .number
}

fn assert_direct(object: &Object) {
    match object {
        Object::Reference(_) | Object::Stream(_) => panic!("indirect linearization value"),
        Object::Array(items) => items.iter().for_each(assert_direct),
        Object::Dictionary(dict) => dict.iter().for_each(|(_, value)| assert_direct(value)),
        _ => {}
    }
}

#[test]
fn minimal_linearized_document_round_trips() {
    let mut builder = Document::new();
    builder.add_page(
        Rect::new(0.0, 0.0, 200.0, 200.0),
        "BT /F1 12 Tf 10 180 Td (Linearized text) Tj ET",
    );
    let plain = builder.save().expect("plain save");
    let bytes = builder.save_linearized().expect("linearized save");
    assert_eq!(builder.save().expect("plain save again"), plain);
    assert!(bytes.starts_with(b"%PDF-2.0\n"));
    let document = Document::open(bytes.clone()).expect("reopen");
    assert!(!document.repaired());
    assert_eq!(document.page_count().expect("pages"), 1);
    let page = document.page(0).expect("page");
    assert_eq!(
        document.extract_text(&page).expect("text"),
        "Linearized text"
    );
    assert!(document.has_metadata().expect("metadata"));
    let info = info(&bytes, &document);
    let decoded = hints::verify(&bytes, &document, &info);
    assert_eq!(decoded.groups.len(), 1);
    assert_eq!(decoded.groups[0].objects, 3, "page + content + font span");
    assert!(decoded.pages[0].shared.is_empty());
}

#[test]
fn dictionary_and_two_xref_sections_have_exact_geometry() {
    let bytes = private_two_page().save_linearized().expect("save");
    let document = Document::open(bytes.clone()).expect("open");
    assert!(!document.repaired());
    let info = info(&bytes, &document);
    assert_eq!(info.first_offset, b"%PDF-2.0\n%\xE2\xE3\xCF\xD3\n".len());
    assert!(info.first_offset + info.first_consumed <= 1024);
    assert_direct(&Object::Dictionary(info.dict.clone()));
    assert_eq!(integer(&info.dict, b"Linearized"), 1);
    assert_eq!(integer(&info.dict, b"L"), bytes.len() as i64);
    assert_eq!(integer(&info.dict, b"N"), 2);
    let pages = document.pages().expect("pages");
    let first_page = pages[0].id.expect("page id").number;
    assert_eq!(integer(&info.dict, b"O"), i64::from(first_page));
    assert_eq!(
        info.hint_offset + info.hint_length,
        offset(&document, first_page)
    );
    assert_eq!(
        integer(&info.dict, b"T") as usize,
        info.main_xref + format!("xref\n0 {}\n", info.lin_number).len() - 1
    );

    let first = trailer(&bytes, info.first_xref);
    let main = trailer(&bytes, info.main_xref);
    assert_eq!(integer(&first, b"Prev"), info.main_xref as i64);
    assert_eq!(integer(&first, b"Size"), i64::from(info.hint_number + 1));
    assert_eq!(main.len(), 1, "main trailer contains only /Size");
    assert_eq!(integer(&main, b"Size"), i64::from(info.lin_number));
    assert!(!main.contains_key(b"Prev"));
    assert!(info.first_xref < info.main_xref);
    hints::verify(&bytes, &document, &info);
}

#[test]
fn numbering_ownership_and_page_private_resources_are_preserved() {
    let bytes = private_two_page().save_linearized().expect("save");
    let document = Document::open(bytes.clone()).expect("open");
    let info = info(&bytes, &document);
    let pages = document.pages().expect("pages");
    let first_page = pages[0].id.expect("first page").number;
    let root = trailer(&bytes, info.first_xref)
        .get(b"Root")
        .and_then(Object::as_reference)
        .expect("root");
    let expected: Vec<u32> = [info.lin_number, root.number, info.hint_number]
        .into_iter()
        .chain(first_page..info.hint_number)
        .chain(1..info.lin_number)
        .collect();
    assert_eq!(physical_numbers(&bytes, &document), expected);
    assert_eq!(pages[1].id.expect("second page").number, 1);
    assert_ne!(
        page_font(&document, &pages[0]),
        page_font(&document, &pages[1])
    );
    for (page, expected) in pages
        .iter()
        .zip(["First linearized page", "Second linearized page"])
    {
        assert_eq!(document.extract_text(page).expect("text"), expected);
    }
    let decoded = hints::verify(&bytes, &document, &info);
    assert!(decoded.pages.iter().all(|page| page.shared.is_empty()));
    assert_eq!(decoded.groups.len(), 1);
    assert_eq!(decoded.groups[0].number, u64::from(first_page));
    assert_eq!(
        decoded.groups[0].objects,
        u64::from(info.hint_number - first_page),
        "the initial group spans every first-page-private object"
    );
}

#[test]
fn cross_page_shared_font_is_refused() {
    assert_refusal(
        &shared_two_page(),
        "linearized output with cross-page shared objects requires fractional shared numerators",
    );
}

#[test]
fn open_action_selects_the_first_physical_page_or_is_refused() {
    let mut builder = private_two_page();
    builder.set_open_action_page(1).expect("open action");
    let bytes = builder.save_linearized().expect("save");
    let document = Document::open(bytes.clone()).expect("open");
    let direct_info = info(&bytes, &document);
    let pages = document.pages().expect("pages");
    assert_eq!(integer(&direct_info.dict, b"P"), 1);
    assert_eq!(
        integer(&direct_info.dict, b"O"),
        i64::from(pages[1].id.expect("selected page").number)
    );
    let decoded = hints::verify(&bytes, &document, &direct_info);
    assert_eq!(decoded.logical, vec![1, 0], "physical order for /P 1");
    assert_eq!(
        hints::adjusted(decoded.pages[0].offset, &direct_info),
        offset(&document, pages[1].id.expect("selected page").number) as u64
    );
    assert_eq!(
        hints::adjusted(decoded.pages[1].offset, &direct_info),
        offset(&document, pages[0].id.expect("remaining page").number) as u64
    );
    assert_eq!(
        document.extract_text(&pages[0]).expect("first text"),
        "First linearized page"
    );
    assert_eq!(
        document.extract_text(&pages[1]).expect("second text"),
        "Second linearized page"
    );

    let mut uri = shared_two_page();
    uri.set_open_action_uri("https://example.com")
        .expect("URI action");
    assert!(matches!(
        uri.save_linearized(),
        Err(Error::Unsupported { .. })
    ));
}

fn assert_refusal(builder: &DocumentBuilder, expected: &str) {
    match builder.save_linearized() {
        Err(Error::Unsupported { what }) => assert_eq!(what, expected),
        other => panic!("expected refusal, got {other:?}"),
    }
}

#[test]
fn document_information_requires_its_hint_table() {
    let mut builder = shared_two_page();
    builder
        .set_info_fields(&pdf2::DocumentInfo {
            title: Some("Title".to_owned()),
            ..pdf2::DocumentInfo::default()
        })
        .expect("info");
    assert_refusal(
        &builder,
        "linearized output with document information requires an information hint table",
    );
}

#[test]
fn outlines_require_their_hint_table() {
    let mut builder = shared_two_page();
    builder
        .set_outlines(&[pdf2::OutlineEntry {
            title: "First".to_owned(),
            destination: Some(pdf2::OutlineDestination {
                page: 0,
                view: pdf2::DestinationView::Fit,
            }),
            open: false,
            bold: false,
            italic: false,
            children: Vec::new(),
        }])
        .expect("outlines");
    assert_refusal(
        &builder,
        "linearized output with outlines requires an outline hint table",
    );
}

#[test]
fn named_destinations_require_their_hint_table() {
    let mut builder = shared_two_page();
    builder
        .set_named_destinations(&[pdf2::NamedDestinationEntry {
            name: "second".to_owned(),
            destination: pdf2::OutlineDestination {
                page: 1,
                view: pdf2::DestinationView::Fit,
            },
        }])
        .expect("named destination");
    builder
        .set_open_action_destination("second")
        .expect("named open action");
    assert_refusal(
        &builder,
        "linearized output with named destinations requires a named-destination hint table",
    );
}

#[test]
fn page_labels_require_their_hint_table() {
    let mut builder = shared_two_page();
    builder
        .set_page_labels(&[pdf2::PageLabelRange {
            start: 0,
            style: None,
            prefix: None,
            first: 1,
        }])
        .expect("page labels");
    assert_refusal(
        &builder,
        "linearized output with page labels requires a page-label hint table",
    );
}

#[test]
fn empty_and_encrypted_builders_are_refused() {
    assert!(matches!(
        Document::new().save_linearized(),
        Err(Error::Unsupported { .. })
    ));
    let mut encrypted = shared_two_page();
    encrypted.encrypt(b"user", b"owner", -1);
    assert!(matches!(
        encrypted.save_linearized(),
        Err(Error::Unsupported { .. })
    ));
}
