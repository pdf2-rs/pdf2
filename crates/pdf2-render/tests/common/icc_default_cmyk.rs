//! Shared real-document edits for the opt-in bundled CMYK proofs.

// Each integration-test crate uses a different subset of these helpers.
#![allow(dead_code)]

use std::path::{Path, PathBuf};

use pdf2::{Dictionary, Document, MutableDocument, Object, ObjectId, Stream};
use pdf2_render::{RenderOptions, RenderedPage, render_page_number};

pub const BUNDLED: &[u8] = include_bytes!("../../src/data/icc/CGATS001Compat-v2-micro.icc");

pub fn fixture(name: &str) -> Vec<u8> {
    read(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../tests/fixtures")
            .join(name),
    )
}

pub fn proof_fixture(name: &str) -> Vec<u8> {
    read(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures")
            .join(name),
    )
}

fn read(path: &PathBuf) -> Vec<u8> {
    std::fs::read(path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

pub fn render(bytes: Vec<u8>, page: usize) -> RenderedPage {
    let document = Document::open(bytes).expect("open proof document");
    render_page_number(&document, page, &RenderOptions::default()).expect("render proof page")
}

pub fn pixel(rendered: &RenderedPage, x: u32, y: u32) -> [u8; 4] {
    rendered.canvas.pixel(x, y).expect("pixel in bounds")
}

pub fn assert_same(left: &RenderedPage, right: &RenderedPage) {
    assert_eq!(
        (left.canvas.width(), left.canvas.height()),
        (right.canvas.width(), right.canvas.height())
    );
    assert_eq!(left.canvas.pixels(), right.canvas.pixels());
}

pub fn profile_stream() -> Object {
    let mut dict = Dictionary::new();
    dict.insert("N", Object::Integer(4));
    Object::Stream(Stream::new(dict, BUNDLED.to_vec()))
}

pub fn save(edit: MutableDocument) -> Vec<u8> {
    edit.save_incremental().expect("save proof document")
}

pub fn replace_profile(bytes: Vec<u8>, number: u32) -> Vec<u8> {
    let mut edit = MutableDocument::new(Document::open(bytes).expect("open proof"));
    edit.set_object(ObjectId::new(number, 0), profile_stream());
    save(edit)
}

pub fn explicit_image_profile(bytes: Vec<u8>, image_number: u32) -> Vec<u8> {
    let mut edit = MutableDocument::new(Document::open(bytes).expect("open proof"));
    let profile = edit.add_object(profile_stream());
    let id = ObjectId::new(image_number, 0);
    let Object::Stream(mut image) = edit.get_object(id).expect("image stream") else {
        panic!("image object is a stream");
    };
    image.dict_mut().insert(
        "ColorSpace",
        Object::Array(vec![Object::name("ICCBased"), Object::Reference(profile)]),
    );
    edit.set_object(id, Object::Stream(image));
    save(edit)
}

/// Add an explicit naive default, which must block both catalog and bundled
/// profiles and therefore provides a naive control under the new feature.
pub fn naive_default(bytes: Vec<u8>, page_number: u32) -> Vec<u8> {
    let mut edit = MutableDocument::new(Document::open(bytes).expect("open proof"));
    let page_id = ObjectId::new(page_number, 0);
    let mut page = edit
        .get_object(page_id)
        .expect("page object")
        .as_dict()
        .cloned()
        .expect("page dictionary");
    let mut resources = match page.get(b"Resources") {
        Some(value) => dictionary(&edit, value),
        None => Dictionary::new(),
    };
    let mut spaces = match resources.get(b"ColorSpace") {
        Some(value) => dictionary(&edit, value),
        None => Dictionary::new(),
    };
    spaces.insert("DefaultCMYK", Object::name("DeviceCMYK"));
    resources.insert("ColorSpace", Object::Dictionary(spaces));
    page.insert("Resources", Object::Dictionary(resources));
    edit.set_object(page_id, Object::Dictionary(page));
    save(edit)
}

/// A stream object body with its byte length computed from the payload.
pub fn pdf_stream(dictionary: &str, data: &[u8]) -> Vec<u8> {
    let mut out = format!("<< {dictionary} /Length {} >>\nstream\n", data.len()).into_bytes();
    out.extend_from_slice(data);
    out.extend_from_slice(b"\nendstream");
    out
}

/// A classic-xref document from object bodies numbered consecutively from one.
pub fn pdf_document(objects: &[Vec<u8>]) -> Vec<u8> {
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::with_capacity(objects.len());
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
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
            objects.len() + 1
        )
        .as_bytes(),
    );
    out
}

/// The distinct synthetic CMYK profile used by the output-intent proofs.
pub fn profile_a() -> Vec<u8> {
    let document = Document::open(proof_fixture("output-intent-proof.pdf")).expect("open profiles");
    document
        .stream_data(ObjectId::new(15, 0))
        .expect("synthetic CMYK profile")
}

fn dictionary(edit: &MutableDocument, object: &Object) -> Dictionary {
    match object {
        Object::Dictionary(dict) => dict.clone(),
        Object::Reference(id) => edit
            .get_object(*id)
            .expect("indirect dictionary")
            .as_dict()
            .cloned()
            .expect("dictionary object"),
        _ => panic!("expected a dictionary"),
    }
}
