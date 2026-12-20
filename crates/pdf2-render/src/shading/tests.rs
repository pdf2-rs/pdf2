use super::{Color, color_in, parse_space};
use pdf2::{Document, Object};

fn corpus(name: &str) -> Document {
    let full = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
    let bytes = std::fs::read(format!("{full}/corpus/tier-a/{name}")).expect("corpus");
    Document::open(bytes).expect("open")
}

#[test]
fn a_separation_reaches_its_alternate_space_through_the_tint() {
    // Object 13 of the corpus page is `[/Separation /Spot /DeviceCMYK fn]`,
    // whose tint function runs to `[0.1 0.9 0.8 0.05]` at full ink.
    let document = corpus("function_based_shading_cmyk.pdf");
    let space = parse_space(&document, &Object::Reference(pdf2::ObjectId::new(13, 0)))
        .expect("separation space");
    let none = color_in(&space, &[0.0]).to_bytes();
    let full = color_in(&space, &[1.0]).to_bytes();
    assert_eq!(none, [255, 255, 255], "no ink is white");
    assert_eq!(full, Color::from_cmyk(0.1, 0.9, 0.8, 0.05).to_bytes());
    let half = color_in(&space, &[0.5]).to_bytes();
    assert_ne!(half, none);
    assert_ne!(half, full);
}

#[test]
fn a_devicen_space_feeds_its_function_every_tint() {
    // `[/DeviceN [/A /B] /DeviceCMYK fn]` with one input per colourant.
    let document = corpus("function_based_shading_cmyk.pdf");
    let space = parse_space(
        &document,
        &Object::Array(vec![
            Object::name("DeviceN"),
            Object::Array(vec![Object::name("A"), Object::name("B")]),
            Object::name("DeviceCMYK"),
            Object::Reference(pdf2::ObjectId::new(12, 0)),
        ]),
    )
    .expect("devicen space");
    assert!(matches!(space, super::Space::DeviceN { components: 2, .. }));
    // Object 12 is `C0 [0 0 0 0] → C1 [0.1 0.9 0.8 0.05]` over one input.
    assert_eq!(
        color_in(&space, &[1.0, 0.0]).to_bytes(),
        Color::from_cmyk(0.1, 0.9, 0.8, 0.05).to_bytes()
    );
}
