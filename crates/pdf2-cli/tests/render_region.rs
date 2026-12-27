//! CLI `render --region`: cropped PNG output, JSON fields, deterministic
//! bytes and command-line/input refusals.

use std::path::PathBuf;
use std::process::{Command, Output};

use pdf2_render::{
    RenderOptions, RenderRegion, encode_png, render_page_number, render_page_number_region,
};

fn binary() -> Command {
    Command::new(env!("CARGO_BIN_EXE_pdf2"))
}

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures")
        .join(name)
}

fn path(name: &str) -> String {
    fixture(name).to_string_lossy().into_owned()
}

fn run(args: &[&str]) -> Output {
    binary().args(args).output().expect("spawn pdf2")
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

fn assert_success(output: &Output) {
    assert!(
        output.status.success(),
        "exit {:?}, stderr: {}",
        output.status.code(),
        stderr(output)
    );
}

fn assert_exit(output: &Output, code: i32) {
    assert_eq!(
        output.status.code(),
        Some(code),
        "stdout: {}, stderr: {}",
        stdout(output),
        stderr(output)
    );
}

fn temp_path(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("pdf2-cli-region-{}-{name}", std::process::id()))
}

fn png_size(bytes: &[u8]) -> (u32, u32) {
    assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n");
    let width = u32::from_be_bytes(bytes[16..20].try_into().expect("width"));
    let height = u32::from_be_bytes(bytes[20..24].try_into().expect("height"));
    (width, height)
}

#[test]
fn render_region_matches_the_library_crop_and_is_deterministic() {
    let file = fixture("paths.pdf");
    let bytes = std::fs::read(&file).expect("read paths.pdf");
    let document = pdf2::Document::open(bytes).expect("open");
    let options = RenderOptions {
        scale: 1.5,
        ..RenderOptions::default()
    };
    let region = RenderRegion::new(30, 45, 180, 210);
    let full = render_page_number(&document, 0, &options).expect("full render");
    let cropped = render_page_number_region(&document, 0, &options, region).expect("region render");
    assert_eq!(
        (cropped.canvas.width(), cropped.canvas.height()),
        (150, 165)
    );
    for y in region.y0..region.y1 {
        for x in region.x0..region.x1 {
            assert_eq!(
                cropped.canvas.pixel(x - region.x0, y - region.y0),
                full.canvas.pixel(x, y),
                "pixel ({x}, {y})"
            );
        }
    }
    let expected = encode_png(&cropped.canvas);

    let out = temp_path("match.png");
    let out_text = out.to_string_lossy().into_owned();
    let output = run(&[
        "render",
        &path("paths.pdf"),
        "--scale",
        "1.5",
        "--region",
        "30,45,180,210",
        "--out",
        &out_text,
    ]);
    assert_success(&output);
    let text = stdout(&output);
    assert!(text.contains("150x165"), "{text}");
    assert!(text.contains("region 30,45,180,210"), "{text}");
    let written = std::fs::read(&out).expect("read PNG");
    assert_eq!(png_size(&written), (150, 165));
    assert_eq!(written, expected, "CLI PNG equals the encoded library crop");

    let second = temp_path("match-2.png");
    let second_text = second.to_string_lossy().into_owned();
    let output = run(&[
        "render",
        &path("paths.pdf"),
        "--scale",
        "1.5",
        "--region",
        "30,45,180,210",
        "--out",
        &second_text,
    ]);
    assert_success(&output);
    assert_eq!(
        std::fs::read(&second).expect("read second PNG"),
        written,
        "region PNG bytes are deterministic"
    );
    let _ = std::fs::remove_file(&out);
    let _ = std::fs::remove_file(&second);
}

#[test]
fn render_region_json_reports_dimensions_region_and_report() {
    let out = temp_path("json.png");
    let out_text = out.to_string_lossy().into_owned();
    let output = run(&[
        "render",
        &path("paths.pdf"),
        "--region",
        "10,20,60,70",
        "--json",
        "--out",
        &out_text,
    ]);
    assert_success(&output);
    let text = stdout(&output);
    assert!(
        text.starts_with('{') && text.trim_end().ends_with('}'),
        "{text}"
    );
    assert!(text.contains("\"page\":1"), "{text}");
    assert!(text.contains("\"scale\":1"), "{text}");
    assert!(text.contains("\"width\":50"), "{text}");
    assert!(text.contains("\"height\":50"), "{text}");
    assert!(text.contains("\"region\":[10,20,60,70]"), "{text}");
    assert!(text.contains("\"out\":"), "{text}");
    assert!(text.contains("\"report\":"), "{text}");
    assert!(!text.contains("wrote "), "{text}");
    assert_eq!(png_size(&std::fs::read(&out).expect("read PNG")), (50, 50));
    let _ = std::fs::remove_file(&out);
}

#[test]
fn render_json_without_a_region_reports_a_null_region() {
    let out = temp_path("json-full.png");
    let out_text = out.to_string_lossy().into_owned();
    let output = run(&["render", &path("paths.pdf"), "--json", "--out", &out_text]);
    assert_success(&output);
    let text = stdout(&output);
    assert!(text.contains("\"width\":200"), "{text}");
    assert!(text.contains("\"height\":200"), "{text}");
    assert!(text.contains("\"region\":null"), "{text}");
    assert_eq!(
        png_size(&std::fs::read(&out).expect("read PNG")),
        (200, 200)
    );
    let _ = std::fs::remove_file(&out);
}

#[test]
fn render_region_accepts_the_whole_page() {
    let out = temp_path("whole.png");
    let out_text = out.to_string_lossy().into_owned();
    let output = run(&[
        "render",
        &path("paths.pdf"),
        "--region",
        "0,0,200,200",
        "--out",
        &out_text,
    ]);
    assert_success(&output);
    assert_eq!(
        png_size(&std::fs::read(&out).expect("read PNG")),
        (200, 200)
    );
    let _ = std::fs::remove_file(&out);
}

#[test]
fn render_region_rejects_bad_syntax_finiteness_and_empty_rectangles() {
    let cases = [
        "10,10,10,20",
        "10,10,20,10",
        "20,10,10,20",
        "10,20,10,10",
        "nan,0,10,10",
        "0,0,inf,10",
        "0,0,10.5,10",
        "0,0,10",
        "0,0,-1,10",
        "0,0,10,x",
    ];
    for region in cases {
        let out = temp_path("bad.png");
        let out_text = out.to_string_lossy().into_owned();
        let output = run(&[
            "render",
            &path("paths.pdf"),
            "--region",
            region,
            "--out",
            &out_text,
        ]);
        assert_exit(&output, 1);
        assert!(
            stderr(&output).contains("--region"),
            "region `{region}`: {}",
            stderr(&output)
        );
        assert!(!out.exists(), "region `{region}` wrote an output");
    }
}

#[test]
fn render_region_rejects_out_of_bounds_as_an_input_error() {
    for region in ["0,0,201,10", "0,0,10,201", "200,0,201,1", "0,200,1,201"] {
        let out = temp_path("oob.png");
        let out_text = out.to_string_lossy().into_owned();
        let output = run(&[
            "render",
            &path("paths.pdf"),
            "--region",
            region,
            "--out",
            &out_text,
        ]);
        assert_exit(&output, 2);
        assert!(
            stderr(&output).contains("render region is outside the page"),
            "region `{region}`: {}",
            stderr(&output)
        );
        assert!(!out.exists(), "region `{region}` wrote an output");
    }
}

#[test]
fn help_documents_render_region_and_json() {
    let output = run(&["--help"]);
    assert_success(&output);
    let text = stdout(&output);
    assert!(text.contains("--region"), "{text}");
    let render_line = text
        .lines()
        .find(|line| line.starts_with("  pdf2 render "))
        .expect("render synopsis");
    assert!(render_line.contains("--region"), "{render_line}");
    assert!(render_line.contains("--json"), "{render_line}");
}
