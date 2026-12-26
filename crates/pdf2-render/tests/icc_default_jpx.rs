//! Header-only enumerated-CMYK JPX profile selection.

#![cfg(all(feature = "icc-default-cmyk", feature = "jpx"))]

mod common;

use common::icc_default_cmyk as support;
use pdf2_render::Color;

const CMYK_JPX: &[u8] = include_bytes!("fixtures/cmyk-header.jp2");
const DEFAULT_A: &str = "[/ICCBased 6 0 R]";

fn document(default: Option<&str>, catalog: Option<u32>, dictionary: Option<u32>) -> Vec<u8> {
    let output_intents = if catalog.is_some() {
        " /OutputIntents [8 0 R]"
    } else {
        ""
    };
    let default = default.map_or_else(String::new, |value| {
        format!(" /ColorSpace << /DefaultCMYK {value} >>")
    });
    let page = format!(
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 1 1] /Contents 4 0 R /Resources <<{default} /XObject << /Im1 5 0 R >> >> >>"
    );
    let dictionary = dictionary.map_or_else(String::new, |profile| {
        format!(" /ColorSpace [/ICCBased {profile} 0 R]")
    });
    let image =
        format!("/Type /XObject /Subtype /Image /Width 1 /Height 1 /Filter /JPXDecode{dictionary}");
    let mut objects = vec![
        format!("<< /Type /Catalog /Pages 2 0 R{output_intents} >>").into_bytes(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        page.into_bytes(),
        support::pdf_stream("", b"q 1 0 0 1 0 0 cm /Im1 Do Q"),
        support::pdf_stream(&image, CMYK_JPX),
        support::pdf_stream("/N 4", &support::profile_a()),
        support::pdf_stream("/N 4", support::BUNDLED),
    ];
    if let Some(profile) = catalog {
        objects.push(
            format!("<< /Type /OutputIntent /S /GTS_PDFA1 /DestOutputProfile {profile} 0 R >>")
                .into_bytes(),
        );
    }
    support::pdf_document(&objects)
}

fn render(default: Option<&str>, catalog: Option<u32>, dictionary: Option<u32>) -> [u8; 4] {
    let rendered = support::render(document(default, catalog, dictionary), 0);
    assert_eq!(rendered.report.to_string(), "all operators supported");
    support::pixel(&rendered, 0, 0)
}

#[test]
fn header_only_jpx_uses_default_catalog_precedence_and_bundled_fallback() {
    let a = render(None, None, Some(6));
    let bundled = render(None, None, Some(7));
    assert_ne!(a, bundled, "explicit profile controls must differ");

    assert_eq!(render(Some(DEFAULT_A), None, None), a, "DefaultCMYK A");
    assert_eq!(render(None, Some(6), None), a, "catalog output intent A");
    assert_eq!(
        render(Some(DEFAULT_A), Some(7), None),
        a,
        "DefaultCMYK A beats catalog bundled"
    );
    assert_eq!(
        render(Some(DEFAULT_A), Some(6), Some(7)),
        bundled,
        "dictionary ICCBased beats default and catalog"
    );
    assert_eq!(render(None, None, None), bundled, "bundled-only fallback");

    let naive = render(Some("/DeviceCMYK"), Some(7), None);
    let expected =
        Color::from_cmyk(26.0 / 255.0, 51.0 / 255.0, 76.0 / 255.0, 102.0 / 255.0).to_bytes();
    assert_eq!(naive, [expected[0], expected[1], expected[2], 255]);
    assert_ne!(
        naive, bundled,
        "naive default blocks catalog and bundled profiles"
    );
}
