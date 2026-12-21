//! CLI tests for catalog viewer preferences, page mode, page layout and
//! clearing page labels.

use std::path::PathBuf;
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};

fn binary() -> Command {
    Command::new(env!("CARGO_BIN_EXE_pdf2"))
}

struct Temp(PathBuf);

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn temp(suffix: &str) -> Temp {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let mut path = std::env::temp_dir();
    path.push(format!(
        "pdf2-cli-authoring-doc-{}-{}-{suffix}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    Temp(path)
}

fn write_temp(suffix: &str, bytes: &[u8]) -> Temp {
    let file = temp(suffix);
    std::fs::write(&file.0, bytes).expect("write temp file");
    file
}

fn pdf() -> Vec<u8> {
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R /PageLabels << /Nums [0 << /S /D /P (p-) >>] >> >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>",
    ];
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

fn run(args: &[&str]) -> Output {
    binary().args(args).output().expect("spawn pdf2")
}

fn assert_ok(output: &Output) -> String {
    assert!(
        output.status.success(),
        "exit {:?}, stderr: {}",
        output.status.code(),
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn refused(args: &[&str], code: i32, out: &Temp) {
    let output = run(args);
    assert_eq!(
        output.status.code(),
        Some(code),
        "stdout: {}, stderr: {}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(!out.0.exists(), "refused command wrote output");
}

#[test]
fn viewer_preferences_set_and_clear_round_trip() {
    let input = write_temp("viewer.pdf", &pdf());
    let prefs = write_temp(
        "prefs.json",
        br#"{
            "hideToolbar": true,
            "displayDocTitle": true,
            "directionRightToLeft": true,
            "printScalingNone": true,
            "pickTrayByPdfSize": true,
            "nonFullScreenPageMode": "UseOutlines",
            "duplex": "DuplexFlipLongEdge"
        }"#,
    );
    let out = temp("out.pdf");
    let stdout = assert_ok(&run(&[
        "set-viewer-preferences",
        input.0.to_str().expect("utf-8"),
        "--preferences",
        prefs.0.to_str().expect("utf-8"),
        "--out",
        out.0.to_str().expect("utf-8"),
        "--json",
    ]));
    assert!(stdout.contains("\"out\""), "{stdout}");
    let document = pdf2::Document::open(std::fs::read(&out.0).expect("read")).expect("reopen");
    let written = document.viewer_preferences().expect("prefs").expect("set");
    assert!(written.hide_toolbar);
    assert!(written.display_doc_title);
    assert!(written.direction_right_to_left);
    assert!(written.print_scaling_none);
    assert!(written.pick_tray_by_pdf_size);
    assert_eq!(
        written.non_full_screen_page_mode.as_deref(),
        Some("UseOutlines")
    );
    assert_eq!(written.duplex.as_deref(), Some("DuplexFlipLongEdge"));

    let cleared = temp("cleared.pdf");
    assert_ok(&run(&[
        "clear-viewer-preferences",
        out.0.to_str().expect("utf-8"),
        "--out",
        cleared.0.to_str().expect("utf-8"),
    ]));
    let document = pdf2::Document::open(std::fs::read(&cleared.0).expect("read")).expect("reopen");
    assert_eq!(document.viewer_preferences().expect("prefs"), None);
}

#[test]
fn set_viewer_preferences_refuses_bad_json_and_empty_names() {
    let input = write_temp("viewer-bad.pdf", &pdf());
    let out = temp("refused.pdf");
    let unknown = write_temp("unknown.json", br#"{"hideToolbar":true,"bogus":1}"#);
    refused(
        &[
            "set-viewer-preferences",
            input.0.to_str().expect("utf-8"),
            "--preferences",
            unknown.0.to_str().expect("utf-8"),
            "--out",
            out.0.to_str().expect("utf-8"),
        ],
        2,
        &out,
    );
    let wrong_type = write_temp("wrong.json", br#"{"hideToolbar":"yes"}"#);
    refused(
        &[
            "set-viewer-preferences",
            input.0.to_str().expect("utf-8"),
            "--preferences",
            wrong_type.0.to_str().expect("utf-8"),
            "--out",
            out.0.to_str().expect("utf-8"),
        ],
        2,
        &out,
    );
    let empty_name = write_temp("empty-name.json", br#"{"duplex":""}"#);
    refused(
        &[
            "set-viewer-preferences",
            input.0.to_str().expect("utf-8"),
            "--preferences",
            empty_name.0.to_str().expect("utf-8"),
            "--out",
            out.0.to_str().expect("utf-8"),
        ],
        2,
        &out,
    );
}

#[test]
fn page_mode_and_layout_set_clear_and_refuse_unknown() {
    let input = write_temp("mode.pdf", &pdf());
    let mode_out = temp("mode-out.pdf");
    assert_ok(&run(&[
        "set-page-mode",
        input.0.to_str().expect("utf-8"),
        "--mode",
        "UseOutlines",
        "--out",
        mode_out.0.to_str().expect("utf-8"),
    ]));
    let document = pdf2::Document::open(std::fs::read(&mode_out.0).expect("read")).expect("reopen");
    assert_eq!(
        document.document_page_mode().expect("mode"),
        Some("UseOutlines".to_owned())
    );

    let layout_out = temp("layout-out.pdf");
    assert_ok(&run(&[
        "set-page-layout",
        input.0.to_str().expect("utf-8"),
        "--layout",
        "TwoColumnLeft",
        "--out",
        layout_out.0.to_str().expect("utf-8"),
    ]));
    let document =
        pdf2::Document::open(std::fs::read(&layout_out.0).expect("read")).expect("reopen");
    assert_eq!(
        document.document_page_layout().expect("layout"),
        Some("TwoColumnLeft".to_owned())
    );

    let cleared = temp("cleared.pdf");
    assert_ok(&run(&[
        "set-page-mode",
        mode_out.0.to_str().expect("utf-8"),
        "--mode",
        "none",
        "--out",
        cleared.0.to_str().expect("utf-8"),
    ]));
    let document = pdf2::Document::open(std::fs::read(&cleared.0).expect("read")).expect("reopen");
    assert_eq!(document.document_page_mode().expect("mode"), None);

    let refused_out = temp("bad.pdf");
    refused(
        &[
            "set-page-mode",
            input.0.to_str().expect("utf-8"),
            "--mode",
            "Bogus",
            "--out",
            refused_out.0.to_str().expect("utf-8"),
        ],
        1,
        &refused_out,
    );
    refused(
        &[
            "set-page-layout",
            input.0.to_str().expect("utf-8"),
            "--layout",
            "Bogus",
            "--out",
            refused_out.0.to_str().expect("utf-8"),
        ],
        1,
        &refused_out,
    );
}

#[test]
fn clear_page_labels_removes_labels() {
    let input = write_temp("labels.pdf", &pdf());
    let out = temp("labels-out.pdf");
    let stdout = assert_ok(&run(&[
        "clear-page-labels",
        input.0.to_str().expect("utf-8"),
        "--out",
        out.0.to_str().expect("utf-8"),
    ]));
    assert!(stdout.contains("page labels cleared"), "{stdout}");
    let document = pdf2::Document::open(std::fs::read(&out.0).expect("read")).expect("reopen");
    assert!(document.page_labels().expect("labels").is_empty());
    assert!(
        !document
            .catalog_dict()
            .expect("catalog")
            .contains_key(b"PageLabels")
    );
}
