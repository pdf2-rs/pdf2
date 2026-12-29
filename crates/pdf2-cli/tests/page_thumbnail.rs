use std::path::PathBuf;
use std::process::{Command, Output};

fn binary() -> Command {
    Command::new(env!("CARGO_BIN_EXE_pdf2"))
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

fn temp_file(name: &str, bytes: &[u8]) -> PathBuf {
    let mut path = std::env::temp_dir();
    path.push(format!("pdf2-thumb-{}-{name}", std::process::id()));
    std::fs::write(&path, bytes).expect("write fixture");
    path
}

fn stream_body(dict: &str, data: &[u8]) -> Vec<u8> {
    let mut out = format!("<< /Length {} {dict} >>\nstream\n", data.len()).into_bytes();
    out.extend_from_slice(data);
    out.extend_from_slice(b"\nendstream");
    out
}

fn pdf_bodies(objects: &[Vec<u8>]) -> Vec<u8> {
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

fn sample_pdf(page_entry: &str, thumb: Option<Vec<u8>>) -> Vec<u8> {
    let mut objects = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] {page_entry} >>")
            .into_bytes(),
    ];
    if let Some(thumb) = thumb {
        objects.push(thumb);
    }
    pdf_bodies(&objects)
}

#[test]
fn set_read_extract_and_clear_thumbnail_round_trip() {
    let file = temp_file("round-trip.pdf", &sample_pdf("", None));
    let rgb: [u8; 12] = [
        255, 0, 0, 0, 255, 0, // red, green
        0, 0, 255, 255, 255, 255, // blue, white
    ];
    let rgb_file = temp_file("pixels.rgb", &rgb);
    let out = temp_file("out.pdf", b"");
    let output = binary()
        .args([
            "set-page-thumbnail",
            file.to_str().expect("path"),
            "--page",
            "1",
            "--width",
            "2",
            "--height",
            "2",
            rgb_file.to_str().expect("path"),
            "--out",
            out.to_str().expect("path"),
            "--json",
        ])
        .output()
        .expect("spawn");
    assert!(output.status.success(), "{}", stderr(&output));
    let json = stdout(&output);
    assert!(json.contains("\"page\":1"), "{json}");
    assert!(json.contains("\"width\":2"), "{json}");
    assert!(json.contains("\"height\":2"), "{json}");

    let output = binary()
        .args([
            "page-thumbnail",
            out.to_str().expect("path"),
            "--page",
            "1",
            "--json",
        ])
        .output()
        .expect("spawn");
    assert!(output.status.success(), "{}", stderr(&output));
    let json = stdout(&output);
    assert!(json.contains("\"hasPageThumbnail\":true"), "{json}");
    assert!(json.contains("\"width\":2"), "{json}");
    assert!(json.contains("\"height\":2"), "{json}");
    assert!(json.contains("\"bitsPerComponent\":8"), "{json}");
    assert!(json.contains("\"colorSpace\":\"DeviceRGB\""), "{json}");
    assert!(json.contains("\"filters\":[\"FlateDecode\"]"), "{json}");
    assert!(json.contains("\"bytes\":12"), "{json}");

    let extracted = temp_file("extracted.rgb", b"");
    let output = binary()
        .args([
            "page-thumbnail",
            out.to_str().expect("path"),
            "--page",
            "1",
            "--out",
            extracted.to_str().expect("path"),
        ])
        .output()
        .expect("spawn");
    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(std::fs::read(&extracted).expect("read"), rgb);

    let cleared = temp_file("cleared.pdf", b"");
    let output = binary()
        .args([
            "clear-page-thumbnail",
            out.to_str().expect("path"),
            "--page",
            "1",
            "--out",
            cleared.to_str().expect("path"),
            "--json",
        ])
        .output()
        .expect("spawn");
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(
        stdout(&output).contains("\"page\":1"),
        "{}",
        stdout(&output)
    );

    let output = binary()
        .args([
            "page-thumbnail",
            cleared.to_str().expect("path"),
            "--page",
            "1",
            "--json",
        ])
        .output()
        .expect("spawn");
    assert!(output.status.success());
    assert!(stdout(&output).contains("\"hasPageThumbnail\":false"));
    let output = binary()
        .args([
            "page-thumbnail",
            cleared.to_str().expect("path"),
            "--page",
            "1",
        ])
        .output()
        .expect("spawn");
    assert!(output.status.success());
    assert_eq!(stdout(&output).trim(), "none");
}

#[test]
fn reads_and_extracts_a_dct_thumbnail_payload() {
    let jpeg = vec![0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x10, 0xFF, 0xD9];
    let file = temp_file(
        "dct.pdf",
        &sample_pdf(
            "/Thumb 4 0 R",
            Some(stream_body(
                "/Type /XObject /Subtype /Image /Width 8 /Height 6 /BitsPerComponent 8 /ColorSpace /DeviceRGB /Filter /DCTDecode",
                &jpeg,
            )),
        ),
    );
    let output = binary()
        .args([
            "page-thumbnail",
            file.to_str().expect("path"),
            "--page",
            "1",
        ])
        .output()
        .expect("spawn");
    assert!(output.status.success(), "{}", stderr(&output));
    let text = stdout(&output);
    assert!(text.contains("width: 8"), "{text}");
    assert!(text.contains("height: 6"), "{text}");
    assert!(text.contains("bits per component: 8"), "{text}");
    assert!(text.contains("color space: DeviceRGB"), "{text}");
    assert!(text.contains("filters: DCTDecode"), "{text}");

    let extracted = temp_file("dct.jpg", b"");
    let output = binary()
        .args([
            "page-thumbnail",
            file.to_str().expect("path"),
            "--page",
            "1",
            "--out",
            extracted.to_str().expect("path"),
        ])
        .output()
        .expect("spawn");
    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(std::fs::read(&extracted).expect("read"), jpeg);
}

#[test]
fn refuses_invalid_inputs_without_touching_out() {
    let file = temp_file("invalid.pdf", &sample_pdf("", None));
    let rgb_file = temp_file("short.rgb", &[1, 2, 3]);
    let out = temp_file("unchanged.pdf", b"");
    let before = std::fs::read(&out).expect("read");

    let output = binary()
        .args([
            "set-page-thumbnail",
            file.to_str().expect("path"),
            "--page",
            "1",
            "--width",
            "2",
            "--height",
            "2",
            rgb_file.to_str().expect("path"),
            "--out",
            out.to_str().expect("path"),
        ])
        .output()
        .expect("spawn");
    assert_eq!(output.status.code(), Some(2), "{}", stderr(&output));
    assert!(stderr(&output).contains("width"), "{}", stderr(&output));
    assert_eq!(std::fs::read(&out).expect("read"), before);

    let zero = binary()
        .args([
            "set-page-thumbnail",
            file.to_str().expect("path"),
            "--page",
            "1",
            "--width",
            "0",
            "--height",
            "2",
            rgb_file.to_str().expect("path"),
            "--out",
            out.to_str().expect("path"),
        ])
        .output()
        .expect("spawn");
    assert_eq!(zero.status.code(), Some(1), "{}", stderr(&zero));

    let no_page = binary()
        .args(["page-thumbnail", file.to_str().expect("path")])
        .output()
        .expect("spawn");
    assert_eq!(no_page.status.code(), Some(1), "{}", stderr(&no_page));

    let missing = binary()
        .args([
            "page-thumbnail",
            file.to_str().expect("path"),
            "--page",
            "2",
        ])
        .output()
        .expect("spawn");
    assert_eq!(missing.status.code(), Some(2), "{}", stderr(&missing));

    let non_image = temp_file(
        "non-image.pdf",
        &sample_pdf(
            "/Thumb 4 0 R",
            Some(stream_body(
                "/Type /XObject /Subtype /Form /BBox [0 0 1 1]",
                b"q Q",
            )),
        ),
    );
    let output = binary()
        .args([
            "page-thumbnail",
            non_image.to_str().expect("path"),
            "--page",
            "1",
        ])
        .output()
        .expect("spawn");
    assert_eq!(output.status.code(), Some(2), "{}", stderr(&output));
}
