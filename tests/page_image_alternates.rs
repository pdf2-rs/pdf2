//! Page image `/Alternates` entries (§8.9.5 Table 89): reading.

extern crate alloc;

use pdf2::{Document, ImageAlternate, ObjectId};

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

fn image_stream(alternates: &str) -> Vec<u8> {
    stream(
        &format!(
            "/Type /XObject /Subtype /Image /Width 1 /Height 1 \
             /BitsPerComponent 8 /ColorSpace /DeviceGray {alternates}"
        ),
        b"\x00",
    )
}

fn open_alternates(alternates: &str, extra: &[Vec<u8>]) -> Document {
    open_page(
        &format!("/XObject << /Im << /Subtype /Image /Alternates {alternates} >> >>"),
        b"",
        extra,
    )
}

fn alternate(image: u32, default_for_printing: bool, optional_content: &[u32]) -> ImageAlternate {
    ImageAlternate {
        image: Some(ObjectId::new(image, 0)),
        direct: false,
        default_for_printing,
        optional_content: optional_content
            .iter()
            .map(|number| ObjectId::new(*number, 0))
            .collect(),
    }
}

#[test]
fn reads_alternate_entries_defaults_and_optional_content() {
    let doc = open(&pdf(&[
        text("<< /Type /Catalog /Pages 2 0 R >>"),
        text("<< /Type /Pages /Kids [3 0 R] /Count 1 >>"),
        text(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Resources \
             << /XObject << /Im1 5 0 R /Im2 6 0 R /Form 7 0 R /Bad 42 \
             /NullAlts 14 0 R >> >> >>",
        ),
        stream("", b""),
        stream(
            "/Type /XObject /Subtype /Image /Width 1 /Height 1 /BitsPerComponent 8 \
             /ColorSpace /DeviceGray /Alternates [8 0 R 9 0 R 10 0 R]",
            b"\x00",
        ),
        stream(
            "/Type /XObject /Subtype /Image /Width 1 /Height 1 /BitsPerComponent 8 \
             /ColorSpace /DeviceGray",
            b"\x01",
        ),
        stream("/Type /XObject /Subtype /Form /BBox [0 0 1 1]", b"q Q"),
        text("<< /Image 11 0 R /DefaultForPrinting true /OC 12 0 R >>"),
        text("<< /Image 11 0 R /OC [12 0 R 13 0 R] >>"),
        text("<< /Image 11 0 R >>"),
        stream(
            "/Type /XObject /Subtype /Image /Width 1 /Height 1 /BitsPerComponent 8 \
             /ColorSpace /DeviceGray",
            b"\x02",
        ),
        text("<< /Type /OCG /Name (A) >>"),
        text("<< /Type /OCMD /OCGs [12 0 R] /P /AnyOn >>"),
        stream(
            "/Type /XObject /Subtype /Image /Width 1 /Height 1 /BitsPerComponent 8 \
             /ColorSpace /DeviceGray /Alternates null",
            b"\x03",
        ),
    ]));
    let images = doc.page_images(0).expect("images");
    let entries = doc.page_image_alternates(0).expect("alternates");
    assert_eq!(entries.len(), images.len());
    for (entry, image) in entries.iter().zip(&images) {
        assert_eq!(entry.name, image.name);
        assert_eq!(entry.object, image.object);
        assert_eq!(entry.inline, image.inline);
    }
    assert_eq!(entries.len(), 3);
    assert_eq!(entries[0].name.as_deref(), Some("Im1"));
    assert_eq!(entries[0].object, Some(ObjectId::new(5, 0)));
    assert_eq!(
        entries[0].alternates,
        alloc::vec![
            ImageAlternate {
                image: Some(ObjectId::new(11, 0)),
                direct: false,
                default_for_printing: true,
                optional_content: alloc::vec![ObjectId::new(12, 0)],
            },
            ImageAlternate {
                image: Some(ObjectId::new(11, 0)),
                direct: false,
                default_for_printing: false,
                optional_content: alloc::vec![ObjectId::new(12, 0), ObjectId::new(13, 0)],
            },
            ImageAlternate {
                image: Some(ObjectId::new(11, 0)),
                direct: false,
                default_for_printing: false,
                optional_content: Vec::new(),
            },
        ]
    );
    assert_eq!(entries[1].name.as_deref(), Some("Im2"));
    assert!(entries[1].alternates.is_empty());
    assert_eq!(entries[2].name.as_deref(), Some("NullAlts"));
    assert!(entries[2].alternates.is_empty());

    assert!(doc.page_image_alternates(1).is_err());
    let absent = open_page("/Font << >>", b"", &[]);
    assert!(absent.page_image_alternates(0).expect("absent").is_empty());
}

#[test]
fn aligns_with_page_images_and_inline_images_report_none() {
    let doc = open_page(
        "/XObject << /Im << /Subtype /Image /Alternates [ << /Image 5 0 R >> ] >> >>",
        b"q /Im Do Q\n\
          BI /W 1 /H 1 /BPC 8 /CS /DeviceGray ID \x00 EI\n",
        &[image_stream("")],
    );
    let images = doc.page_images(0).expect("images");
    let entries = doc.page_image_alternates(0).expect("alternates");
    assert_eq!(entries.len(), images.len());
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[0].name.as_deref(), Some("Im"));
    assert!(!entries[0].inline);
    assert_eq!(entries[0].alternates, alloc::vec![alternate(5, false, &[])]);
    assert!(entries[1].name.is_none());
    assert!(entries[1].inline);
    assert!(entries[1].alternates.is_empty());
}

#[test]
fn refuses_malformed_alternates_and_enforces_caps() {
    let image = image_stream("");
    for alternates in [
        "42",
        "[42]",
        "[<< >>]",
        "[<< /Image 42 >>]",
        "[<< /Image 5 0 R /DefaultForPrinting 1 >>]",
        "[<< /Image 5 0 R /OC << /Type /OCG >> >>]",
        "[<< /Image 5 0 R /OC [<< /Type /OCG >>] >>]",
    ] {
        assert!(
            open_alternates(alternates, std::slice::from_ref(&image))
                .page_image_alternates(0)
                .is_err(),
            "{alternates}"
        );
    }
    let wrong_type = text("<< /Type /NotAnOCG >>");
    assert!(
        open_alternates(
            "[<< /Image 5 0 R /OC 6 0 R >>]",
            &[image.clone(), wrong_type],
        )
        .page_image_alternates(0)
        .is_err()
    );
    let cyclic = text("6 0 R");
    assert!(
        open_alternates("[<< /Image 5 0 R /OC 6 0 R >>]", &[image.clone(), cyclic],)
            .page_image_alternates(0)
            .is_err()
    );
    let form = stream("/Type /XObject /Subtype /Form /BBox [0 0 1 1]", b"q Q");
    assert!(
        open_alternates("[<< /Image 5 0 R >>]", &[form])
            .page_image_alternates(0)
            .is_err()
    );
    let ocg = text("<< /Type /OCG /Name (A) >>");
    assert!(
        open_alternates("[<< /Image 5 0 R >>]", &[ocg])
            .page_image_alternates(0)
            .is_err()
    );
    assert!(
        open_alternates(
            "[<< /Image 5 0 R /OC [7 0 R] >>]",
            &[image.clone(), text("<< /Type /OCG >>")],
        )
        .page_image_alternates(0)
        .is_err(),
        "missing /OC target"
    );
    let nested = format!(
        "[<< /Image 5 0 R /OC [{items}] >>]",
        items = "<</Type /OCG>>"
    );
    assert!(
        open_alternates(&nested, std::slice::from_ref(&image))
            .page_image_alternates(0)
            .is_err()
    );

    let entries = (0..=4096)
        .map(|index| format!("{} 0 R", index + 10))
        .collect::<Vec<_>>()
        .join(" ");
    let error = open_alternates(&format!("[{entries}]"), &[])
        .page_image_alternates(0)
        .expect_err("4097 alternates exceed the cap");
    assert!(error.to_string().contains("4096"));

    let keys = (0..4096)
        .map(|index| format!("/K{index} 1"))
        .collect::<Vec<_>>()
        .join(" ");
    let error = open_alternates(
        &format!("[<< /Image 5 0 R {keys} >>]"),
        std::slice::from_ref(&image),
    )
    .page_image_alternates(0)
    .expect_err("4098 dictionary entries exceed the cap");
    assert!(error.to_string().contains("4096"));

    let refs = (0..=4096).map(|_| "6 0 R").collect::<Vec<_>>().join(" ");
    let error = open_alternates(
        &format!("[<< /Image 5 0 R /OC [{refs}] >>]"),
        &[image.clone(), text("<< /Type /OCG /Name (A) >>")],
    )
    .page_image_alternates(0)
    .expect_err("4097 /OC entries exceed the cap");
    assert!(error.to_string().contains("4096"));

    let entries = (0..4096)
        .map(|_| "<< /Image 5 0 R >>")
        .collect::<Vec<_>>()
        .join(" ");
    let doc = open_alternates(&format!("[{entries}]"), &[image]);
    assert_eq!(
        doc.page_image_alternates(0)
            .expect("4096 alternates fit")
            .len(),
        1
    );
    assert_eq!(doc.page_image_alternates(0).expect("reads").len(), 1);
    assert_eq!(
        doc.page_image_alternates(0).expect("reads")[0]
            .alternates
            .len(),
        4096
    );
}
