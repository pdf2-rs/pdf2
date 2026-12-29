use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

use pdf2::{Document, Object, ObjectId};

fn binary() -> Command {
    Command::new(env!("CARGO_BIN_EXE_pdf2"))
}

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures")
        .join(name)
}

struct Temp(PathBuf);

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn temp_path(extension: &str) -> Temp {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let mut path = std::env::temp_dir();
    path.push(format!(
        "pdf2-cli-add-image-page-{}-{}.{extension}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    Temp(path)
}

fn write_temp(extension: &str, bytes: &[u8]) -> Temp {
    let path = temp_path(extension);
    std::fs::write(&path.0, bytes).expect("write temp");
    path
}

fn run(args: &[&str]) -> std::process::Output {
    binary().args(args).output().expect("spawn pdf2")
}

fn assert_image(
    document: &Document,
    page: &pdf2::Page,
    colours: &str,
    filters: &str,
) -> (ObjectId, pdf2::Stream) {
    let resources = page.resources.as_ref().expect("page resources");
    let Some(Object::Dictionary(xobjects)) = resources.get(b"XObject") else {
        panic!("page has no /XObject: {resources:?}");
    };
    let Some(Object::Reference(id)) = xobjects.get(b"Im0") else {
        panic!("page has no /Im0: {xobjects:?}");
    };
    let stream = document.stream(*id).expect("image stream");
    let dict = stream.dict();
    assert_eq!(dict.get(b"Subtype"), Some(&Object::name("Image")));
    assert_eq!(dict.get(b"ColorSpace"), Some(&Object::name(colours)));
    assert_eq!(dict.get(b"Filter"), Some(&Object::name(filters)));
    assert_eq!(dict.get(b"BitsPerComponent"), Some(&Object::Integer(8)));
    (*id, stream)
}

const RGB: [u8; 12] = [
    255, 0, 0, 0, 255, 0, // top row: red, green
    0, 0, 255, 255, 255, 255, // bottom row: blue, white
];

#[test]
fn add_image_page_appends_rgb_with_placement() {
    let image = write_temp("rgb", &RGB);
    let out = temp_path("pdf");
    let output = run(&[
        "add-image-page",
        fixture("text.pdf").to_str().expect("utf-8"),
        "--image",
        image.0.to_str().expect("utf-8"),
        "--format",
        "rgb",
        "--width",
        "2",
        "--height",
        "2",
        "--rect",
        "10,20,100,100",
        "--out",
        out.0.to_str().expect("utf-8"),
    ]);
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let saved = std::fs::read(&out.0).expect("read output");
    assert!(saved.starts_with(&std::fs::read(fixture("text.pdf")).expect("fixture")));
    let document = Document::open(&saved[..]).expect("reopen");
    assert_eq!(document.page_count().expect("pages"), 2);
    let added = document.page(1).expect("added page");
    assert_eq!(
        added.media_box.map(|rect| (rect.width(), rect.height())),
        Some((612.0, 792.0))
    );
    let (_, stream) = assert_image(&document, &added, "DeviceRGB", "FlateDecode");
    assert_eq!(stream.dict().get(b"Width"), Some(&Object::Integer(2)));
    assert_eq!(stream.dict().get(b"Height"), Some(&Object::Integer(2)));
    assert_eq!(
        document.decode_stream(&stream).expect("inflate"),
        RGB.as_slice()
    );
    let content =
        String::from_utf8(document.page_content(&added).expect("content")).expect("UTF-8");
    assert!(content.contains("/Im0 Do"), "{content}");
    assert!(
        content.contains("100.0000 0 0 100.0000 10.0000 20.0000 cm"),
        "rect x,y,w,h becomes the placement CTM: {content}"
    );
    let first = document.page(0).expect("original page");
    assert!(
        document
            .extract_text(&first)
            .expect("extract original")
            .contains("Hello, PDF 2.0")
    );
}

#[test]
fn add_image_page_appends_gray_filling_the_page() {
    let gray = [0_u8, 85, 170, 255];
    let image = write_temp("gray", &gray);
    let out = temp_path("pdf");
    let output = run(&[
        "add-image-page",
        fixture("text.pdf").to_str().expect("utf-8"),
        "--image",
        image.0.to_str().expect("utf-8"),
        "--format",
        "gray",
        "--width",
        "2",
        "--height",
        "2",
        "--out",
        out.0.to_str().expect("utf-8"),
    ]);
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let saved = std::fs::read(&out.0).expect("read output");
    let document = Document::open(&saved[..]).expect("reopen");
    let added = document.page(1).expect("added page");
    let (_, stream) = assert_image(&document, &added, "DeviceGray", "FlateDecode");
    assert_eq!(
        document.decode_stream(&stream).expect("inflate"),
        gray.as_slice()
    );
    let content =
        String::from_utf8(document.page_content(&added).expect("content")).expect("UTF-8");
    assert!(
        content.contains("612.0000 0 0 792.0000 0.0000 0.0000 cm"),
        "no --rect fills the media box: {content}"
    );
}

#[test]
fn add_image_page_embeds_jpeg_bytes_unchanged() {
    let source = std::fs::read(fixture("cmyk-jpeg.pdf")).expect("fixture");
    let source = Document::open(&source[..]).expect("open source");
    let jpeg = source
        .stream_bytes(ObjectId::new(5, 0))
        .expect("raw JPEG bytes");
    let image = write_temp("jpg", &jpeg);
    let out = temp_path("pdf");
    let output = run(&[
        "add-image-page",
        fixture("text.pdf").to_str().expect("utf-8"),
        "--image",
        image.0.to_str().expect("utf-8"),
        "--format",
        "jpeg",
        "--width",
        "16",
        "--height",
        "16",
        "--out",
        out.0.to_str().expect("utf-8"),
    ]);
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let saved = std::fs::read(&out.0).expect("read output");
    let document = Document::open(&saved[..]).expect("reopen");
    let added = document.page(1).expect("added page");
    let (id, stream) = assert_image(&document, &added, "DeviceCMYK", "DCTDecode");
    assert_eq!(stream.dict().get(b"Width"), Some(&Object::Integer(16)));
    assert_eq!(stream.dict().get(b"Height"), Some(&Object::Integer(16)));
    assert_eq!(
        document.stream_bytes(id).expect("stored JPEG"),
        jpeg,
        "JPEG bytes are embedded unchanged"
    );
}

#[test]
fn add_image_page_refusals_leave_out_unwritten() {
    let out = temp_path("pdf");
    let document = fixture("text.pdf");
    let document = document.to_str().expect("utf-8");
    let out_path = out.0.to_str().expect("utf-8");
    let rgb = write_temp("rgb", &RGB);
    let rgb_path = rgb.0.to_str().expect("utf-8");

    let missing = run(&[
        "add-image-page",
        document,
        "--format",
        "rgb",
        "--width",
        "2",
        "--height",
        "2",
        "--out",
        out_path,
    ]);
    assert_eq!(missing.status.code(), Some(1));
    assert!(!out.0.exists());

    let bad_format = run(&[
        "add-image-page",
        document,
        "--image",
        rgb_path,
        "--format",
        "cmyk",
        "--width",
        "2",
        "--height",
        "2",
        "--out",
        out_path,
    ]);
    assert_eq!(bad_format.status.code(), Some(1));
    assert!(!out.0.exists());

    let zero_width = run(&[
        "add-image-page",
        document,
        "--image",
        rgb_path,
        "--format",
        "rgb",
        "--width",
        "0",
        "--height",
        "2",
        "--out",
        out_path,
    ]);
    assert_eq!(zero_width.status.code(), Some(1));
    assert!(!out.0.exists());

    let bad_rect = run(&[
        "add-image-page",
        document,
        "--image",
        rgb_path,
        "--format",
        "rgb",
        "--width",
        "2",
        "--height",
        "2",
        "--rect",
        "10,20,0,100",
        "--out",
        out_path,
    ]);
    assert_eq!(bad_rect.status.code(), Some(1));
    assert!(!out.0.exists());

    let short = write_temp("rgb", &RGB[..11]);
    let short_length = run(&[
        "add-image-page",
        document,
        "--image",
        short.0.to_str().expect("utf-8"),
        "--format",
        "rgb",
        "--width",
        "2",
        "--height",
        "2",
        "--out",
        out_path,
    ]);
    assert_eq!(short_length.status.code(), Some(2));
    assert!(!out.0.exists());

    let missing_image = run(&[
        "add-image-page",
        document,
        "--image",
        out_path,
        "--format",
        "gray",
        "--width",
        "2",
        "--height",
        "2",
        "--out",
        out_path,
    ]);
    assert_eq!(missing_image.status.code(), Some(2));
    assert!(!out.0.exists());
}
