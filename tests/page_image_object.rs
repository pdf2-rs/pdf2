//! Image object dictionary details (§8.9.5 Table 87, §8.9.6): reading.

use pdf2::{Document, ImageObjectMask, ObjectId};

fn pdf(objects: &[Vec<u8>]) -> Vec<u8> {
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::with_capacity(objects.len());
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n", index + 1).as_bytes());
        out.extend_from_slice(body);
        out.extend_from_slice(b"\nendobj\n");
    }
    let xref = out.len();
    out.extend_from_slice(
        format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).as_bytes(),
    );
    for offset in &offsets {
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

fn text(body: &str) -> Vec<u8> {
    body.as_bytes().to_vec()
}

fn stream(dict: &str, data: &[u8]) -> Vec<u8> {
    let mut out = format!("<< /Length {} {dict} >>\nstream\n", data.len()).into_bytes();
    out.extend_from_slice(data);
    out.extend_from_slice(b"\nendstream");
    out
}

fn open(bytes: &[u8]) -> Document {
    Document::open(bytes).expect("document opens")
}

fn one_page(resources: &str) -> Vec<u8> {
    pdf(&[
        text("<< /Type /Catalog /Pages 2 0 R >>"),
        text("<< /Type /Pages /Kids [3 0 R] /Count 1 >>"),
        text(&format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] \
             /Resources << {resources} >> >>"
        )),
    ])
}

fn open_page(resources: &str, content: &[u8], extra: &[Vec<u8>]) -> Document {
    let mut objects = vec![
        text("<< /Type /Catalog /Pages 2 0 R >>"),
        text("<< /Type /Pages /Kids [3 0 R] /Count 1 >>"),
        text(&format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] \
             /Contents 4 0 R /Resources << {resources} >> >>"
        )),
        stream("", content),
    ];
    objects.extend_from_slice(extra);
    open(&pdf(&objects))
}

#[test]
fn reads_details_aligned_with_page_images_including_inline() {
    let resources = "/XObject << /Im1 5 0 R \
        /Im2 << /Subtype /Image /Width 2 /Height 1 /BitsPerComponent 8 \
        /ColorSpace /DeviceGray /Decode 10 0 R /Mask 9 0 R /ImageMask true >> \
        /Form 7 0 R /Null 8 0 R /Bad 42 >>";
    let content = b"q /Im1 Do Q\n\
        BI /W 1 /H 1 /BPC 8 /CS /DeviceRGB /D [0 1 0 1 0 1] /I true \
        /IM false /Intent /Saturation ID \x00\x00\x00 EI\n\
        BI /W 1 /H 1 /BPC 8 /CS /DeviceGray ID \x00 EI\n";
    let doc = open_page(
        resources,
        content,
        &[
            stream(
                "/Type /XObject /Subtype /Image /Width 2 /Height 2 \
                 /BitsPerComponent 8 /ColorSpace /DeviceRGB \
                 /Decode [0 1 0 1 0 1] /Interpolate true \
                 /Mask [0 1 0 0.5 0.25 1] /SMask 6 0 R /Matte [0 0.5 1] \
                 /Intent /Perceptual /KeepMe 42",
                b"\x01\x02",
            ),
            stream(
                "/Type /XObject /Subtype /Image /Width 2 /Height 2 \
                 /BitsPerComponent 8 /ColorSpace /DeviceGray",
                b"\x03",
            ),
            stream("/Type /XObject /Subtype /Form /BBox [0 0 1 1]", b"q Q"),
            text("null"),
            stream(
                "/Type /XObject /Subtype /Image /Width 2 /Height 1 \
                 /BitsPerComponent 8 /ImageMask true",
                b"\x04",
            ),
            text("[1 0]"),
        ],
    );
    let images = doc.page_images(0).expect("images");
    let intents = doc.page_image_intents(0).expect("intents");
    let details = doc.page_image_object_details(0).expect("details");
    assert_eq!(details.len(), images.len());
    assert_eq!(
        details.len(),
        4,
        "two resource images then two inline images"
    );
    for ((detail, image), intent) in details.iter().zip(&images).zip(&intents) {
        assert_eq!(detail.name, image.name);
        assert_eq!(detail.object, image.object);
        assert_eq!(detail.inline, image.inline);
        assert_eq!(detail.intent, intent.intent);
    }

    let first = &details[0];
    assert_eq!(first.name.as_deref(), Some("Im1"));
    assert_eq!(first.object, Some(ObjectId::new(5, 0)));
    assert!(!first.inline);
    assert_eq!(first.decode, Some(vec![0.0, 1.0, 0.0, 1.0, 0.0, 1.0]));
    assert!(!first.image_mask);
    assert_eq!(
        first.mask,
        Some(ImageObjectMask::ColorKey(vec![
            0.0, 1.0, 0.0, 0.5, 0.25, 1.0
        ]))
    );
    assert_eq!(first.soft_mask, Some(ObjectId::new(6, 0)));
    assert_eq!(first.matte, Some(vec![0.0, 0.5, 1.0]));
    assert!(first.interpolate);
    assert_eq!(first.intent.as_deref(), Some("Perceptual"));

    let second = &details[1];
    assert_eq!(second.name.as_deref(), Some("Im2"));
    assert!(second.object.is_none(), "direct image dictionary");
    assert_eq!(second.decode, Some(vec![1.0, 0.0]));
    assert!(second.image_mask);
    assert_eq!(
        second.mask,
        Some(ImageObjectMask::Stencil(ObjectId::new(9, 0)))
    );
    assert_eq!(second.soft_mask, None);
    assert_eq!(second.matte, None);
    assert!(!second.interpolate);
    assert_eq!(second.intent, None);

    let inline = &details[2];
    assert_eq!(inline.name, None);
    assert!(inline.inline);
    assert_eq!(inline.decode, Some(vec![0.0, 1.0, 0.0, 1.0, 0.0, 1.0]));
    assert!(!inline.image_mask);
    assert_eq!(inline.mask, None);
    assert_eq!(inline.soft_mask, None);
    assert_eq!(inline.matte, None);
    assert!(inline.interpolate);
    assert_eq!(inline.intent.as_deref(), Some("Saturation"));

    let bare = &details[3];
    assert!(bare.inline);
    assert_eq!(bare.decode, None);
    assert!(!bare.image_mask);
    assert_eq!(bare.mask, None);
    assert_eq!(bare.soft_mask, None);
    assert_eq!(bare.matte, None);
    assert!(!bare.interpolate);
    assert_eq!(bare.intent, None);

    assert_eq!(images[0].mask.as_deref(), Some("softMask+colorKey"));
    assert_eq!(intents[0].intent.as_deref(), Some("Perceptual"));

    let indirect = open_page(
        "/XObject 5 0 R",
        b"",
        &[text("<< /Im << /Subtype /Image /ImageMask true >> >>")],
    );
    let details = indirect.page_image_object_details(0).expect("indirect map");
    assert_eq!(details.len(), 1);
    assert_eq!(details[0].name.as_deref(), Some("Im"));
    assert!(details[0].image_mask);

    let absent = open_page("/Font << >>", b"", &[]);
    assert!(
        absent
            .page_image_object_details(0)
            .expect("absent")
            .is_empty()
    );
    assert!(absent.page_image_object_details(1).is_err());
}

#[test]
fn treats_null_entries_as_absent() {
    let doc = open_page(
        "/XObject << /AllNull << /Subtype /Image /Decode null /ImageMask null \
         /Mask null /SMask null /Matte null /Interpolate null /Intent null >> \
         /Absent << /Subtype /Image >> >>",
        b"",
        &[],
    );
    let details = doc.page_image_object_details(0).expect("nulls");
    assert_eq!(details.len(), 2);
    for detail in &details {
        assert_eq!(detail.decode, None);
        assert!(!detail.image_mask);
        assert_eq!(detail.mask, None);
        assert_eq!(detail.soft_mask, None);
        assert_eq!(detail.matte, None);
        assert!(!detail.interpolate);
        assert_eq!(detail.intent, None);
    }
}

#[test]
fn refuses_malformed_and_over_cap_entries() {
    let bad = [
        "/XObject 42",
        "/XObject << /Im << /Subtype /Image /Decode [0 1 0] >> >>",
        "/XObject << /Im << /Subtype /Image /Decode [] >> >>",
        "/XObject << /Im << /Subtype /Image /Decode [0 /One] >> >>",
        "/XObject << /Im << /Subtype /Image /Decode (0 1) >> >>",
        "/XObject << /Im << /Subtype /Image /ImageMask /Yes >> >>",
        "/XObject << /Im << /Subtype /Image /ImageMask 1 >> >>",
        "/XObject << /Im << /Subtype /Image /Interpolate /Yes >> >>",
        "/XObject << /Im << /Subtype /Image /Interpolate 1 >> >>",
        "/XObject << /Im << /Subtype /Image /Mask [0 1 0] >> >>",
        "/XObject << /Im << /Subtype /Image /Mask [] >> >>",
        "/XObject << /Im << /Subtype /Image /Mask [0 (1)] >> >>",
        "/XObject << /Im << /Subtype /Image /Mask << /Subtype /Image >> >>",
        "/XObject << /Im << /Subtype /Image /Mask 7 >> >>",
        "/XObject << /Im << /Subtype /Image /SMask << /Subtype /Image >> >>",
        "/XObject << /Im << /Subtype /Image /SMask 7 >> >>",
        "/XObject << /Im << /Subtype /Image /SMask /None >> >>",
        "/XObject << /Im << /Subtype /Image /Matte [] >> >>",
        "/XObject << /Im << /Subtype /Image /Matte (0) >> >>",
        "/XObject << /Im << /Subtype /Image /Matte [0 /a] >> >>",
        "/XObject << /Im << /Subtype /Image /Intent /Bogus >> >>",
    ];
    for resources in bad {
        assert!(
            open(&one_page(resources))
                .page_image_object_details(0)
                .is_err(),
            "{resources}"
        );
    }

    let numbers = |count: usize| {
        (0..count)
            .map(|i| i.to_string())
            .collect::<Vec<_>>()
            .join(" ")
    };
    let cap = format!(
        "/XObject << /Im << /Subtype /Image /Decode [{}] >> >>",
        numbers(65)
    );
    let error = open(&one_page(&cap))
        .page_image_object_details(0)
        .expect_err("65 decode values exceed the cap");
    assert!(error.to_string().contains("64"), "{error}");
    let cap = format!(
        "/XObject << /Im << /Subtype /Image /Mask [{}] >> >>",
        numbers(65)
    );
    assert!(open(&one_page(&cap)).page_image_object_details(0).is_err());
    let cap = format!(
        "/XObject << /Im << /Subtype /Image /Matte [{}] >> >>",
        numbers(33)
    );
    let error = open(&one_page(&cap))
        .page_image_object_details(0)
        .expect_err("33 matte components exceed the cap");
    assert!(error.to_string().contains("32"), "{error}");

    let form = [stream(
        "/Type /XObject /Subtype /Form /BBox [0 0 1 1]",
        b"q Q",
    )];
    for resources in [
        "/XObject << /Im << /Subtype /Image /Mask 5 0 R >> >>",
        "/XObject << /Im << /Subtype /Image /SMask 5 0 R >> >>",
    ] {
        assert!(
            open_page(resources, b"", &form)
                .page_image_object_details(0)
                .is_err(),
            "{resources}"
        );
    }
    assert!(
        open_page(
            "/XObject << /Im << /Subtype /Image /Mask 5 0 R >> >>",
            b"",
            &[text("<< /Subtype /Image >>")],
        )
        .page_image_object_details(0)
        .is_err()
    );

    let long_name = format!("/XObject << /{} << /Subtype /Image >> >>", "x".repeat(4097));
    assert!(
        open(&one_page(&long_name))
            .page_image_object_details(0)
            .is_err()
    );

    let inline = open_page(
        "/XObject << >>",
        b"BI /W 1 /H 1 /BPC 8 /CS /DeviceGray /D [0 1 0] ID \x00 EI",
        &[],
    );
    assert!(inline.page_image_object_details(0).is_err());

    let cyclic = open_page("/XObject 5 0 R", b"", &[text("5 0 R")]);
    assert!(cyclic.page_image_object_details(0).is_err());

    let mut chain = Vec::new();
    for number in 5..=21 {
        chain.push(text(&format!("{} 0 R", number + 1)));
    }
    chain.push(text("<< /Im << /Subtype /Image >> >>"));
    let deep = open_page("/XObject 5 0 R", b"", &chain);
    assert!(deep.page_image_object_details(0).is_err());
}

#[test]
fn bounded_xobject_resource_map() {
    let entries = (0..=4096)
        .map(|i| format!("/I{i} << /Subtype /Image >>"))
        .collect::<Vec<_>>()
        .join(" ");
    let doc = open(&one_page(&format!("/XObject << {entries} >>")));
    let error = doc
        .page_image_object_details(0)
        .expect_err("4097 entries exceed the cap");
    assert!(error.to_string().contains("4096"));

    let entries = (0..4096)
        .map(|i| format!("/I{i} << /Subtype /Image >>"))
        .collect::<Vec<_>>()
        .join(" ");
    let doc = open(&one_page(&format!("/XObject << {entries} >>")));
    assert_eq!(doc.page_image_object_details(0).expect("reads").len(), 4096);
}
