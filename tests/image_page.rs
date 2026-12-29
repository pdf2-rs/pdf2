//! Image-page authoring: RGB8, Gray8 and JPEG pages round-trip through the
//! builder and the incremental overlay with their XObject, content and
//! resource entries intact.

#![cfg(feature = "std")]

use pdf2::{
    Document, DocumentBuilder, Error, ImageFormat, ImagePage, MAX_IMAGE_DIMENSION, MutableDocument,
    Object, ObjectId, Rect, Stream,
};

const TEXT: &[u8] = include_bytes!("fixtures/text.pdf");
const XMP_LIMIT: usize = 1 << 20;

fn rgb_pixels() -> [u8; 12] {
    [
        255, 0, 0, 0, 255, 0, // top row: red, green
        0, 0, 255, 255, 255, 255, // bottom row: blue, white
    ]
}

fn gray_pixels() -> [u8; 4] {
    [0, 85, 170, 255]
}

/// A minimal JPEG carrying an SOI, one SOF0 frame and EOI.
fn jpeg_frame(width: u16, height: u16, components: u8) -> Vec<u8> {
    let length = 8_u16 + 3 * u16::from(components);
    let mut out = vec![0xFF, 0xD8, 0xFF, 0xC0];
    out.extend_from_slice(&length.to_be_bytes());
    out.push(8);
    out.extend_from_slice(&height.to_be_bytes());
    out.extend_from_slice(&width.to_be_bytes());
    out.push(components);
    out.extend(core::iter::repeat_n(0_u8, usize::from(components) * 3));
    out.extend_from_slice(&[0xFF, 0xD9]);
    out
}

fn image_xobject(document: &Document, page: &pdf2::Page) -> (ObjectId, Stream) {
    let resources = page.resources.as_ref().expect("page resources");
    let Some(Object::Dictionary(xobjects)) = resources.get(b"XObject") else {
        panic!("page has no /XObject dictionary: {resources:?}");
    };
    let Some(Object::Reference(id)) = xobjects.get(b"Im0") else {
        panic!("page has no /Im0 reference: {xobjects:?}");
    };
    let stream = document.stream(*id).expect("image stream");
    (*id, stream)
}

fn assert_image_dict(stream: &Stream, width: i64, height: i64, colours: &str, filter: &str) {
    let dict = stream.dict();
    assert_eq!(dict.get(b"Type"), Some(&Object::name("XObject")));
    assert_eq!(dict.get(b"Subtype"), Some(&Object::name("Image")));
    assert_eq!(dict.get(b"Width"), Some(&Object::Integer(width)));
    assert_eq!(dict.get(b"Height"), Some(&Object::Integer(height)));
    assert_eq!(dict.get(b"ColorSpace"), Some(&Object::name(colours)));
    assert_eq!(dict.get(b"BitsPerComponent"), Some(&Object::Integer(8)));
    assert_eq!(dict.get(b"Filter"), Some(&Object::name(filter)));
}

fn page_content(document: &Document, page: &pdf2::Page) -> String {
    String::from_utf8(document.page_content(page).expect("page content")).expect("UTF-8 content")
}

#[test]
fn builder_authors_rgb_gray_and_jpeg_image_pages() {
    let rgb = rgb_pixels();
    let gray = gray_pixels();
    let jpeg_rgb = jpeg_frame(3, 2, 3);
    let jpeg_gray = jpeg_frame(1, 1, 1);
    let jpeg_cmyk = jpeg_frame(1, 1, 4);
    let mut builder = DocumentBuilder::new();
    let first = builder
        .add_image_page(
            Rect::new(0.0, 0.0, 200.0, 200.0),
            &ImagePage::new(ImageFormat::Rgb8, 2, 2, &rgb)
                .with_placement(Rect::new(10.0, 20.0, 110.0, 120.0)),
        )
        .expect("RGB page");
    let second = builder
        .add_image_page(
            Rect::new(0.0, 0.0, 50.0, 40.0),
            &ImagePage::new(ImageFormat::Gray8, 2, 2, &gray),
        )
        .expect("gray page");
    let third = builder
        .add_image_page(
            Rect::new(0.0, 0.0, 30.0, 30.0),
            &ImagePage::new(ImageFormat::Jpeg, 3, 2, &jpeg_rgb),
        )
        .expect("RGB JPEG page");
    let fourth = builder
        .add_image_page(
            Rect::new(0.0, 0.0, 30.0, 30.0),
            &ImagePage::new(ImageFormat::Jpeg, 1, 1, &jpeg_gray),
        )
        .expect("gray JPEG page");
    let fifth = builder
        .add_image_page(
            Rect::new(0.0, 0.0, 30.0, 30.0),
            &ImagePage::new(ImageFormat::Jpeg, 1, 1, &jpeg_cmyk),
        )
        .expect("CMYK JPEG page");
    assert!(first < second && second < third && third < fourth && fourth < fifth);
    assert_eq!(builder.page_count(), 5);

    let bytes = builder.save().expect("save");
    let document = Document::open(&bytes[..]).expect("reopen");
    assert_eq!(document.page_count().expect("page count"), 5);

    let page = document.page(0).expect("RGB page");
    assert_eq!(page.media_box, Some(Rect::new(0.0, 0.0, 200.0, 200.0)));
    let (rgb_id, stream) = image_xobject(&document, &page);
    assert_image_dict(&stream, 2, 2, "DeviceRGB", "FlateDecode");
    assert_eq!(
        document.decode_stream(&stream).expect("inflate RGB"),
        rgb.as_slice()
    );
    let content = page_content(&document, &page);
    assert!(content.contains("/Im0 Do"), "{content}");
    assert!(
        content.contains("100.0000 0 0 100.0000 10.0000 20.0000 cm"),
        "placement CTM: {content}"
    );
    assert!(rgb_id.number > 2);

    let page = document.page(1).expect("gray page");
    assert_eq!(page.media_box, Some(Rect::new(0.0, 0.0, 50.0, 40.0)));
    let (_, stream) = image_xobject(&document, &page);
    assert_image_dict(&stream, 2, 2, "DeviceGray", "FlateDecode");
    assert_eq!(
        document.decode_stream(&stream).expect("inflate gray"),
        gray.as_slice()
    );
    let content = page_content(&document, &page);
    assert!(
        content.contains("50.0000 0 0 40.0000 0.0000 0.0000 cm"),
        "default placement fills the media box: {content}"
    );

    for (index, colours, width, height, jpeg) in [
        (2, "DeviceRGB", 3, 2, jpeg_rgb.as_slice()),
        (3, "DeviceGray", 1, 1, jpeg_gray.as_slice()),
        (4, "DeviceCMYK", 1, 1, jpeg_cmyk.as_slice()),
    ] {
        let page = document.page(index).expect("JPEG page");
        let (id, stream) = image_xobject(&document, &page);
        assert_image_dict(&stream, width, height, colours, "DCTDecode");
        assert_eq!(
            document.stream_bytes(id).expect("raw JPEG bytes"),
            jpeg,
            "JPEG bytes are embedded unchanged"
        );
    }
}

#[test]
fn builder_image_page_refusals_leave_the_builder_unchanged() {
    let rgb = rgb_pixels();
    let mut builder = DocumentBuilder::new();
    builder
        .add_image_page(
            Rect::new(0.0, 0.0, 100.0, 100.0),
            &ImagePage::new(ImageFormat::Rgb8, 2, 2, &rgb),
        )
        .expect("valid page");
    let before = builder.save().expect("save before refusals");

    let valid = ImagePage::new(ImageFormat::Rgb8, 2, 2, &rgb);
    assert!(
        builder
            .add_image_page(Rect::new(0.0, 0.0, 0.0, 100.0), &valid)
            .is_err(),
        "zero-width media box"
    );
    assert!(
        builder
            .add_image_page(
                Rect::new(0.0, 0.0, 100.0, 100.0),
                &valid.with_placement(Rect::new(0.0, 0.0, 0.0, 10.0))
            )
            .is_err(),
        "zero-width placement"
    );
    assert!(
        builder
            .add_image_page(
                Rect::new(0.0, 0.0, 100.0, 100.0),
                &ImagePage::new(ImageFormat::Rgb8, 0, 2, &rgb)
            )
            .is_err(),
        "zero width"
    );
    assert!(
        builder
            .add_image_page(
                Rect::new(0.0, 0.0, 100.0, 100.0),
                &ImagePage::new(ImageFormat::Rgb8, 2, 2, &rgb[..11]),
            )
            .is_err(),
        "short RGB data"
    );
    assert!(
        builder
            .add_image_page(
                Rect::new(0.0, 0.0, 100.0, 100.0),
                &ImagePage::new(ImageFormat::Gray8, 2, 2, &rgb[..3]),
            )
            .is_err(),
        "long gray data"
    );
    assert!(
        builder
            .add_image_page(
                Rect::new(0.0, 0.0, 100.0, 100.0),
                &ImagePage::new(ImageFormat::Jpeg, 1, 1, &[]),
            )
            .is_err(),
        "empty JPEG data"
    );
    let too_wide = ImagePage::new(ImageFormat::Jpeg, MAX_IMAGE_DIMENSION + 1, 1, &[0xFF, 0xD8]);
    assert!(
        builder
            .add_image_page(Rect::new(0.0, 0.0, 100.0, 100.0), &too_wide)
            .is_err(),
        "width over the 16-bit limit"
    );
    assert_eq!(builder.page_count(), 1);
    assert_eq!(builder.save().expect("save after refusals"), before);
}

#[test]
fn builder_save_refusal_preserves_the_authored_image_page() {
    let rgb = rgb_pixels();
    let mut builder = DocumentBuilder::new();
    builder
        .add_image_page(
            Rect::new(0.0, 0.0, 100.0, 100.0),
            &ImagePage::new(ImageFormat::Rgb8, 2, 2, &rgb),
        )
        .expect("image page");
    let before = builder.save().expect("save");
    builder.set_metadata(vec![b' '; XMP_LIMIT + 1]);
    assert!(matches!(
        builder.save(),
        Err(Error::TooMany {
            what: "XMP metadata bytes",
            limit: XMP_LIMIT
        })
    ));
    builder.set_metadata(pdf2::writer::XMP_PACKET);
    assert_eq!(
        builder.save().expect("save after restoring metadata"),
        before
    );
}

#[test]
fn opened_document_add_image_page_appends_incrementally_and_preserves_pages() {
    let base = Document::open(TEXT).expect("open text.pdf");
    let before_pages = base.page_count().expect("pages");
    let first_text = base
        .extract_text(&base.page(0).expect("first page"))
        .expect("text");
    let mut edit = MutableDocument::new(base);
    let gray = gray_pixels();
    let page_id = edit
        .add_image_page(
            Rect::new(0.0, 0.0, 120.0, 160.0),
            &ImagePage::new(ImageFormat::Gray8, 2, 2, &gray)
                .with_placement(Rect::new(10.0, 20.0, 90.0, 140.0)),
        )
        .expect("image page");
    assert!(page_id.number > 0);
    assert_eq!(edit.page_count().expect("edited count"), before_pages + 1);
    assert_eq!(edit.base().page_count().expect("base count"), before_pages);

    let saved = edit.save_incremental().expect("save incremental");
    assert!(saved.starts_with(TEXT), "an update appends to the base");
    let reopened = Document::open(&saved[..]).expect("reopen");
    assert_eq!(
        reopened.page_count().expect("reopened count"),
        before_pages + 1
    );
    assert_eq!(
        reopened
            .extract_text(&reopened.page(0).expect("first page"))
            .expect("first text"),
        first_text
    );
    let added = reopened.page(before_pages).expect("added page");
    assert_eq!(added.media_box, Some(Rect::new(0.0, 0.0, 120.0, 160.0)));
    let (_, stream) = image_xobject(&reopened, &added);
    assert_image_dict(&stream, 2, 2, "DeviceGray", "FlateDecode");
    assert_eq!(
        reopened.decode_stream(&stream).expect("inflate"),
        gray.as_slice()
    );
    let content = page_content(&reopened, &added);
    assert!(content.contains("/Im0 Do"), "{content}");
    assert!(
        content.contains("80.0000 0 0 120.0000 10.0000 20.0000 cm"),
        "placement CTM: {content}"
    );
}

#[test]
fn opened_document_add_image_page_refusals_leave_the_edit_unchanged() {
    let base = Document::open(TEXT).expect("open");
    let pages = base.page_count().expect("pages");
    let mut edit = MutableDocument::new(base);
    let next_before = edit.next_object();
    let rgb = rgb_pixels();

    assert!(
        edit.add_image_page(
            Rect::new(0.0, 0.0, 0.0, 100.0),
            &ImagePage::new(ImageFormat::Rgb8, 2, 2, &rgb),
        )
        .is_err(),
        "a non-positive media box is refused"
    );
    assert!(
        edit.add_image_page(
            Rect::new(0.0, 0.0, 100.0, 100.0),
            &ImagePage::new(ImageFormat::Rgb8, 2, 2, &rgb).with_placement(Rect::new(
                0.0,
                f64::NAN,
                10.0,
                10.0
            )),
        )
        .is_err(),
        "a non-finite placement is refused"
    );
    assert!(
        edit.add_image_page(
            Rect::new(0.0, 0.0, 100.0, 100.0),
            &ImagePage::new(ImageFormat::Rgb8, 2, 2, &rgb[..10]),
        )
        .is_err(),
        "a short RGB body is refused"
    );
    assert!(
        edit.add_image_page(
            Rect::new(0.0, 0.0, 100.0, 100.0),
            &ImagePage::new(ImageFormat::Gray8, 2, 2, &[0, 1, 2]),
        )
        .is_err(),
        "a short gray body is refused"
    );
    assert!(
        edit.add_image_page(
            Rect::new(0.0, 0.0, 100.0, 100.0),
            &ImagePage::new(ImageFormat::Jpeg, 1, 1, &[]),
        )
        .is_err(),
        "empty JPEG data is refused"
    );
    assert_eq!(edit.page_count().expect("count"), pages);
    assert!(edit.changes().is_empty(), "refusals change nothing");
    assert_eq!(edit.next_object(), next_before, "no number was consumed");

    let mut edit = MutableDocument::new(Document::open(TEXT).expect("open"));
    let next_before = edit.next_object();
    edit.base().set_page_limit(pages);
    let limit_error = edit
        .add_image_page(
            Rect::new(0.0, 0.0, 100.0, 100.0),
            &ImagePage::new(ImageFormat::Rgb8, 2, 2, &rgb),
        )
        .expect_err("the page ceiling is enforced");
    match limit_error {
        Error::TooMany { what, limit } => {
            assert_eq!(what, "the page tree");
            assert_eq!(limit, pages);
        }
        other => panic!("expected Error::TooMany, got {other:?}"),
    }
    assert_eq!(edit.page_count().expect("count"), pages);
    assert!(edit.changes().is_empty(), "the ceiling refusal is atomic");
    assert_eq!(edit.next_object(), next_before, "no number was consumed");
}

#[test]
fn opened_document_image_page_save_refusal_leaves_the_edit_unchanged() {
    let rgb = rgb_pixels();
    let mut edit = MutableDocument::new(Document::open(TEXT).expect("open"));
    edit.add_image_page(
        Rect::new(0.0, 0.0, 100.0, 100.0),
        &ImagePage::new(ImageFormat::Rgb8, 2, 2, &rgb),
    )
    .expect("image page");
    edit.base().set_object_limit(1);
    let before = edit.changes().clone();
    let error = edit
        .save_incremental()
        .expect_err("the write ceiling refuses the save");
    match error {
        Error::TooMany { what, limit } => {
            assert_eq!(what, "the number of objects an update writes");
            assert_eq!(limit, 1);
        }
        other => panic!("expected Error::TooMany, got {other:?}"),
    }
    assert_eq!(edit.changes(), &before, "a refused save changes nothing");
    edit.base().set_object_limit(pdf2::DEFAULT_OBJECT_LIMIT);
    let saved = edit
        .save_incremental()
        .expect("save after raising the ceiling");
    let reopened = Document::open(&saved[..]).expect("reopen");
    assert_eq!(reopened.page_count().expect("pages"), 2);
    let added = reopened.page(1).expect("added page");
    let (_, stream) = image_xobject(&reopened, &added);
    assert_eq!(
        reopened.decode_stream(&stream).expect("inflate"),
        rgb.as_slice()
    );
}

#[test]
fn encrypted_base_add_image_page_round_trips_through_incremental_save() {
    const ENCRYPTED: &[u8] = include_bytes!("fixtures/encrypted-r6.pdf");
    let base = Document::open_with_password(ENCRYPTED, b"user").expect("encrypted open");
    let pages = base.page_count().expect("pages");
    let mut edit = MutableDocument::new(base);
    let rgb = rgb_pixels();
    edit.add_image_page(
        Rect::new(0.0, 0.0, 100.0, 100.0),
        &ImagePage::new(ImageFormat::Rgb8, 2, 2, &rgb),
    )
    .expect("image page");
    let saved = edit.save_incremental().expect("save");
    assert!(saved.starts_with(ENCRYPTED));
    let appended = &saved[ENCRYPTED.len()..];
    assert!(
        !appended.windows(rgb.len()).any(|window| window == rgb),
        "the appended image stream is encrypted on disk"
    );
    let reopened = Document::open_with_password(&saved[..], b"user").expect("reopen encrypted");
    assert_eq!(reopened.page_count().expect("count"), pages + 1);
    let added = reopened.page(pages).expect("added page");
    let (_, stream) = image_xobject(&reopened, &added);
    assert_image_dict(&stream, 2, 2, "DeviceRGB", "FlateDecode");
    assert_eq!(
        reopened.decode_stream(&stream).expect("decrypted inflate"),
        rgb.as_slice()
    );
}
