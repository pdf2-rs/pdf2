//! Precedence and direct-path proofs for the bundled last-resort CMYK profile.

#![cfg(feature = "icc-default-cmyk")]

mod common;

use common::icc_default_cmyk as support;
use pdf2::{Dictionary, Document, MutableDocument, Object, ObjectId};
use pdf2_render::Color;

const NAIVE_SWATCH: [u8; 4] = [138, 122, 107, 255];

#[test]
fn bundled_fallback_matches_explicit_iccbased_and_differs_from_naive() {
    let control = support::proof_fixture("output-intent-proof-control.pdf");
    let fallback = support::render(control.clone(), 3);
    let explicit = support::render(support::replace_profile(control.clone(), 15), 4);
    support::assert_same(&fallback, &explicit);

    let naive = support::render(support::naive_default(control, 9), 3);
    assert_eq!(support::pixel(&naive, 0, 0), NAIVE_SWATCH);
    assert_ne!(support::pixel(&fallback, 0, 0), NAIVE_SWATCH);
}

#[test]
fn catalog_output_intent_beats_the_bundled_fallback() {
    let managed = support::proof_fixture("output-intent-proof.pdf");
    let catalog = support::render(managed.clone(), 3);
    let explicit = support::render(managed, 4);
    support::assert_same(&catalog, &explicit);

    let control = support::proof_fixture("output-intent-proof-control.pdf");
    let bundled = support::render(control, 3);
    assert_ne!(
        support::pixel(&catalog, 0, 0),
        support::pixel(&bundled, 0, 0)
    );
}

#[test]
fn explicit_default_cmyk_beats_catalog_and_bundled_profiles() {
    let managed = support::proof_fixture("output-intent-proof.pdf");
    let naive = support::render(support::naive_default(managed.clone(), 9), 3);
    assert_eq!(support::pixel(&naive, 0, 0), NAIVE_SWATCH);
    let catalog = support::render(managed, 3);
    assert_ne!(support::pixel(&naive, 0, 0), support::pixel(&catalog, 0, 0));

    let control = support::proof_fixture("output-intent-proof-control.pdf");
    let bundled = support::render(control, 3);
    assert_ne!(support::pixel(&naive, 0, 0), support::pixel(&bundled, 0, 0));
}

#[test]
fn explicit_iccbased_beats_catalog_and_bundled_profiles() {
    let managed = support::proof_fixture("output-intent-proof.pdf");
    let explicit = support::render(support::replace_profile(managed.clone(), 15), 4);
    let control = support::proof_fixture("output-intent-proof-control.pdf");
    let bundled_explicit = support::render(support::replace_profile(control, 15), 4);
    support::assert_same(&explicit, &bundled_explicit);

    let catalog = support::render(managed, 3);
    assert_ne!(
        support::pixel(&explicit, 0, 0),
        support::pixel(&catalog, 0, 0)
    );
}

#[test]
fn fallback_manages_direct_cmyk_images_and_preserves_the_naive_control() {
    let fallback = support::render(cmyk_image(false), 5);
    let explicit = support::render(cmyk_image(true), 5);
    support::assert_same(&fallback, &explicit);

    let naive = support::render(support::naive_default(cmyk_image(false), 19), 5);
    let expected =
        Color::from_cmyk(26.0 / 255.0, 51.0 / 255.0, 76.0 / 255.0, 102.0 / 255.0).to_bytes();
    assert_eq!(
        support::pixel(&naive, 0, 0),
        [expected[0], expected[1], expected[2], 255]
    );
    assert_ne!(
        support::pixel(&fallback, 0, 0),
        support::pixel(&naive, 0, 0)
    );
}

#[test]
fn fallback_manages_direct_cmyk_shadings_and_preserves_the_naive_control() {
    let fallback = support::render(cmyk_shading(false), 7);
    let explicit = support::render(cmyk_shading(true), 7);
    support::assert_same(&fallback, &explicit);

    let naive = support::render(support::naive_default(cmyk_shading(false), 25), 7);
    let expected = Color::from_cmyk(0.1, 0.2, 0.3, 0.4).to_bytes();
    assert_eq!(
        support::pixel(&naive, 0, 0),
        [expected[0], expected[1], expected[2], 255]
    );
    assert_ne!(
        support::pixel(&fallback, 0, 0),
        support::pixel(&naive, 0, 0)
    );
}

fn cmyk_image(explicit: bool) -> Vec<u8> {
    let bytes = support::fixture("output-intent.pdf");
    let mut edit = MutableDocument::new(Document::open(bytes).expect("open image proof"));
    let profile = explicit.then(|| edit.add_object(support::profile_stream()));
    let id = ObjectId::new(21, 0);
    let Object::Stream(mut image) = edit.get_object(id).expect("image stream") else {
        panic!("image object is a stream");
    };
    image.set_data(vec![26, 51, 76, 102]);
    let space = match profile {
        Some(id) => Object::Array(vec![Object::name("ICCBased"), Object::Reference(id)]),
        None => Object::name("DeviceCMYK"),
    };
    image.dict_mut().insert("ColorSpace", space);
    edit.set_object(id, Object::Stream(image));
    support::save(edit)
}

fn cmyk_shading(explicit: bool) -> Vec<u8> {
    let bytes = support::fixture("output-intent.pdf");
    let mut edit = MutableDocument::new(Document::open(bytes).expect("open shading proof"));
    let profile = explicit.then(|| edit.add_object(support::profile_stream()));
    let page_id = ObjectId::new(25, 0);
    let mut page = edit
        .get_object(page_id)
        .expect("page object")
        .as_dict()
        .cloned()
        .expect("page dictionary");
    let resources = nested_dict_mut(&mut page, b"Resources");
    let shadings = nested_dict_mut(resources, b"Shading");
    let shading = nested_dict_mut(shadings, b"Sh1");
    let space = match profile {
        Some(id) => Object::Array(vec![Object::name("ICCBased"), Object::Reference(id)]),
        None => Object::name("DeviceCMYK"),
    };
    shading.insert("ColorSpace", space);
    let function = nested_dict_mut(shading, b"Function");
    let values = || {
        Object::Array(vec![
            Object::Real(0.1),
            Object::Real(0.2),
            Object::Real(0.3),
            Object::Real(0.4),
        ])
    };
    function.insert("C0", values());
    function.insert("C1", values());
    edit.set_object(page_id, Object::Dictionary(page));
    support::save(edit)
}

fn nested_dict_mut<'a>(dict: &'a mut Dictionary, key: &[u8]) -> &'a mut Dictionary {
    match dict.get_mut(key).expect("nested dictionary entry") {
        Object::Dictionary(dict) => dict,
        _ => panic!("nested entry is a dictionary"),
    }
}
