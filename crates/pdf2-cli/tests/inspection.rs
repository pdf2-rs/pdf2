use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn binary() -> Command {
    Command::new(env!("CARGO_BIN_EXE_pdf2"))
}

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures")
        .join(name)
}

fn corpus(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../corpus/tier-a")
        .join(name)
}

fn path(path: &Path) -> &str {
    path.to_str().expect("utf-8 path")
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

fn run(args: &[&str]) -> Output {
    binary().args(args).output().expect("spawn pdf2")
}

fn assert_success(output: &Output) -> String {
    assert!(
        output.status.success(),
        "exit {:?}, stderr: {}",
        output.status.code(),
        stderr(output)
    );
    stdout(output)
}

fn temp_file(name: &str, bytes: &[u8]) -> PathBuf {
    let mut path = std::env::temp_dir();
    path.push(format!("pdf2-inspection-{}-{name}", std::process::id()));
    std::fs::write(&path, bytes).expect("write fixture");
    path
}

fn pdf(objects: &[Vec<u8>]) -> Vec<u8> {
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

fn stream(dict: &str, data: &[u8]) -> Vec<u8> {
    let mut body = format!("<< /Length {} {dict} >>\nstream\n", data.len()).into_bytes();
    body.extend_from_slice(data);
    body.extend_from_slice(b"\nendstream");
    body
}

#[test]
fn images_lists_xobjects_and_json_shape() {
    let file = fixture("images.pdf");
    let text = assert_success(&run(&["images", path(&file)]));
    assert!(text.contains("page 1: /Im1 5 0 8x8"), "{text}");
    assert!(text.contains("DeviceRGB"), "{text}");
    assert!(text.contains("FlateDecode"), "{text}");
    assert!(text.contains("interpolate no"), "{text}");
    assert!(text.contains("/Im2 6 0 8x8"), "{text}");
    assert!(text.contains("interpolate yes"), "{text}");

    let json = assert_success(&run(&["images", path(&file), "--json"]));
    for expected in [
        "\"pages\":[{\"page\":1,\"images\":[",
        "\"name\":\"Im1\"",
        "\"object\":\"5 0\"",
        "\"inline\":false",
        "\"width\":8",
        "\"height\":8",
        "\"bitsPerComponent\":8",
        "\"colorSpace\":\"DeviceRGB\"",
        "\"filters\":[\"FlateDecode\"]",
        "\"mask\":null",
        "\"interpolate\":true",
    ] {
        assert!(json.contains(expected), "missing {expected:?} in {json}");
    }
    let all = assert_success(&run(&["images", path(&file), "--all", "--json"]));
    assert_eq!(all, json);
}

#[test]
fn images_reports_masks_predictors_and_indirect_resources() {
    let soft = fixture("image-soft-mask.pdf");
    let json = assert_success(&run(&["images", path(&soft), "--json"]));
    assert!(json.contains("\"mask\":\"softMask\""), "{json}");

    let keyed = fixture("colour-key.pdf");
    let json = assert_success(&run(&["images", path(&keyed), "--page", "1", "--json"]));
    assert!(json.contains("\"mask\":\"colorKey\""), "{json}");

    let content = b"q /Im1 Do Q\nBI /W 2 /H 2 /BPC 8 /CS /RGB /F /Fl ID abcdef EI\n";
    let objects = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 4 0 R /Resources 8 0 R >>"
            .to_vec(),
        stream("", content),
        stream(
            "/Type /XObject /Subtype /Image /Width 4 /Height 3 /BitsPerComponent 8 /ColorSpace /DeviceRGB /Filter /FlateDecode /DecodeParms << /Predictor 15 >> /Interpolate true /SMask 6 0 R",
            b"image",
        ),
        stream(
            "/Type /XObject /Subtype /Image /Width 4 /Height 3 /ColorSpace /DeviceGray",
            b"mask",
        ),
        b"<< /Type /XObject /Subtype /Form /BBox [0 0 1 1] >>".to_vec(),
        b"<< /XObject 9 0 R >>".to_vec(),
        b"<< /Im1 5 0 R >>".to_vec(),
    ];
    let file = temp_file("indirect.pdf", &pdf(&objects));
    let json = assert_success(&run(&["images", path(&file), "--json"]));
    assert!(json.contains("\"name\":\"Im1\""), "{json}");
    assert!(json.contains("\"object\":\"5 0\""), "{json}");
    assert!(json.contains("\"width\":4"), "{json}");
    assert!(json.contains("\"height\":3"), "{json}");
    assert!(json.contains("\"predictor\":15"), "{json}");
    assert!(json.contains("\"mask\":\"softMask\""), "{json}");
    assert!(json.contains("\"interpolate\":true"), "{json}");
    assert!(json.contains("\"inline\":true"), "{json}");
    assert!(json.contains("\"name\":null,"), "{json}");
    assert!(json.contains("\"colorSpace\":\"DeviceRGB\""), "{json}");
    assert!(json.contains("\"filters\":[\"FlateDecode\"]"), "{json}");
    let _ = std::fs::remove_file(file);
}

#[test]
fn images_and_fonts_refuse_unknown_pages_and_cycles() {
    let file = fixture("images.pdf");
    for command in ["images", "fonts"] {
        let output = run(&[command, path(&file), "--page", "2"]);
        assert_eq!(output.status.code(), Some(2));
        assert!(
            stderr(&output).contains("does not exist"),
            "{}",
            stderr(&output)
        );
        let output = run(&[command, path(&file), "--page", "0"]);
        assert_eq!(output.status.code(), Some(1));
    }
    let objects = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Resources << /Font 5 0 R >> >>"
            .to_vec(),
        b"<< /Length 0 >>\nstream\n\nendstream".to_vec(),
        b"5 0 R".to_vec(),
    ];
    let file = temp_file("cycle.pdf", &pdf(&objects));
    let output = run(&["fonts", path(&file)]);
    assert_eq!(output.status.code(), Some(2));
    assert!(
        stderr(&output).contains("cyclic indirect reference"),
        "{}",
        stderr(&output)
    );
    let _ = std::fs::remove_file(file);
}

#[test]
fn fonts_reports_simple_and_embedded_fonts() {
    let book = fixture("book.pdf");
    let text = assert_success(&run(&["fonts", path(&book)]));
    assert!(text.contains("/F1 5 0 TrueType"), "{text}");
    assert!(text.contains("CrimsonText-Regular"), "{text}");
    assert!(text.contains("WinAnsiEncoding"), "{text}");
    let json = assert_success(&run(&["fonts", path(&book), "--json"]));
    for expected in [
        "\"name\":\"F1\"",
        "\"object\":\"5 0\"",
        "\"subtype\":\"TrueType\"",
        "\"baseFont\":\"CrimsonText-Regular\"",
        "\"encoding\":\"WinAnsiEncoding\"",
        "\"embedded\":\"TrueType\"",
        "\"toUnicode\":false",
        "\"widths\":224",
        "\"defaultWidth\":500",
        "\"descendants\":[]",
    ] {
        assert!(json.contains(expected), "missing {expected:?} in {json}");
    }

    let text_file = fixture("text.pdf");
    let json = assert_success(&run(&["fonts", path(&text_file), "--json"]));
    assert!(json.contains("\"name\":\"F1\""), "{json}");
    assert!(json.contains("\"object\":\"5 0\""), "{json}");
    assert!(json.contains("\"subtype\":\"Type1\""), "{json}");
    assert!(json.contains("\"baseFont\":\"Helvetica\""), "{json}");
    assert!(json.contains("\"encoding\":\"WinAnsiEncoding\""), "{json}");
    assert!(json.contains("\"embedded\":null"), "{json}");
    assert!(
        json.contains("\"encoding\":\"WinAnsiEncoding (2 differences)\""),
        "{json}"
    );

    let type1 = fixture("type1.pdf");
    let json = assert_success(&run(&["fonts", path(&type1), "--json"]));
    assert!(json.contains("\"embedded\":\"Type1\""), "{json}");

    let unicode = fixture("tounicode.pdf");
    let json = assert_success(&run(&["fonts", path(&unicode), "--json"]));
    assert!(json.contains("\"toUnicode\":true"), "{json}");

    let blank = fixture("blank-page.pdf");
    let json = assert_success(&run(&["fonts", path(&blank), "--json"]));
    assert!(json.contains("\"fonts\":[]"), "{json}");
}

#[test]
fn fonts_reports_type0_descendants_and_corpus_cff() {
    let calibration = fixture("calibration.pdf");
    let json = assert_success(&run(&[
        "fonts",
        path(&calibration),
        "--page",
        "8",
        "--json",
    ]));
    assert!(json.contains("\"subtype\":\"Type0\""), "{json}");
    assert!(json.contains("\"baseFont\":\"NotoSansCJK\""), "{json}");
    assert!(json.contains("\"encoding\":\"Identity-H\""), "{json}");
    assert!(json.contains("\"subtype\":\"CIDFontType2\""), "{json}");
    assert!(json.contains("\"defaultWidth\":1000"), "{json}");

    let json = assert_success(&run(&[
        "fonts",
        path(&calibration),
        "--page",
        "10",
        "--json",
    ]));
    assert!(json.contains("\"object\":\"36 0\""), "{json}");
    assert!(json.contains("\"widths\":2"), "{json}");
    assert!(json.contains("\"defaultWidth\":1000"), "{json}");

    let json = assert_success(&run(&[
        "fonts",
        path(&calibration),
        "--page",
        "9",
        "--json",
    ]));
    assert!(json.contains("\"embedded\":\"TrueType\""), "{json}");
    assert!(json.contains("\"defaultWidth\":600"), "{json}");

    let cff = corpus("cid_cff.pdf");
    let json = assert_success(&run(&["fonts", path(&cff), "--page", "1", "--json"]));
    assert!(json.contains("\"fonts\":[{"), "{json}");
    assert!(json.contains("\"subtype\":\"Type0\""), "{json}");
    assert!(json.contains("\"embedded\":"), "{json}");
}

#[test]
fn images_extract_writes_decoded_and_encoded_payloads() {
    const JPEG: &[u8] = &[0xFF, 0xD8, 0xFF, 0xE0, 1, 2, 3, 4, 0xFF, 0xD9];
    const JPEG_ZLIB: &[u8] = &[
        0x78, 0xda, 0xfb, 0x7f, 0xe3, 0xff, 0x03, 0x46, 0x26, 0x66, 0x96, 0xff, 0x37, 0x01, 0x22,
        0xaf, 0x05, 0x99,
    ];
    const PIXEL_ZLIB: &[u8] = &[0x78, 0xda, 0xd3, 0x02, 0x00, 0x00, 0x2b, 0x00, 0x2b];
    let mut content =
        b"q /Im1 Do Q\nBI /W 1 /H 1 /BPC 8 /CS /G ID A EI\nBI /W 1 /H 1 /BPC 8 /CS /G /F /Fl ID "
            .to_vec();
    content.extend_from_slice(PIXEL_ZLIB);
    content.extend_from_slice(b" EI\n");
    let file = temp_file(
        "extract.pdf",
        &pdf(&[
            b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
            b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 4 0 R /Resources << /XObject << /Im1 5 0 R >> >> >>".to_vec(),
            stream("", &content),
            stream(
                "/Type /XObject /Subtype /Image /Width 1 /Height 1 /BitsPerComponent 8 /ColorSpace /DeviceRGB /Filter [/FlateDecode /DCTDecode]",
                JPEG_ZLIB,
            ),
        ]),
    );

    let out = temp_file("extract-dct.bin", b"");
    let json = assert_success(&run(&[
        "images",
        path(&file),
        "--extract",
        "0",
        "--out",
        path(&out),
        "--json",
    ]));
    assert_eq!(std::fs::read(&out).expect("read output"), JPEG);
    for expected in [
        "\"page\":1",
        "\"index\":0",
        "\"inline\":false",
        "\"bytes\":10",
        "\"encoded\":true",
        "\"codec\":\"DCTDecode\"",
    ] {
        assert!(json.contains(expected), "missing {expected:?} in {json}");
    }

    let out_inline = temp_file("extract-inline.bin", b"");
    let text = assert_success(&run(&[
        "images",
        path(&file),
        "--extract",
        "1",
        "--out",
        path(&out_inline),
    ]));
    assert_eq!(std::fs::read(&out_inline).expect("read inline"), b"A");
    assert!(text.contains("1 bytes, decoded"), "{text}");

    let out_flate = temp_file("extract-flate.bin", b"");
    let json = assert_success(&run(&[
        "images",
        path(&file),
        "--extract",
        "2",
        "--out",
        path(&out_flate),
        "--json",
    ]));
    assert_eq!(std::fs::read(&out_flate).expect("read flate"), [42]);
    assert!(json.contains("\"inline\":true"), "{json}");
    assert!(json.contains("\"encoded\":false"), "{json}");
    assert!(json.contains("\"codec\":null"), "{json}");

    let refused_out = temp_file("extract-refused.bin", b"keep");
    let output = run(&[
        "images",
        path(&file),
        "--extract",
        "3",
        "--out",
        path(&refused_out),
    ]);
    assert_eq!(output.status.code(), Some(2));
    assert!(
        stderr(&output).contains("has no image 3"),
        "{}",
        stderr(&output)
    );
    assert_eq!(
        std::fs::read(&refused_out).expect("read refused"),
        b"keep",
        "no output is written on refusal"
    );

    let bad_content = b"BI /W 1 /H 1 /BPC 8 /CS /G /F /Fl ID \xFF\xFF EI\n".to_vec();
    let bad = temp_file(
        "extract-bad.pdf",
        &pdf(&[
            b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
            b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 4 0 R >>".to_vec(),
            stream("", &bad_content),
        ]),
    );
    let output = run(&[
        "images",
        path(&bad),
        "--extract",
        "0",
        "--out",
        path(&refused_out),
    ]);
    assert_eq!(output.status.code(), Some(2));
    assert_eq!(
        std::fs::read(&refused_out).expect("read refused flate"),
        b"keep",
        "no output is written when decoding fails"
    );

    for args in [
        vec!["images", path(&file), "--out", path(&out)],
        vec!["images", path(&file), "--extract", "0"],
        vec![
            "images",
            path(&file),
            "--extract",
            "0",
            "--all",
            "--out",
            path(&out),
        ],
    ] {
        let output = run(&args);
        assert_eq!(output.status.code(), Some(1), "{args:?}");
    }
    for path_to_remove in [&file, &out, &out_inline, &out_flate, &refused_out, &bad] {
        let _ = std::fs::remove_file(path_to_remove);
    }
}
