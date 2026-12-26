//! `/DCTDecode`: the JPEG decoder, behind the `dct` feature.
//!
//! What is proven here: a four-component (CMYK) JPEG is un-inverted as PDF 7.4.8
//! requires and converted with the multiplicative rule, quadrants exact; and the
//! corpus page whose image is CMYK draws its photograph instead of being reported.

mod common;

use std::path::{Path, PathBuf};

use common::cmyk_expectations as expected;
use pdf2::{Document, MutableDocument, Object, ObjectId, Stream};
use pdf2_render::{RenderOptions, RenderedPage, render_page_number};

fn corpus(name: &str) -> Option<Vec<u8>> {
    let path: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../corpus/tier-a")
        .join(name);
    std::fs::read(&path).ok()
}

fn render(bytes: Vec<u8>, options: &RenderOptions) -> RenderedPage {
    let document = Document::open(bytes).expect("open");
    render_page_number(&document, 0, options).expect("render")
}

#[cfg(feature = "dct")]
#[test]
fn a_cmyk_jpeg_is_uninverted_and_converted_per_ink() {
    // The fixture's JPEG carries an Adobe APP14 marker, so its samples are stored
    // inverted; the four quadrants are white, cyan, red and black in ink. Skipping
    // the inversion draws the negative — which is exactly what this catches.
    let rendered = render(
        std::fs::read(
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/cmyk-jpeg.pdf"),
        )
        .expect("fixture"),
        &RenderOptions::default(),
    );
    assert_eq!(
        rendered.report.to_string(),
        "all operators supported",
        "the CMYK image draws: {}",
        rendered.report
    );
    let pixel = |x: u32, y: u32| rendered.canvas.pixel(x, y).expect("in bounds");
    let near = |got: [u8; 4], want: [u8; 3]| {
        let off = (0..3)
            .map(|i| i32::from(got[i]) - i32::from(want[i]))
            .map(i32::abs)
            .max()
            .unwrap_or(0);
        assert!(off <= 8, "got {got:?}, want {want:?} (±8)");
    };
    near(pixel(8, 8), expected::WHITE); // no ink
    near(pixel(24, 8), expected::CYAN); // cyan
    near(pixel(8, 24), expected::RED); // magenta and yellow
    near(pixel(24, 24), expected::BLACK); // full black
}

#[cfg(feature = "dct")]
#[test]
fn a_colour_key_masks_dct_samples() {
    let rendered = render(
        std::fs::read(
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/dct-colour-key.pdf"),
        )
        .expect("fixture"),
        &RenderOptions::default(),
    );
    assert_eq!(rendered.report.to_string(), "all operators supported");
    let near = |x: u32, y: u32, want: [u8; 3]| {
        let got = rendered.canvas.pixel(x, y).expect("in bounds");
        let off = (0..3)
            .map(|i| i32::from(got[i]) - i32::from(want[i]))
            .map(i32::abs)
            .max()
            .unwrap_or(0);
        assert!(off <= 16, "at ({x},{y}) got {got:?}, want {want:?} (±16)");
    };
    near(8, 8, expected::WHITE); // white quadrant stays
    near(24, 8, expected::WHITE); // cyan quadrant is masked away
    near(8, 24, expected::RED); // red remains
    near(24, 24, expected::BLACK); // black remains
}

#[cfg(feature = "dct")]
#[test]
fn a_dct_image_soft_mask_hides_black_samples() {
    // A `/SMask` on a `/DCTDecode` image must be applied: the JPEG path used
    // to return before the generic mask handling, so the whole image painted.
    let unmasked = render(
        std::fs::read(
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/cmyk-jpeg.pdf"),
        )
        .expect("fixture"),
        &RenderOptions::default(),
    );
    assert_eq!(
        unmasked.canvas.pixel(24, 24),
        Some(expected::opaque(expected::BLACK)),
        "the black quadrant draws without a mask"
    );
    let base = Document::open(
        std::fs::read(
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/cmyk-jpeg.pdf"),
        )
        .expect("fixture"),
    )
    .expect("open");
    let image_id = ObjectId::new(5, 0);
    let Object::Stream(mut image) = base.get_object(image_id).expect("image") else {
        panic!("image XObject is a stream");
    };
    let mut mask_dict = pdf2::Dictionary::new();
    mask_dict.insert("Type", Object::name("XObject"));
    mask_dict.insert("Subtype", Object::name("Image"));
    mask_dict.insert("Width", Object::Integer(16));
    mask_dict.insert("Height", Object::Integer(16));
    mask_dict.insert("ColorSpace", Object::name("DeviceGray"));
    mask_dict.insert("BitsPerComponent", Object::Integer(8));
    let mut mask = Stream::new(mask_dict, Vec::new());
    let mut mask_pixels = Vec::with_capacity(16 * 16);
    for _ in 0..16 {
        mask_pixels.extend_from_slice(&[255_u8; 8]);
        mask_pixels.extend_from_slice(&[0_u8; 8]);
    }
    mask.set_data(mask_pixels);
    let mut edit = MutableDocument::new(base);
    let mask_id = edit.add_object(Object::Stream(mask));
    image.dict_mut().insert("SMask", Object::Reference(mask_id));
    edit.set_object(image_id, Object::Stream(image));
    let saved = edit.save_incremental().expect("save");
    let masked = render(saved, &RenderOptions::default());
    assert_eq!(
        masked.report.to_string(),
        "all operators supported",
        "the DCT image with its soft mask still draws: {}",
        masked.report
    );
    assert_eq!(
        masked.canvas.pixel(24, 24),
        Some([255, 255, 255, 255]),
        "the black /SMask half hides the image"
    );
    assert_eq!(
        masked.canvas.pixel(24, 8),
        Some([255, 255, 255, 255]),
        "the cyan quadrant is hidden too"
    );
    assert_eq!(
        masked.canvas.pixel(8, 24),
        Some(expected::opaque(expected::RED)),
        "the white /SMask half keeps the red quadrant"
    );
}

#[cfg(feature = "dct")]
#[test]
fn a_ycck_jpeg_draws_its_quadrants() {
    let rendered = render(
        std::fs::read(
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/ycck-jpeg.pdf"),
        )
        .expect("fixture"),
        &RenderOptions::default(),
    );
    assert_eq!(
        rendered.report.to_string(),
        "all operators supported",
        "the YCCK image draws: {}",
        rendered.report
    );
    let near = |x: u32, y: u32, want: [u8; 3]| {
        let got = rendered.canvas.pixel(x, y).expect("in bounds");
        let off = (0..3)
            .map(|i| i32::from(got[i]) - i32::from(want[i]))
            .map(i32::abs)
            .max()
            .unwrap_or(0);
        assert!(off <= 16, "at ({x},{y}) got {got:?}, want {want:?} (±16)");
    };
    near(4, 4, expected::RED);
    near(12, 4, expected::YCCK_GREEN);
    near(4, 12, expected::YCCK_BLUE);
    near(12, 12, expected::BLACK);
}

#[cfg(feature = "dct")]
#[test]
fn an_oversized_dct_image_decodes_at_the_requested_scale() {
    // The 16×16 fixture's full raster is 1024 bytes; a 512-byte budget leaves
    // room only for the 4×4 grid of a 1/4-scale decode. Without scale-on-decode
    // the image is refused, as it would be for a 143-megapixel scan drawn small.
    let bytes = std::fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/cmyk-jpeg.pdf"),
    )
    .expect("fixture");
    let document = Document::open(bytes).expect("open");
    document.set_decoded_limit(512);
    let rendered = render_page_number(
        &document,
        0,
        &RenderOptions {
            scale: 0.125,
            ..RenderOptions::default()
        },
    )
    .expect("scaled decode");
    assert_eq!(rendered.report.to_string(), "all operators supported");
    let pixel = |x: u32, y: u32| rendered.canvas.pixel(x, y).expect("in bounds");
    let near = |got: [u8; 4], want: [u8; 3]| {
        let off = (0..3)
            .map(|i| i32::from(got[i]) - i32::from(want[i]))
            .map(i32::abs)
            .max()
            .unwrap_or(0);
        assert!(off <= 16, "got {got:?}, want {want:?} (±16)");
    };
    near(pixel(0, 0), expected::WHITE);
    near(pixel(3, 0), expected::CYAN);
    near(pixel(0, 3), expected::RED);
    near(pixel(3, 3), expected::BLACK);
}

#[cfg(feature = "dct")]
#[test]
fn a_jpeg_behind_flatedecode_draws_like_the_bare_jpeg() {
    let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures");
    let direct = render(
        std::fs::read(base.join("cmyk-jpeg.pdf")).expect("direct fixture"),
        &RenderOptions::default(),
    );
    let wrapped = render(
        std::fs::read(base.join("dct-wrapped.pdf")).expect("wrapped fixture"),
        &RenderOptions::default(),
    );
    assert_eq!(wrapped.report.to_string(), "all operators supported");
    assert_eq!(
        (direct.canvas.width(), direct.canvas.height()),
        (wrapped.canvas.width(), wrapped.canvas.height())
    );
    for y in 0..direct.canvas.height() {
        for x in 0..direct.canvas.width() {
            assert_eq!(
                direct.canvas.pixel(x, y),
                wrapped.canvas.pixel(x, y),
                "pixel ({x},{y})"
            );
        }
    }
}

#[cfg(feature = "dct")]
#[test]
fn the_corpus_cmyk_photograph_draws() {
    let Some(bytes) = corpus("cmykjpeg.pdf") else {
        return;
    };
    let rendered = render(bytes, &RenderOptions::default());
    assert!(
        !rendered.report.to_string().contains("CMYK"),
        "the CMYK image is no longer refused: {}",
        rendered.report
    );
    assert!(
        !rendered.report.to_string().contains("Do"),
        "and it is drawn rather than reported: {}",
        rendered.report
    );
    // The photograph is an iceberg: bright ice against dark water, so the page has
    // both very light and very dark pixels.
    let mut light = 0;
    let mut dark = 0;
    for y in 0..rendered.canvas.height() {
        for x in 0..rendered.canvas.width() {
            if let Some([r, g, b, _]) = rendered.canvas.pixel(x, y) {
                let luma = (u32::from(r) + u32::from(g) + u32::from(b)) / 3;
                if luma > 150 {
                    light += 1;
                } else if luma < 40 {
                    dark += 1;
                }
            }
        }
    }
    assert!(light > 200, "the ice is bright: {light} light pixels");
    assert!(dark > 200, "the water is dark: {dark} dark pixels");
}
