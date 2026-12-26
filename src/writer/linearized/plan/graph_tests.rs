//! Independent fixtures for content, resource, and annotation graph limits.

use super::tests::{assert_refusal, builder, offset, page_numbers};
use crate::writer::DocumentBuilder;
use crate::{Dictionary, Document, Object, ObjectId, Parser, Stream};

fn page_mut(builder: &mut DocumentBuilder, page: u32) -> &mut Dictionary {
    match builder.objects.get_mut(&page) {
        Some(Object::Dictionary(dict)) => dict,
        _ => panic!("page"),
    }
}

fn content_id(builder: &DocumentBuilder, page: u32) -> u32 {
    builder.objects[&page]
        .as_dict()
        .and_then(|dict| dict.get(b"Contents"))
        .and_then(Object::as_reference)
        .expect("content reference")
        .number
}

#[test]
fn indirect_contents_arrays_are_refused() {
    let mut builder = builder(1);
    let page = page_numbers(&builder)[0];
    let first = content_id(&builder, page);
    let second = builder.add_object(Object::Stream(Stream::new(
        Dictionary::new(),
        b"second".to_vec(),
    )));
    let array = builder.add_object(Object::array([
        Object::reference(ObjectId::new(first, 0)),
        Object::reference(ObjectId::new(second, 0)),
    ]));
    page_mut(&mut builder, page).insert("Contents", Object::reference(ObjectId::new(array, 0)));
    assert_refusal(
        &builder,
        "linearized output with an indirect /Contents array",
    );
}

#[test]
fn shared_contents_streams_are_refused() {
    let mut builder = builder(2);
    let pages = page_numbers(&builder);
    let shared = content_id(&builder, pages[0]);
    page_mut(&mut builder, pages[1])
        .insert("Contents", Object::reference(ObjectId::new(shared, 0)));
    assert_refusal(&builder, "linearized output with a shared /Contents stream");
}

struct Bits<'a> {
    data: &'a [u8],
    at: usize,
}

impl Bits<'_> {
    fn get(&mut self, width: u32) -> u64 {
        let mut value = 0;
        for _ in 0..width {
            value = (value << 1) | u64::from((self.data[self.at / 8] >> (7 - self.at % 8)) & 1);
            self.at += 1;
        }
        value
    }

    fn align(&mut self) {
        self.at = self.at.div_ceil(8) * 8;
    }

    fn skip(&mut self, count: u64, width: u32) {
        for _ in 0..count {
            self.get(width);
        }
        self.align();
    }
}

fn content_span(bytes: &[u8], document: &Document) -> (u64, u64, u64) {
    let linearization = document
        .linearization()
        .expect("linearization")
        .expect("present");
    let mut parser = Parser::new(&bytes[linearization.hint_offset.expect("/H") as usize..]);
    let Object::Stream(stream) = parser.parse_indirect_object().expect("hint stream").object else {
        panic!("hint stream");
    };
    let mut bits = Bits {
        data: stream.data(),
        at: 0,
    };
    bits.get(32); // Minimum object count.
    bits.get(32); // First page offset.
    let count_bits = bits.get(16) as u32;
    let min_length = bits.get(32);
    let length_bits = bits.get(16) as u32;
    let min_content_offset = bits.get(32);
    let content_offset_bits = bits.get(16) as u32;
    let min_content_length = bits.get(32);
    let content_length_bits = bits.get(16) as u32;
    let shared_count_bits = bits.get(16) as u32;
    let id_bits = bits.get(16) as u32;
    let numerator_bits = bits.get(16) as u32;
    assert_eq!(bits.get(16), 1, "denominator");
    assert_eq!(numerator_bits, 0);

    bits.skip(1, count_bits);
    let length_delta = bits.get(length_bits);
    bits.align();
    let shared_count = bits.get(shared_count_bits);
    bits.align();
    bits.skip(shared_count, id_bits);
    bits.skip(shared_count, numerator_bits);
    let content_offset = min_content_offset + bits.get(content_offset_bits);
    bits.align();
    let content_length = min_content_length + bits.get(content_length_bits);
    bits.align();
    (content_offset, content_length, min_length + length_delta)
}

fn object_length(bytes: &[u8], document: &Document, number: u32) -> usize {
    let at = offset(document, number);
    let mut events: Vec<usize> = document
        .xref()
        .values()
        .filter_map(|entry| match entry {
            crate::XrefEntry::InUse { offset, .. } => Some(*offset),
            _ => None,
        })
        .collect();
    events.extend(
        bytes
            .windows(5)
            .enumerate()
            .filter(|(index, window)| {
                *window == b"xref\n" && *index > 0 && bytes[*index - 1] == b'\n'
            })
            .map(|(index, _)| index),
    );
    events.sort_unstable();
    events.dedup();
    events
        .into_iter()
        .find(|event| *event > at)
        .expect("next event")
        - at
}

#[test]
fn separated_direct_streams_use_a_whole_page_content_span() {
    let mut builder = builder(1);
    let page = page_numbers(&builder)[0];
    let first = content_id(&builder, page);
    let resource = builder.add_object(Object::Dictionary(Dictionary::new()));
    let second = builder.add_object(Object::Stream(Stream::new(
        Dictionary::new(),
        b"second stream".to_vec(),
    )));
    {
        let page_dict = page_mut(&mut builder, page);
        let Some(Object::Dictionary(resources)) = page_dict.get_mut(b"Resources") else {
            panic!("resources");
        };
        resources.insert("Separated", Object::reference(ObjectId::new(resource, 0)));
    }
    page_mut(&mut builder, page).insert(
        "Contents",
        Object::array([
            Object::reference(ObjectId::new(first, 0)),
            Object::reference(ObjectId::new(second, 0)),
        ]),
    );

    let bytes = builder.save_linearized().expect("multi-stream save");
    let document = Document::open(bytes.clone()).expect("open");
    let (content_offset, content_length, page_length) = content_span(&bytes, &document);
    assert_eq!(content_offset, 0);
    assert_eq!(content_length, page_length, "conservative whole-page span");

    let page_id = document.page(0).expect("page").id.expect("page id");
    let Object::Dictionary(dict) = document.get_object(page_id).expect("page") else {
        panic!("page dictionary");
    };
    let Some(Object::Array(contents)) = dict.get(b"Contents") else {
        panic!("contents array");
    };
    let stream_lengths: usize = contents
        .iter()
        .map(|item| {
            object_length(
                &bytes,
                &document,
                item.as_reference().expect("stream reference").number,
            )
        })
        .sum();
    assert!(
        content_length as usize > stream_lengths,
        "the span includes the page and intervening resource overhead"
    );
}

#[test]
fn externally_referenced_initial_components_are_refused() {
    let mut builder = builder(1);
    let page = page_numbers(&builder)[0];
    let content = content_id(&builder, page);
    builder.add_object(Object::array([Object::reference(ObjectId::new(
        content, 0,
    ))]));
    assert_refusal(
        &builder,
        "linearized output with externally referenced initial nonshared components",
    );
}

#[test]
fn multi_level_shared_resources_are_refused() {
    let mut builder = builder(2);
    let descriptor = builder.add_object(Object::Dictionary(Dictionary::new()));
    let mut font = Dictionary::new();
    font.insert("Type", Object::name("Font"));
    font.insert("Subtype", Object::name("Type1"));
    font.insert("BaseFont", Object::name("Custom"));
    font.insert(
        "FontDescriptor",
        Object::reference(ObjectId::new(descriptor, 0)),
    );
    let font = builder.add_object(Object::Dictionary(font));
    for page in page_numbers(&builder) {
        let page_dict = page_mut(&mut builder, page);
        let Some(Object::Dictionary(resources)) = page_dict.get_mut(b"Resources") else {
            panic!("resources");
        };
        let Some(Object::Dictionary(fonts)) = resources.get_mut(b"Font") else {
            panic!("fonts");
        };
        fonts.insert("F2", Object::reference(ObjectId::new(font, 0)));
    }
    assert_refusal(
        &builder,
        "linearized output with multi-level shared resources requires grouped hint entries",
    );
}

#[test]
fn annotation_only_shared_appearances_are_refused() {
    let mut builder = builder(2);
    let appearance = builder.add_object(Object::Stream(Stream::new(Dictionary::new(), Vec::new())));
    for page in page_numbers(&builder) {
        let mut ap = Dictionary::new();
        ap.insert("N", Object::reference(ObjectId::new(appearance, 0)));
        let mut annotation = Dictionary::new();
        annotation.insert("Subtype", Object::name("Widget"));
        annotation.insert("AP", Object::Dictionary(ap));
        let annotation = builder.add_object(Object::Dictionary(annotation));
        page_mut(&mut builder, page).insert(
            "Annots",
            Object::array([Object::reference(ObjectId::new(annotation, 0))]),
        );
    }
    assert_refusal(
        &builder,
        "linearized output with shared annotation or appearance objects requires numerator positions",
    );
}
