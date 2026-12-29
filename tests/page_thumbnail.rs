//! Page `/Thumb` thumbnail reading, extraction, RGB authoring, clearing and
//! refusals across the reader, the editing overlay and the builder.

use miniz_oxide::deflate::compress_to_vec_zlib;
use pdf2::{Document, Error, MAX_THUMBNAIL_DIMENSION, MutableDocument, Object, Rect};

fn stream_body(dict: &str, data: &[u8]) -> Vec<u8> {
    let mut out = format!("<< /Length {} {dict} >>\nstream\n", data.len()).into_bytes();
    out.extend_from_slice(data);
    out.extend_from_slice(b"\nendstream");
    out
}

fn pdf_bodies(objects: &[Vec<u8>]) -> Vec<u8> {
    pdf_with_size(objects, objects.len() as i64 + 1)
}

fn pdf_with_size(objects: &[Vec<u8>], size: i64) -> Vec<u8> {
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n", index + 1).as_bytes());
        out.extend_from_slice(body);
        out.extend_from_slice(b"\nendobj\n");
    }
    let xref = out.len();
    out.extend_from_slice(format!("xref\n0 {}\n", objects.len() + 1).as_bytes());
    out.extend_from_slice(b"0000000000 65535 f \n");
    for offset in offsets {
        out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(
        format!("trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n").as_bytes(),
    );
    out
}

fn page_pdf(extra_page_entry: &str, body: Vec<u8>) -> Vec<u8> {
    pdf_bodies(&[
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] {extra_page_entry} >>")
            .into_bytes(),
        body,
    ])
}

fn rgb_pixels() -> [u8; 12] {
    [
        255, 0, 0, 0, 255, 0, // top row: red, green
        0, 0, 255, 255, 255, 255, // bottom row: blue, white
    ]
}

#[test]
fn reads_flate_and_dct_thumbnail_payloads() {
    let rgb = rgb_pixels();
    let flate = page_pdf(
        "/Thumb 4 0 R",
        stream_body(
            "/Type /XObject /Subtype /Image /Width 2 /Height 2 /BitsPerComponent 8 /ColorSpace /DeviceRGB /Filter /FlateDecode",
            &compress_to_vec_zlib(&rgb, 6),
        ),
    );
    let document = Document::open(flate).expect("opens");
    let thumbnail = document.page_thumbnail(0).expect("reads").expect("present");
    assert_eq!(thumbnail.width, 2);
    assert_eq!(thumbnail.height, 2);
    assert_eq!(thumbnail.bits_per_component, Some(8));
    assert_eq!(thumbnail.color_space.as_deref(), Some("DeviceRGB"));
    assert_eq!(thumbnail.filters, ["FlateDecode"]);
    assert_eq!(thumbnail.data, rgb);
    assert!(document.page_thumbnail(1).is_err());

    let jpeg = vec![0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x10, 0xFF, 0xD9];
    let dct = page_pdf(
        "/Thumb 4 0 R",
        stream_body(
            "/Type /XObject /Subtype /Image /Width 4 /Height 3 /BitsPerComponent 8 /ColorSpace /DeviceRGB /Filter /DCTDecode",
            &jpeg,
        ),
    );
    let document = Document::open(dct).expect("opens");
    let thumbnail = document.page_thumbnail(0).expect("reads").expect("present");
    assert_eq!(thumbnail.width, 4);
    assert_eq!(thumbnail.height, 3);
    assert_eq!(thumbnail.filters, ["DCTDecode"]);
    assert_eq!(thumbnail.data, jpeg, "the terminal codec payload is kept");

    let prefixed = page_pdf(
        "/Thumb 4 0 R",
        stream_body(
            "/Type /XObject /Subtype /Image /Width 4 /Height 3 /BitsPerComponent 8 /ColorSpace /DeviceRGB /Filter [/FlateDecode /DCTDecode]",
            &compress_to_vec_zlib(&jpeg, 6),
        ),
    );
    let document = Document::open(prefixed).expect("opens");
    let thumbnail = document.page_thumbnail(0).expect("reads").expect("present");
    assert_eq!(thumbnail.filters, ["FlateDecode", "DCTDecode"]);
    assert_eq!(thumbnail.data, jpeg, "Flate before DCT is unwound");

    let absent = Document::open(page_pdf("", Vec::new())).expect("opens");
    assert_eq!(absent.page_thumbnail(0).expect("reads"), None);
    let null = Document::open(page_pdf("/Thumb null", Vec::new())).expect("opens");
    assert_eq!(null.page_thumbnail(0).expect("reads"), None);
}

#[test]
fn refuses_non_image_streams_and_bad_thumbnail_dimensions() {
    let form = page_pdf(
        "/Thumb 4 0 R",
        stream_body("/Type /XObject /Subtype /Form /BBox [0 0 1 1]", b"q Q"),
    );
    assert!(
        Document::open(form)
            .expect("opens")
            .page_thumbnail(0)
            .is_err()
    );

    let no_dimensions = page_pdf("/Thumb 4 0 R", stream_body("/Subtype /Image", b"data"));
    assert!(
        Document::open(no_dimensions)
            .expect("opens")
            .page_thumbnail(0)
            .is_err()
    );

    for dict in [
        "/Subtype /Image /Width 0 /Height 2 /BitsPerComponent 8 /ColorSpace /DeviceRGB",
        "/Subtype /Image /Width 2 /Height -1 /BitsPerComponent 8 /ColorSpace /DeviceRGB",
        "/Subtype /Image /Width 70000 /Height 2 /BitsPerComponent 8 /ColorSpace /DeviceRGB",
        "/Subtype /Image /Width 2 /Height 2 /BitsPerComponent 0 /ColorSpace /DeviceRGB",
    ] {
        let bytes = page_pdf("/Thumb 4 0 R", stream_body(dict, b"data"));
        assert!(
            Document::open(bytes)
                .expect("opens")
                .page_thumbnail(0)
                .is_err(),
            "dict `{dict}` must be refused"
        );
    }

    let dictionary = page_pdf("/Thumb 4 0 R", b"<< /Type /Foo >>".to_vec());
    assert!(
        Document::open(dictionary)
            .expect("opens")
            .page_thumbnail(0)
            .is_err()
    );
}

#[test]
fn authors_reopens_and_clears_rgb_thumbnails() {
    let base = page_pdf("", Vec::new());
    let rgb = rgb_pixels();
    let mut edit = MutableDocument::new(Document::open(base.clone()).expect("opens"));
    edit.set_page_thumbnail(0, 2, 2, &rgb).expect("writes");

    let saved = edit.save_incremental().expect("saves");
    assert!(saved.starts_with(&base));
    let document = Document::open(&saved[..]).expect("reopens");
    let thumbnail = document.page_thumbnail(0).expect("reads").expect("present");
    assert_eq!(thumbnail.width, 2);
    assert_eq!(thumbnail.height, 2);
    assert_eq!(thumbnail.bits_per_component, Some(8));
    assert_eq!(thumbnail.color_space.as_deref(), Some("DeviceRGB"));
    assert_eq!(thumbnail.filters, ["FlateDecode"]);
    assert_eq!(thumbnail.data, rgb);

    let page_id = document.page(0).expect("page").id.expect("indirect page");
    let page = document.get_object(page_id).expect("page object");
    let Object::Reference(thumb_id) = page
        .as_dict()
        .and_then(|dict| dict.get(b"Thumb"))
        .expect("/Thumb")
    else {
        panic!("page /Thumb must be an indirect stream");
    };
    assert!(matches!(
        document.get_object(*thumb_id).expect("thumb stream"),
        Object::Stream(_)
    ));

    let mut edit = MutableDocument::new(Document::open(&saved[..]).expect("reopens"));
    edit.clear_page_thumbnail(0).expect("clears");
    let cleared = edit.save_incremental().expect("saves");
    let document = Document::open(&cleared[..]).expect("reopens");
    assert_eq!(document.page_thumbnail(0).expect("reads"), None);

    let mut noop = MutableDocument::new(Document::open(&cleared[..]).expect("reopens"));
    let next = noop.next_object();
    noop.clear_page_thumbnail(0)
        .expect("absent clear is a no-op");
    assert!(noop.changes().is_empty());
    assert_eq!(noop.next_object(), next);
}

#[test]
fn refuses_invalid_setter_inputs_atomically() {
    let base = page_pdf("", Vec::new());
    let rgb = rgb_pixels();
    let mut edit = MutableDocument::new(Document::open(base.clone()).expect("opens"));
    let next = edit.next_object();
    let invalid: [(u32, u32, &[u8]); 6] = [
        (0, 2, rgb.as_slice()),
        (2, 0, rgb.as_slice()),
        (MAX_THUMBNAIL_DIMENSION + 1, 1, &[]),
        (2, 2, &rgb[..11]),
        (2, 2, &[0_u8; 13]),
        (2, 2, rgb.as_slice()),
    ];
    for (index, (width, height, data)) in invalid.iter().enumerate() {
        let result = if index == 5 {
            edit.set_page_thumbnail(9, *width, *height, data)
        } else {
            edit.set_page_thumbnail(0, *width, *height, data)
        };
        assert!(result.is_err(), "case {index} must be refused");
        assert_eq!(edit.next_object(), next, "case {index} consumed no object");
        assert!(edit.changes().is_empty(), "case {index} left no changes");
        assert!(
            edit.save_incremental().expect("saves").starts_with(&base),
            "case {index} left the base intact"
        );
    }

    let direct = pdf_bodies(&[
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [<< /Type /Page /MediaBox [0 0 10 10] >>] /Count 1 >>".to_vec(),
    ]);
    let mut edit = MutableDocument::new(Document::open(direct).expect("opens"));
    assert!(edit.set_page_thumbnail(0, 2, 2, &rgb).is_err());
    assert!(edit.clear_page_thumbnail(0).is_err());

    let exhausted = pdf_with_size(
        &[
            b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
            b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>".to_vec(),
        ],
        4_294_967_296,
    );
    let mut edit = MutableDocument::new(Document::open(exhausted).expect("opens"));
    assert!(matches!(
        edit.set_page_thumbnail(0, 2, 2, &rgb),
        Err(Error::TooMany {
            what: "object numbers",
            ..
        })
    ));
    assert!(edit.changes().is_empty());
}

#[test]
fn builder_thumbnail_round_trips_and_linearized_refuses_it() {
    let rgb = rgb_pixels();
    let mut builder = Document::new();
    builder.add_page(Rect::new(0.0, 0.0, 100.0, 100.0), "");
    let before = builder.save().expect("saves");
    assert!(builder.set_page_thumbnail(0, 0, 2, &rgb).is_err());
    assert!(builder.set_page_thumbnail(0, 2, 2, &rgb[..11]).is_err());
    assert!(builder.set_page_thumbnail(1, 2, 2, &rgb).is_err());
    assert_eq!(
        builder.save().expect("saves"),
        before,
        "refusals leave builder"
    );

    builder.set_page_thumbnail(0, 2, 2, &rgb).expect("writes");
    let document = Document::open(builder.save().expect("saves")).expect("opens");
    let thumbnail = document.page_thumbnail(0).expect("reads").expect("present");
    assert_eq!(thumbnail.data, rgb);

    builder.clear_page_thumbnail(0).expect("clears");
    let document = Document::open(builder.save().expect("saves")).expect("opens");
    assert_eq!(document.page_thumbnail(0).expect("reads"), None);

    builder.set_page_thumbnail(0, 2, 2, &rgb).expect("writes");
    match builder.save_linearized() {
        Err(Error::Unsupported { what }) => assert_eq!(
            what,
            "linearized output with thumbnails requires a thumbnail hint table"
        ),
        other => panic!("expected linearized refusal, got {other:?}"),
    }
}
