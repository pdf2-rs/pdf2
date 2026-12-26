//! Small-image cache identity across Form resource changes.

#![cfg(feature = "icc-default-cmyk")]

mod common;

use common::icc_default_cmyk as support;
use pdf2_render::RenderedPage;

#[derive(Clone, Copy)]
enum ImageSpace {
    Device,
    ExplicitA,
    ExplicitBundled,
}

fn colour_space(space: ImageSpace) -> String {
    match space {
        ImageSpace::Device => "/DeviceCMYK".to_owned(),
        ImageSpace::ExplicitA => "[/ICCBased 6 0 R]".to_owned(),
        ImageSpace::ExplicitBundled => "[/ICCBased 8 0 R]".to_owned(),
    }
}

fn resources(default_a: bool, form: bool) -> String {
    let default = if default_a {
        " /ColorSpace << /DefaultCMYK [/ICCBased 6 0 R] >>"
    } else {
        ""
    };
    if form {
        format!("/XObject << /Im1 5 0 R >>{default}")
    } else {
        format!("/XObject << /Im1 5 0 R /F1 7 0 R >>{default}")
    }
}

fn document(page_default_a: bool, form_default_a: bool, space: ImageSpace) -> Vec<u8> {
    let page = format!(
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 20 20] /Contents 4 0 R /Resources << {} >> >>",
        resources(page_default_a, false)
    );
    let form = format!(
        "/Type /XObject /Subtype /Form /BBox [0 0 1 1] /Resources << {} >>",
        resources(form_default_a, true)
    );
    let image = format!(
        "/Type /XObject /Subtype /Image /Width 1 /Height 1 /BitsPerComponent 8 /ColorSpace {}",
        colour_space(space)
    );
    support::pdf_document(&[
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        page.into_bytes(),
        support::pdf_stream(
            "",
            b"q 10 0 0 10 0 0 cm /Im1 Do Q q 10 0 0 10 10 10 cm /F1 Do Q",
        ),
        support::pdf_stream(&image, &[26, 51, 76, 102]),
        support::pdf_stream("/N 4", &support::profile_a()),
        support::pdf_stream(&form, b"/Im1 Do"),
        support::pdf_stream("/N 4", support::BUNDLED),
    ])
}

fn render(page_default_a: bool, form_default_a: bool, space: ImageSpace) -> RenderedPage {
    let rendered = support::render(document(page_default_a, form_default_a, space), 0);
    assert_eq!(rendered.report.to_string(), "all operators supported");
    rendered
}

fn pixels(rendered: &RenderedPage) -> ([u8; 4], [u8; 4]) {
    (
        support::pixel(rendered, 5, 15),
        support::pixel(rendered, 15, 5),
    )
}

#[test]
fn small_image_cache_never_reuses_pixels_across_profile_contexts() {
    let explicit_a = render(true, false, ImageSpace::ExplicitA);
    let (a_direct, a_form) = pixels(&explicit_a);
    assert_eq!(a_direct, a_form, "explicit ICC A is context-independent");

    let explicit_bundled = render(true, true, ImageSpace::ExplicitBundled);
    let (b_direct, b_form) = pixels(&explicit_bundled);
    assert_eq!(b_direct, b_form, "explicit bundled ICC beats default A");
    assert_ne!(
        a_direct, b_direct,
        "the two profiles must be distinguishable"
    );

    let forward = render(true, false, ImageSpace::Device);
    assert_eq!(
        pixels(&forward),
        (a_direct, b_direct),
        "page default A must not leak into the Form's bundled fallback"
    );

    let reverse = render(false, true, ImageSpace::Device);
    assert_eq!(
        pixels(&reverse),
        (b_direct, a_direct),
        "page fallback must not leak into the Form's default A"
    );
}
