//! Shadings (`8.7.4`): axial, radial and function-based gradients.
//!
//! `tests/fixtures/shading.pdf` is arithmetic, not taste: an axial gradient from
//! red at x = 0 to blue at x = 200, and a radial one from yellow at the centre to
//! black at radius 80 with `/Extend [false false]`, so outside the circle nothing
//! is painted at all.

use std::path::{Path, PathBuf};

use pdf2::Document;
use pdf2_render::{RenderOptions, RenderedPage, render_page_number};

fn repo(relative: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(relative)
}

fn render(path: &str, page: usize) -> RenderedPage {
    let bytes = std::fs::read(repo(path)).expect("fixture");
    let document = Document::open(bytes).expect("open");
    render_page_number(&document, page, &RenderOptions::default()).expect("render")
}

fn pixel(rendered: &RenderedPage, x: u32, y: u32) -> [u8; 4] {
    rendered.canvas.pixel(x, y).expect("inside")
}

fn close(actual: [u8; 4], expected: [u8; 3]) -> bool {
    (0..3).all(|channel| (i32::from(actual[channel]) - i32::from(expected[channel])).abs() <= 3)
}

#[test]
fn an_axial_shading_follows_its_function() {
    let rendered = render("tests/fixtures/shading.pdf", 0);
    assert_eq!(
        rendered.report.to_string(),
        "all operators supported",
        "the shading is painted, not reported: {}",
        rendered.report
    );
    // The expectation is the formula, not a magic number: at device x the axis
    // parameter is (x + 0.5) / 200 between red (255, 0, 0) and blue (0, 0, 255).
    for x in [12u32, 100, 188] {
        #[allow(clippy::cast_precision_loss)]
        let t = (f64::from(x) + 0.5) / 200.0;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let expected = [
            ((1.0 - t) * 255.0).round() as u8,
            0,
            (t * 255.0).round() as u8,
        ];
        assert!(
            close(pixel(&rendered, x, 100), expected),
            "x {x}: got {:?}, expected {expected:?}",
            pixel(&rendered, x, 100)
        );
    }
    assert!(
        close(pixel(&rendered, 100, 100), [128, 0, 128]),
        "half red, half blue at the middle: {:?}",
        pixel(&rendered, 100, 100)
    );
    assert!(
        close(pixel(&rendered, 188, 100), [16, 0, 239]),
        "blue near the end: {:?}",
        pixel(&rendered, 188, 100)
    );
}

#[test]
fn a_radial_shading_is_bounded_by_extend() {
    let rendered = render("tests/fixtures/shading.pdf", 1);
    assert!(
        close(pixel(&rendered, 100, 100), [255, 255, 0]),
        "yellow centre"
    );
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let rim = {
        // y = 24.5 is 75.5 from the centre of an 80-pixel radius: t = 0.944, so
        // yellow (255, 255, 0) has faded by that fraction.
        let t: f64 = (100.0 - 24.5) / 80.0;
        let value = ((1.0 - t) * 255.0).round() as u8;
        [value, value, 0]
    };
    assert!(
        close(pixel(&rendered, 100, 24), rim),
        "near black at the rim: got {:?}, expected {rim:?}",
        pixel(&rendered, 100, 24)
    );
    assert_eq!(
        pixel(&rendered, 5, 5),
        [255, 255, 255, 255],
        "`/Extend [false false]` leaves the corners untouched"
    );
}

#[test]
fn the_corpus_function_shading_page_stops_reporting_sh() {
    // `function_based_shading.pdf` draws nine type-1 shadings through type-4
    // calculators; it used to report `sh` nine times.
    let rendered = render("corpus/tier-a/function_based_shading.pdf", 0);
    assert!(
        !rendered.report.to_string().contains("sh"),
        "every shading is painted: {}",
        rendered.report
    );
    let mut ink = 0;
    for y in 0..rendered.canvas.height() {
        for x in 0..rendered.canvas.width() {
            if rendered.canvas.pixel(x, y) != Some([255, 255, 255, 255]) {
                ink += 1;
            }
        }
    }
    assert!(ink > 50_000, "the page is covered in gradients: {ink}");
}

#[test]
fn a_separation_colour_space_tints_through_its_function() {
    // `separation.pdf`: a `/Separation /Spot /DeviceCMYK` gradient whose tint
    // runs 0 to 1, so the middle is half ink — (1, 0.5, 0.5) in RGB.
    let rendered = render("tests/fixtures/separation.pdf", 0);
    assert_eq!(
        rendered.report.to_string(),
        "all operators supported",
        "the separation shading is painted: {}",
        rendered.report
    );
    // The gradient starts at white and reaches it only at x = 0; a probe two
    // pixels in already carries a tint, which is the point of a gradient.
    let start = pixel(&rendered, 2, 100);
    assert!(
        (0..=6).contains(&(255 - i32::from(start[1]))),
        "almost no ink at the start: {start:?}"
    );
    let middle = pixel(&rendered, 100, 100);
    assert!(
        (i32::from(middle[0]) - 255).abs() <= 4
            && (i32::from(middle[1]) - 128).abs() <= 6
            && (i32::from(middle[2]) - 128).abs() <= 6,
        "half ink at the middle: {middle:?}"
    );
    assert!(
        close(pixel(&rendered, 194, 100), [255, 8, 8]),
        "full ink: {:?}",
        pixel(&rendered, 194, 100)
    );
}

/// Build a one-page PDF from raw object bodies (1-based object numbers in order).
fn build_pdf(objects: &[Vec<u8>]) -> Vec<u8> {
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

#[test]
fn a_sampled_function_without_encode_spans_its_table() {
    // A 3-column sampled table red 0, 128, 255 across x; `/Encode` defaults to
    // `[0 Size-1]` (7.10.2), so x = 0.9 is table position 1.8 (red ≈ 230), not
    // 0.9 (red ≈ 115) as a position clamped to `Size-1` would give.
    let mut samples = Vec::new();
    for _row in 0..2 {
        for red in [0_u8, 128, 255] {
            samples.extend_from_slice(&[red, 0, 0]);
        }
    }
    let content = b"/Sh sh";
    let objects: Vec<Vec<u8>> = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 4 0 R \
          /Resources << /Shading << /Sh 6 0 R >> >> >>"
            .to_vec(),
        [
            format!("<< /Length {} >>\nstream\n", content.len()).as_bytes(),
            content,
            b"\nendstream",
        ]
        .concat(),
        [
            format!(
                "<< /FunctionType 0 /Domain [0 1 0 1] /Range [0 1 0 1 0 1] \
                 /Size [3 2] /BitsPerSample 8 /Decode [0 1 0 1 0 1] /Length {} \
                 >>\nstream\n",
                samples.len()
            )
            .as_bytes()
            .to_vec(),
            samples,
            b"\nendstream".to_vec(),
        ]
        .concat(),
        b"<< /ShadingType 1 /ColorSpace /DeviceRGB /Domain [0 1 0 1] \
          /Matrix [100 0 0 100 0 0] /Function 5 0 R >>"
            .to_vec(),
    ];
    let document = Document::open(build_pdf(&objects)).expect("open");
    let rendered = render_page_number(&document, 0, &RenderOptions::default()).expect("render");
    assert_eq!(rendered.report.to_string(), "all operators supported");
    for x in [10_u32, 50, 90] {
        let position = ((f64::from(x) + 0.5) / 100.0) * 2.0;
        let expected = if position <= 1.0 {
            position * 128.0
        } else {
            128.0 + (position - 1.0) * 127.0
        };
        let pixel = pixel(&rendered, x, 50);
        assert!(
            (f64::from(pixel[0]) - expected).abs() <= 3.0,
            "red at x={x}: got {pixel:?}, expected {expected:.1}"
        );
        assert_eq!(
            &pixel[1..],
            &[0, 0, 255],
            "red-only ramp at x={x}: {pixel:?}"
        );
    }
}

const SPACE_FUNCTION: &[u8] = b"<< /FunctionType 2 /Domain [0 1] /C0 [0] /C1 [1] /N 1 >>";

fn content_object(content: &[u8]) -> Vec<u8> {
    [
        format!("<< /Length {} >>\nstream\n", content.len()).as_bytes(),
        content,
        b"\nendstream",
    ]
    .concat()
}

fn render_objects(objects: &[Vec<u8>]) -> Result<RenderedPage, pdf2_render::Error> {
    let document = Document::open(build_pdf(objects)).expect("open");
    render_page_number(&document, 0, &RenderOptions::default())
}

#[test]
fn a_self_referential_separation_space_is_refused_by_cs() {
    let objects = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 4 0 R \
          /Resources << /ColorSpace << /Cs1 5 0 R >> >> >>"
            .to_vec(),
        content_object(b"/Cs1 cs"),
        b"[/Separation /Spot 5 0 R 6 0 R]".to_vec(),
        SPACE_FUNCTION.to_vec(),
    ];
    let rendered = render_objects(&objects).expect("a bad space is reported, not fatal");
    assert!(
        rendered.report.to_string().contains("cs:Cs1"),
        "the cyclic space is refused: {}",
        rendered.report
    );
}

#[test]
fn a_self_referential_devicen_space_is_refused_by_sh() {
    let objects = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 4 0 R \
          /Resources << /Shading << /Sh 7 0 R >> >> >>"
            .to_vec(),
        content_object(b"/Sh sh"),
        b"[/DeviceN [/A] 5 0 R 6 0 R]".to_vec(),
        SPACE_FUNCTION.to_vec(),
        b"<< /ShadingType 2 /ColorSpace 5 0 R /Coords [0 0 100 0] \
          /Function 6 0 R /Extend [true true] >>"
            .to_vec(),
    ];
    let rendered = render_objects(&objects).expect("a bad shading is reported, not fatal");
    assert!(
        rendered.report.to_string().contains("sh"),
        "the cyclic shading is refused: {}",
        rendered.report
    );
}

#[test]
fn a_self_referential_icc_based_image_space_is_refused_by_do() {
    let image = [
        b"<< /Type /XObject /Subtype /Image /Width 2 /Height 2 \
          /ColorSpace [/ICCBased 8 0 R] /BitsPerComponent 8 /Length 12 >>\n\
          stream\n"
            .as_slice(),
        &[0_u8; 12],
        b"\nendstream".as_slice(),
    ]
    .concat();
    let profile = b"<< /N 2 /Alternate 5 0 R /Length 0 >>\nstream\n\nendstream".to_vec();
    let objects = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 4 0 R \
          /Resources << /XObject << /Im 7 0 R >> >> >>"
            .to_vec(),
        content_object(b"q 100 0 0 100 0 0 cm /Im Do Q"),
        b"[/Separation /Spot 5 0 R 6 0 R]".to_vec(),
        SPACE_FUNCTION.to_vec(),
        image,
        profile,
    ];
    let rendered = render_objects(&objects).expect("a bad image is reported, not fatal");
    assert!(
        rendered.report.to_string().contains("Do"),
        "the cyclic image space is refused: {}",
        rendered.report
    );
}

#[test]
fn a_legitimate_nested_alternate_space_renders() {
    let objects = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 4 0 R \
          /Resources << /ColorSpace << /CsN 5 0 R >> >> >>"
            .to_vec(),
        content_object(b"/CsN cs 1 scn 0 0 100 100 re f"),
        b"[/Separation /S1 6 0 R 8 0 R]".to_vec(),
        b"[/DeviceN [/A] 7 0 R 8 0 R]".to_vec(),
        b"[/Separation /S3 /DeviceRGB 9 0 R]".to_vec(),
        SPACE_FUNCTION.to_vec(),
        b"<< /FunctionType 2 /Domain [0 1] /C0 [0 0 0] /C1 [1 0 0] /N 1 >>".to_vec(),
    ];
    let rendered = render_objects(&objects).expect("render");
    assert_eq!(
        rendered.report.to_string(),
        "all operators supported",
        "nested alternates resolve: {}",
        rendered.report
    );
    assert_eq!(
        pixel(&rendered, 50, 50),
        [255, 0, 0, 255],
        "the nested tint reaches DeviceRGB"
    );
}

#[test]
fn a_long_alternate_space_chain_exceeds_the_depth_cap() {
    let depth = 40_usize;
    let first = 5_usize;
    let last = first + depth - 1;
    let function_number = last + 1;
    let mut objects = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 4 0 R \
          /Resources << /ColorSpace << /Cs1 5 0 R >> >> >>"
            .to_vec(),
        content_object(b"/Cs1 cs"),
    ];
    for number in first..=last {
        let alternate = if number == last {
            "/DeviceRGB".to_string()
        } else {
            format!("{} 0 R", number + 1)
        };
        objects.push(format!("[/Separation /Spot {alternate} {function_number} 0 R]").into_bytes());
    }
    objects.push(SPACE_FUNCTION.to_vec());
    let rendered = render_objects(&objects).expect("a deep chain is reported, not fatal");
    assert!(
        rendered.report.to_string().contains("cs:Cs1"),
        "the chain past the cap is refused: {}",
        rendered.report
    );
}
