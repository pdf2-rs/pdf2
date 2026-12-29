use std::path::PathBuf;
use std::process::{Command, Output};

fn binary() -> Command {
    Command::new(env!("CARGO_BIN_EXE_pdf2"))
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn temp_file(name: &str, bytes: &[u8]) -> PathBuf {
    let mut path = std::env::temp_dir();
    path.push(format!("pdf2-viewports-{}-{name}", std::process::id()));
    std::fs::write(&path, bytes).expect("write fixture");
    path
}

fn pdf(objects: &[&str]) -> Vec<u8> {
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n{body}\nendobj\n", index + 1).as_bytes());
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

#[test]
fn set_read_and_clear_page_viewports_round_trip() {
    let file = temp_file(
        "page.pdf",
        &pdf(&[
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Rotate 90 >>",
        ]),
    );
    let viewports = temp_file(
        "viewports.json",
        br#"[
            {
                "bbox": [10, 20, 110, 220],
                "name": "plot",
                "measure": {"subtype": "RL", "scaleRatio": "1:50"},
                "ptData": {"Type": "PtData", "Custom": 42}
            },
            {
                "bbox": [0, 0, 100, 100],
                "geospatial": {
                    "gcs": {"type": "GEOGCS", "epsg": 4326, "wkt": "WGS 84"},
                    "gpts": [1, 2]
                }
            }
        ]"#,
    );
    let out = temp_file("out.pdf", b"");
    let output = binary()
        .args([
            "set-page-viewports",
            file.to_str().expect("path"),
            "--page",
            "1",
            "--viewports",
            viewports.to_str().expect("path"),
            "--out",
            out.to_str().expect("path"),
            "--json",
        ])
        .output()
        .expect("spawn");
    assert!(output.status.success(), "{}", stdout(&output));
    let json = stdout(&output);
    assert!(json.contains("\"viewports\":2"), "{json}");
    let document = pdf2::Document::open(std::fs::read(&out).expect("read")).expect("opens");
    assert_eq!(document.page(0).expect("page").rotate, 90);
    let read = document.page_viewports(0).expect("viewports");
    assert_eq!(read.len(), 2);
    assert_eq!(read[0].name.as_deref(), Some("plot"));
    assert_eq!(
        read[0]
            .measure
            .as_ref()
            .and_then(|m| m.scale_ratio.as_deref()),
        Some("1:50")
    );
    assert_eq!(
        read[0]
            .pt_data
            .as_ref()
            .and_then(|dict| dict.get(b"Custom")),
        Some(&pdf2::Object::Integer(42))
    );
    assert!(read[1].geospatial.is_some());

    let output = binary()
        .args([
            "page-viewports",
            out.to_str().expect("path"),
            "--page",
            "1",
            "--json",
        ])
        .output()
        .expect("spawn");
    assert!(output.status.success(), "{}", stdout(&output));
    let json = stdout(&output);
    assert!(json.contains("\"bbox\":[10, 20, 110, 220]"), "{json}");
    assert!(json.contains("\"name\":\"plot\""), "{json}");
    assert!(json.contains("\"subtype\":\"RL\""), "{json}");
    assert!(json.contains("\"geospatial\":null"), "{json}");
    assert!(json.contains("\"Custom\":42"), "{json}");

    let cleared = temp_file("cleared.pdf", b"");
    let output = binary()
        .args([
            "clear-page-viewports",
            out.to_str().expect("path"),
            "--page",
            "1",
            "--out",
            cleared.to_str().expect("path"),
        ])
        .output()
        .expect("spawn");
    assert!(output.status.success(), "{}", stdout(&output));
    let document = pdf2::Document::open(std::fs::read(&cleared).expect("read")).expect("opens");
    assert!(document.page_viewports(0).expect("viewports").is_empty());
    assert_eq!(document.page(0).expect("page").rotate, 90);
}

#[test]
fn set_page_viewports_refuses_bad_json_and_usage() {
    let file = temp_file(
        "bad.pdf",
        &pdf(&[
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>",
        ]),
    );
    let out = temp_file("bad-out.pdf", b"");
    let missing_bbox = temp_file("missing-bbox.json", br#"[{"name": "x"}]"#);
    let output = binary()
        .args([
            "set-page-viewports",
            file.to_str().expect("path"),
            "--page",
            "1",
            "--viewports",
            missing_bbox.to_str().expect("path"),
            "--out",
            out.to_str().expect("path"),
        ])
        .output()
        .expect("spawn");
    assert!(!output.status.success());
    let errors = String::from_utf8_lossy(&output.stderr);
    assert!(errors.contains("missing `bbox`"), "{errors}");

    let bad_bbox = temp_file("bad-bbox.json", br#"[{"bbox": [0, 0, 10]}]"#);
    let output = binary()
        .args([
            "set-page-viewports",
            file.to_str().expect("path"),
            "--page",
            "1",
            "--viewports",
            bad_bbox.to_str().expect("path"),
            "--out",
            out.to_str().expect("path"),
        ])
        .output()
        .expect("spawn");
    assert!(!output.status.success());

    let output = binary()
        .args(["page-viewports", file.to_str().expect("path")])
        .output()
        .expect("spawn");
    assert!(!output.status.success());
    assert!(stdout(&output).is_empty());
}
