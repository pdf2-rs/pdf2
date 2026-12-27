//! Rendering a page region (`RenderRegion`, `render_page_region`): the crop
//! must equal the corresponding pixels of the full-page raster for the same
//! scale, background, crop box and rotation, and invalid rectangles are
//! refused.

use std::path::{Path, PathBuf};

use pdf2::Document;
use pdf2_render::{
    Color, RenderOptions, RenderRegion, RenderedPage, render_page_number, render_page_number_region,
};

fn fixture(name: &str) -> Vec<u8> {
    let path: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures")
        .join(name);
    std::fs::read(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

fn assert_region_matches(
    full: &RenderedPage,
    region_page: &RenderedPage,
    region: RenderRegion,
    label: &str,
) {
    assert_eq!(region_page.canvas.width(), region.width(), "{label}");
    assert_eq!(region_page.canvas.height(), region.height(), "{label}");
    for y in region.y0..region.y1 {
        for x in region.x0..region.x1 {
            let expected = full
                .canvas
                .pixel(x, y)
                .unwrap_or_else(|| panic!("{label}: full pixel ({x}, {y}) out of range"));
            let actual = region_page
                .canvas
                .pixel(x - region.x0, y - region.y0)
                .unwrap_or_else(|| panic!("{label}: region pixel ({x}, {y}) out of range"));
            assert_eq!(
                actual, expected,
                "{label}: pixel ({x}, {y}) differs from the full render"
            );
        }
    }
}

fn inner_region(width: u32, height: u32) -> RenderRegion {
    RenderRegion::new(width / 5, height / 7, width * 4 / 5, height * 6 / 7)
}

fn render_with_options(bytes: Vec<u8>, options: &RenderOptions) -> (Document, RenderedPage) {
    let document = Document::open(bytes).expect("open");
    let full = render_page_number(&document, 0, options).expect("full render");
    (document, full)
}

#[test]
fn a_region_matches_the_full_render_at_the_same_scale_and_background() {
    let background = Color::from_bytes(20, 40, 90);
    for scale in [1.0, 1.5, 2.0] {
        let options = RenderOptions { scale, background };
        let (document, full) = render_with_options(fixture("paths.pdf"), &options);
        let region = inner_region(full.canvas.width(), full.canvas.height());
        let region_page =
            render_page_number_region(&document, 0, &options, region).expect("region render");
        assert_region_matches(&full, &region_page, region, &format!("paths scale {scale}"));
    }
}

#[test]
fn a_region_matches_the_full_render_with_page_rotation() {
    for scale in [1.0, 2.0] {
        let options = RenderOptions {
            scale,
            background: Color::from_bytes(250, 240, 230),
        };
        let (document, full) = render_with_options(fixture("rotate-270.pdf"), &options);
        let region = inner_region(full.canvas.width(), full.canvas.height());
        let region_page =
            render_page_number_region(&document, 0, &options, region).expect("region render");
        assert_region_matches(&full, &region_page, region, &format!("rotate 270 {scale}"));
    }
}

#[test]
fn a_region_matches_the_full_render_with_a_crop_box_and_rotation() {
    let content = "1 0 0 rg 0 0 80 60 re f 0 0 1 rg 20 10 40 30 re f";
    let bytes = pdf_with_geometry("[0 0 120 80]", "[10 5 110 70]", 90, content);
    let options = RenderOptions {
        scale: 1.5,
        background: Color::from_bytes(12, 200, 40),
    };
    let (document, full) = render_with_options(bytes, &options);
    assert_eq!(
        (full.canvas.width(), full.canvas.height()),
        (98, 150),
        "65x100 points at 1.5"
    );
    for region in [
        RenderRegion::new(0, 0, 98, 150),
        inner_region(full.canvas.width(), full.canvas.height()),
        RenderRegion::new(40, 60, 70, 90),
    ] {
        let region_page =
            render_page_number_region(&document, 0, &options, region).expect("region render");
        assert_region_matches(&full, &region_page, region, "crop + rotate 90");
    }
}

#[test]
fn a_region_can_be_the_whole_page() {
    let options = RenderOptions::default();
    let (document, full) = render_with_options(fixture("paths.pdf"), &options);
    let region = RenderRegion::new(0, 0, full.canvas.width(), full.canvas.height());
    let region_page =
        render_page_number_region(&document, 0, &options, region).expect("full region");
    assert_eq!(region_page.canvas.pixels(), full.canvas.pixels());
    assert_eq!(region_page.report, full.report);
}

#[test]
fn empty_degenerate_and_out_of_bounds_regions_are_refused() {
    let document = Document::open(fixture("paths.pdf")).expect("open");
    let options = RenderOptions::default();
    let full = render_page_number(&document, 0, &options).expect("full render");
    let (width, height) = (full.canvas.width(), full.canvas.height());
    for region in [
        RenderRegion::new(10, 10, 10, 20),
        RenderRegion::new(10, 10, 20, 10),
        RenderRegion::new(20, 10, 10, 20),
        RenderRegion::new(10, 20, 10, 10),
    ] {
        let error = render_page_number_region(&document, 0, &options, region)
            .expect_err("empty or degenerate region");
        assert!(
            matches!(&error, pdf2::Error::Malformed { what, .. } if what.contains("render region is empty")),
            "{region:?}: {error}"
        );
    }
    for region in [
        RenderRegion::new(0, 0, width + 1, 10),
        RenderRegion::new(0, 0, 10, height + 1),
        RenderRegion::new(width, 0, width + 1, 1),
        RenderRegion::new(0, height, 1, height + 1),
    ] {
        let error = render_page_number_region(&document, 0, &options, region)
            .expect_err("out-of-bounds region");
        assert!(
            matches!(&error, pdf2::Error::Malformed { what, .. } if what.contains("outside the page")),
            "{region:?}: {error}"
        );
    }
}

fn pdf_with_geometry(media: &str, crop: &str, rotate: i64, content: &str) -> Vec<u8> {
    let objects: Vec<Vec<u8>> = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox {media} /CropBox {crop} \
             /Rotate {rotate} /Contents 4 0 R >>"
        )
        .into_bytes(),
        [
            format!("<< /Length {} >>\nstream\n", content.len()).as_bytes(),
            content.as_bytes(),
            b"\nendstream",
        ]
        .concat(),
    ];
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
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
            objects.len() + 1
        )
        .as_bytes(),
    );
    out
}
