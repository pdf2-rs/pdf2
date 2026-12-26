//! Device-origin initial ink through direct and resource-aliased colour spaces.

#![cfg(feature = "icc-default-cmyk")]

mod common;

use common::cmyk_expectations as expected;
use common::icc_default_cmyk as support;

fn document(default_a: bool) -> Vec<u8> {
    let default = if default_a {
        " /DefaultCMYK [/ICCBased 5 0 R]"
    } else {
        ""
    };
    let page = format!(
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 20 20] /Contents 4 0 R /Resources << /ColorSpace << /Cs1 /DeviceCMYK{default} >> >> >>"
    );
    support::pdf_document(&[
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        page.into_bytes(),
        support::pdf_stream(
            "",
            b"q /Cs1 cs 0 10 5 5 re f Q\n\
              q 2 w /Cs1 CS 10 10 5 5 re S Q\n\
              q /DeviceCMYK cs 0 0 5 5 re f Q\n\
              q 2 w /DeviceCMYK CS 10 0 5 5 re S Q",
        ),
        support::pdf_stream("/N 4", &support::profile_a()),
    ])
}

fn initial_pixels(default_a: bool) -> [[u8; 4]; 4] {
    let rendered = support::render(document(default_a), 0);
    assert_eq!(rendered.report.to_string(), "all operators supported");
    [
        support::pixel(&rendered, 2, 7),
        support::pixel(&rendered, 10, 7),
        support::pixel(&rendered, 2, 17),
        support::pixel(&rendered, 10, 17),
    ]
}

#[test]
fn resource_alias_and_direct_names_share_device_initial_ink_for_fill_and_stroke() {
    let bundled = initial_pixels(false);
    assert_eq!(bundled[0], bundled[2], "aliased and direct fill agree");
    assert_eq!(bundled[1], bundled[3], "aliased and direct stroke agree");
    assert_eq!(bundled[0], bundled[1], "fill and stroke initial ink agree");
    assert_eq!(bundled[0], expected::opaque(expected::BLACK));

    let default_a = initial_pixels(true);
    assert_eq!(
        default_a[0], default_a[2],
        "default A fill origin survives remap"
    );
    assert_eq!(
        default_a[1], default_a[3],
        "default A stroke origin survives remap"
    );
    assert_eq!(
        default_a[0], default_a[1],
        "default A fill and stroke agree"
    );
    assert_ne!(default_a[0], expected::opaque(expected::WHITE));
    assert_ne!(
        default_a[0], bundled[0],
        "default A differs from bundled fallback"
    );
}
