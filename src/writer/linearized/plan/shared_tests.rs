//! Cross-page shared graphs are outside the supported linearization boundary.

use super::tests::{assert_refusal, builder, catalog_mut, page_numbers, private_builder};
use crate::writer::DocumentBuilder;
use crate::{Dictionary, Document, Object, ObjectId, Stream};

const SHARED: &str =
    "linearized output with cross-page shared objects requires fractional shared numerators";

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

fn replace_content(builder: &mut DocumentBuilder, page: u32, data: &[u8]) {
    let content = content_id(builder, page);
    match builder.objects.get_mut(&content) {
        Some(Object::Stream(stream)) => stream.set_data(data.to_vec()),
        _ => panic!("content stream"),
    }
}

fn append_content(builder: &mut DocumentBuilder, page: u32, suffix: &[u8]) {
    let content = content_id(builder, page);
    let mut data = builder.objects[&content]
        .as_stream()
        .expect("content stream")
        .data()
        .to_vec();
    data.extend_from_slice(suffix);
    replace_content(builder, page, &data);
}

fn attach_xobject(builder: &mut DocumentBuilder, page: u32, name: &str, object: u32) {
    let page_dict = page_mut(builder, page);
    let Some(Object::Dictionary(resources)) = page_dict.get_mut(b"Resources") else {
        panic!("resources");
    };
    if !resources.contains_key(b"XObject") {
        resources.insert("XObject", Object::Dictionary(Dictionary::new()));
    }
    let Some(Object::Dictionary(xobjects)) = resources.get_mut(b"XObject") else {
        panic!("xobjects");
    };
    xobjects.insert(name, Object::reference(ObjectId::new(object, 0)));
}

fn helvetica() -> Dictionary {
    let mut font = Dictionary::new();
    font.insert("Type", Object::name("Font"));
    font.insert("Subtype", Object::name("Type1"));
    font.insert("BaseFont", Object::name("Helvetica"));
    font.insert("Encoding", Object::name("WinAnsiEncoding"));
    font
}

#[test]
fn shared_contents_streams_are_refused() {
    let mut builder = private_builder(2);
    let pages = page_numbers(&builder);
    let shared = content_id(&builder, pages[0]);
    page_mut(&mut builder, pages[1])
        .insert("Contents", Object::reference(ObjectId::new(shared, 0)));
    assert_refusal(&builder, SHARED);
}

#[test]
fn nested_unused_shared_resources_are_refused() {
    let mut builder = private_builder(2);
    let descriptor = builder.add_object(Object::Dictionary(Dictionary::new()));
    let mut font = helvetica();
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
        fonts.insert("Unused", Object::reference(ObjectId::new(font, 0)));
    }
    assert_refusal(&builder, SHARED);
}

#[test]
fn annotation_only_shared_appearances_are_refused() {
    let mut builder = private_builder(2);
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
    assert_refusal(&builder, SHARED);
}

#[test]
fn shared_page_groups_are_refused() {
    let mut builder = private_builder(2);
    let mut group = Dictionary::new();
    group.insert("S", Object::name("Transparency"));
    let group = builder.add_object(Object::Dictionary(group));
    for page in page_numbers(&builder) {
        page_mut(&mut builder, page).insert("Group", Object::reference(ObjectId::new(group, 0)));
    }
    assert_refusal(&builder, SHARED);
}

#[test]
fn shared_resources_roots_are_refused_even_when_their_font_is_used() {
    let mut builder = private_builder(2);
    let mut fonts = Dictionary::new();
    fonts.insert("F1", Object::Dictionary(helvetica()));
    let mut resources = Dictionary::new();
    resources.insert("Font", Object::Dictionary(fonts));
    let resources = builder.add_object(Object::Dictionary(resources));
    for page in page_numbers(&builder) {
        page_mut(&mut builder, page)
            .insert("Resources", Object::reference(ObjectId::new(resources, 0)));
    }
    assert_refusal(&builder, SHARED);
}

#[test]
fn transitive_nested_form_graphs_are_refused() {
    let mut builder = private_builder(2);
    let nested = builder.add_object(Object::Stream(Stream::new(Dictionary::new(), Vec::new())));
    let mut resources = Dictionary::new();
    let mut xobjects = Dictionary::new();
    xobjects.insert("Nested", Object::reference(ObjectId::new(nested, 0)));
    resources.insert("XObject", Object::Dictionary(xobjects));
    let mut top_dict = Dictionary::new();
    top_dict.insert("Type", Object::name("XObject"));
    top_dict.insert("Subtype", Object::name("Form"));
    top_dict.insert("Resources", Object::Dictionary(resources));
    let top = builder.add_object(Object::Stream(Stream::new(top_dict, Vec::new())));
    for page in page_numbers(&builder) {
        attach_xobject(&mut builder, page, "Top", top);
        append_content(&mut builder, page, b" /Top Do");
    }
    assert_refusal(&builder, SHARED);
}

#[test]
fn inline_image_operator_payloads_are_refused() {
    let mut builder = private_builder(2);
    let appearance = builder.add_object(Object::Stream(Stream::new(Dictionary::new(), Vec::new())));
    for page in page_numbers(&builder) {
        attach_xobject(&mut builder, page, "Fm1", appearance);
        replace_content(
            &mut builder,
            page,
            b"BI /Width 1 /Height 1 /ColorSpace /DeviceRGB /BitsPerComponent 8 ID \x00/Fm1 Do /F1 12 Tf\xff EI",
        );
    }
    assert_refusal(&builder, SHARED);
}

#[test]
fn bdc_dp_and_colour_name_collisions_are_refused() {
    let mut builder = private_builder(2);
    let properties = builder.add_object(Object::Dictionary(Dictionary::new()));
    let colour = builder.add_object(Object::Dictionary(Dictionary::new()));
    for page in page_numbers(&builder) {
        {
            let page_dict = page_mut(&mut builder, page);
            let Some(Object::Dictionary(resources)) = page_dict.get_mut(b"Resources") else {
                panic!("resources");
            };
            let mut property_map = Dictionary::new();
            property_map.insert("F1", Object::reference(ObjectId::new(properties, 0)));
            resources.insert("Properties", Object::Dictionary(property_map));
            let mut colours = Dictionary::new();
            colours.insert("CS1", Object::reference(ObjectId::new(colour, 0)));
            resources.insert("ColorSpace", Object::Dictionary(colours));
        }
        replace_content(&mut builder, page, b"/F1 BDC /CS1 sc /F1 DP");
    }
    assert_refusal(&builder, SHARED);
}

#[test]
fn annotation_appearance_used_by_content_is_still_refused() {
    let mut builder = private_builder(2);
    let appearance = builder.add_object(Object::Stream(Stream::new(Dictionary::new(), Vec::new())));
    for page in page_numbers(&builder) {
        attach_xobject(&mut builder, page, "Fm1", appearance);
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
        append_content(&mut builder, page, b" /Fm1 Do");
    }
    assert_refusal(&builder, SHARED);
}

#[test]
fn later_only_shared_objects_are_refused() {
    let mut builder = private_builder(3);
    let pages = page_numbers(&builder);
    let shared = builder.add_object(Object::Dictionary(Dictionary::new()));
    for page in &pages[1..] {
        page_mut(&mut builder, *page).insert("Group", Object::reference(ObjectId::new(shared, 0)));
    }
    assert_refusal(&builder, SHARED);
}

#[test]
fn document_open_ownership_does_not_hide_cross_page_sharing() {
    let mut builder = private_builder(2);
    let shared = builder.add_object(Object::Dictionary(Dictionary::new()));
    catalog_mut(&mut builder).insert(
        "ViewerPreferences",
        Object::reference(ObjectId::new(shared, 0)),
    );
    for page in page_numbers(&builder) {
        page_mut(&mut builder, page).insert("Group", Object::reference(ObjectId::new(shared, 0)));
    }
    assert_refusal(&builder, SHARED);
}

#[test]
fn fully_page_private_multi_page_output_remains_supported() {
    let builder = private_builder(2);
    let bytes = builder.save_linearized().expect("private multi-page save");
    let document = Document::open(bytes).expect("open");
    assert_eq!(document.page_count().expect("pages"), 2);
    assert!(!document.repaired());
}

#[test]
fn single_page_output_remains_supported() {
    let builder = builder(1);
    let bytes = builder.save_linearized().expect("single-page save");
    let document = Document::open(bytes).expect("open");
    assert_eq!(document.page_count().expect("pages"), 1);
    assert!(!document.repaired());
}
