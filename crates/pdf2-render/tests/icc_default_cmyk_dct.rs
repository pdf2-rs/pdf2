//! Managed DCT CMYK, YCCK, mask, and `/Matte` proofs.

#![cfg(all(feature = "icc-default-cmyk", feature = "dct"))]

mod common;

use common::icc_default_cmyk as support;
use pdf2::{Dictionary, Document, MutableDocument, Object, ObjectId, Stream};
use pdf2_render::{Error, Image, RenderedPage};

#[test]
fn managed_dct_cmyk_matches_explicit_profile_and_naive_control_stays_unmanaged() {
    let source = support::fixture("cmyk-jpeg.pdf");
    let fallback = support::render(source.clone(), 0);
    let explicit = support::render(support::explicit_image_profile(source.clone(), 5), 0);
    support::assert_same(&fallback, &explicit);

    let naive = support::render(support::naive_default(source, 3), 0);
    assert_ne!(fallback.canvas.pixels(), naive.canvas.pixels());
    assert_near(&naive, 8, 8, [255, 255, 255], 8);
    assert_near(&naive, 24, 8, [0, 255, 255], 8);
    assert_near(&naive, 8, 24, [255, 0, 0], 8);
    assert_near(&naive, 24, 24, [0, 0, 0], 8);
    assert_eq!(support::pixel(&fallback, 8, 8), [255, 255, 255, 255]);
}

#[test]
fn managed_ycck_reconstructs_cmyk_before_decode_and_profile_conversion() {
    let source = support::fixture("ycck-jpeg.pdf");
    let fallback = support::render(source.clone(), 0);
    let explicit = support::render(support::explicit_image_profile(source.clone(), 5), 0);
    support::assert_same(&fallback, &explicit);

    let naive = support::render(support::naive_default(source, 3), 0);
    assert_ne!(fallback.canvas.pixels(), naive.canvas.pixels());
    assert_near(&naive, 4, 4, [255, 0, 0], 16);
    assert_near(&naive, 12, 4, [0, 255, 0], 16);
    assert_near(&naive, 4, 12, [0, 0, 255], 16);
    assert_near(&naive, 12, 12, [0, 0, 0], 16);
}

#[test]
fn managed_dct_colour_key_still_masks_raw_samples_before_colour_conversion() {
    let source = support::fixture("dct-colour-key.pdf");
    let fallback = support::render(source.clone(), 0);
    let explicit = support::render(support::explicit_image_profile(source.clone(), 5), 0);
    support::assert_same(&fallback, &explicit);
    assert_eq!(support::pixel(&fallback, 24, 8), [255, 255, 255, 255]);

    let naive = support::render(support::naive_default(source, 3), 0);
    assert_eq!(support::pixel(&naive, 24, 8), [255, 255, 255, 255]);
    assert_ne!(fallback.canvas.pixels(), naive.canvas.pixels());
}

#[test]
fn managed_dct_matte_is_unblended_before_the_same_profile_conversion() {
    let source = support::fixture("cmyk-jpeg.pdf");
    let fallback = support::render(with_matte(source.clone(), false), 0);
    let explicit = support::render(with_matte(source.clone(), true), 0);
    support::assert_same(&fallback, &explicit);

    let naive = support::render(support::naive_default(with_matte(source, false), 3), 0);
    assert_eq!(naive.report.to_string(), "all operators supported");
    assert_ne!(fallback.canvas.pixels(), naive.canvas.pixels());
}

#[test]
fn ycck_with_matte_remains_an_explicit_unsupported_path() {
    let bytes = with_matte(support::fixture("ycck-jpeg.pdf"), true);
    let document = Document::open(bytes).expect("open YCCK matte proof");
    let id = ObjectId::new(5, 0);
    let stream = document.stream(id).expect("image stream");
    let error = Image::from_stream(&document, &stream, Some(id)).expect_err("YCCK matte refusal");
    assert!(
        matches!(&error, Error::Unsupported { what } if what.contains("YCCK")),
        "unexpected error: {error:?}"
    );
}

fn with_matte(bytes: Vec<u8>, explicit: bool) -> Vec<u8> {
    let mut edit = MutableDocument::new(Document::open(bytes).expect("open DCT proof"));
    let mut mask_dict = Dictionary::new();
    mask_dict.insert("Type", Object::name("XObject"));
    mask_dict.insert("Subtype", Object::name("Image"));
    mask_dict.insert("Width", Object::Integer(16));
    mask_dict.insert("Height", Object::Integer(16));
    mask_dict.insert("ColorSpace", Object::name("DeviceGray"));
    mask_dict.insert("BitsPerComponent", Object::Integer(8));
    mask_dict.insert(
        "Matte",
        Object::Array(vec![
            Object::Integer(0),
            Object::Integer(0),
            Object::Integer(0),
            Object::Integer(0),
        ]),
    );
    let mask = edit.add_object(Object::Stream(Stream::new(mask_dict, vec![128; 16 * 16])));
    let image_id = ObjectId::new(5, 0);
    let Object::Stream(mut image) = edit.get_object(image_id).expect("image stream") else {
        panic!("image object is a stream");
    };
    image.dict_mut().insert("SMask", Object::Reference(mask));
    edit.set_object(image_id, Object::Stream(image));
    let bytes = support::save(edit);
    if explicit {
        support::explicit_image_profile(bytes, 5)
    } else {
        bytes
    }
}

fn assert_near(rendered: &RenderedPage, x: u32, y: u32, want: [u8; 3], tolerance: u8) {
    let got = support::pixel(rendered, x, y);
    for slot in 0..3 {
        let difference = (i32::from(got[slot]) - i32::from(want[slot])).abs();
        assert!(
            difference <= i32::from(tolerance),
            "at ({x},{y}) got {got:?}, want {want:?} ±{tolerance}"
        );
    }
}
