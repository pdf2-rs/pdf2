//! CLI round-trip and refusal tests for `/Extensions`, `/OutputIntents`,
//! catalog associated files and page presentation authoring.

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
        "pdf2-cli-catalog-extra-{}-{}-{suffix}",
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
        "<< /Type /Catalog /Pages 2 0 R >>",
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
fn extensions_round_trip_and_clear() {
    let input = write_temp("extensions.pdf", &pdf());
    let list = write_temp(
        "extensions.json",
        br#"[{"developer":"X","baseVersion":"2.0"},{"developer":"ADBE","baseVersion":"1.7","extensionLevel":3}]"#,
    );
    let out = temp("out.pdf");
    let stdout = assert_ok(&run(&[
        "set-extensions",
        input.0.to_str().expect("utf-8"),
        "--extensions",
        list.0.to_str().expect("utf-8"),
        "--out",
        out.0.to_str().expect("utf-8"),
        "--json",
    ]));
    assert!(stdout.contains("\"extensions\":2"), "{stdout}");
    let read = assert_ok(&run(&[
        "extensions",
        out.0.to_str().expect("utf-8"),
        "--json",
    ]));
    assert!(read.contains("\"developer\":\"ADBE\""), "{read}");
    assert!(read.contains("\"extensionLevel\":3"), "{read}");
    assert!(read.contains("\"developer\":\"X\""), "{read}");

    let failed = temp("failed.pdf");
    let bad = write_temp("bad.json", br#"[{"developer":"ADBE","extensionLevel":-1}]"#);
    refused(
        &[
            "set-extensions",
            input.0.to_str().expect("utf-8"),
            "--extensions",
            bad.0.to_str().expect("utf-8"),
            "--out",
            failed.0.to_str().expect("utf-8"),
        ],
        2,
        &failed,
    );
    let cleared = temp("cleared.pdf");
    assert_ok(&run(&[
        "clear-extensions",
        out.0.to_str().expect("utf-8"),
        "--out",
        cleared.0.to_str().expect("utf-8"),
    ]));
    let read = assert_ok(&run(&[
        "extensions",
        cleared.0.to_str().expect("utf-8"),
        "--json",
    ]));
    assert!(read.contains("\"extensions\":[]"), "{read}");
}

#[test]
fn output_intents_round_trip_profile_and_clear() {
    let input = write_temp("intents.pdf", &pdf());
    let profile = write_temp("profile.icc", b"ICC-profile-bytes");
    let list = write_temp(
        "intents.json",
        format!(
            r#"[{{"subtype":"GTS_PDFA1","outputConditionIdentifier":"FOGRA39","outputCondition":"Coated FOGRA39","registryName":"http://www.color.org","info":"Press profile","profileFile":"{}","profileComponents":4}}]"#,
            profile.0.display()
        )
        .as_bytes(),
    );
    let out = temp("out.pdf");
    let stdout = assert_ok(&run(&[
        "set-output-intents",
        input.0.to_str().expect("utf-8"),
        "--intents",
        list.0.to_str().expect("utf-8"),
        "--out",
        out.0.to_str().expect("utf-8"),
        "--json",
    ]));
    assert!(stdout.contains("\"outputIntents\":1"), "{stdout}");
    let read = assert_ok(&run(&["intents", out.0.to_str().expect("utf-8"), "--json"]));
    assert!(read.contains("\"subtype\":\"GTS_PDFA1\""), "{read}");
    assert!(
        read.contains("\"outputConditionIdentifier\":\"FOGRA39\""),
        "{read}"
    );
    let extracted = temp("extracted.icc");
    assert_ok(&run(&[
        "output-profile",
        out.0.to_str().expect("utf-8"),
        "--out",
        extracted.0.to_str().expect("utf-8"),
    ]));
    assert_eq!(
        std::fs::read(&extracted.0).expect("profile"),
        b"ICC-profile-bytes"
    );

    let failed = temp("failed.pdf");
    let missing_profile = write_temp(
        "missing-profile.json",
        br#"[{"subtype":"GTS_PDFA1","profileFile":"/definitely/missing.icc","profileComponents":4}]"#,
    );
    refused(
        &[
            "set-output-intents",
            input.0.to_str().expect("utf-8"),
            "--intents",
            missing_profile.0.to_str().expect("utf-8"),
            "--out",
            failed.0.to_str().expect("utf-8"),
        ],
        2,
        &failed,
    );
    let bad_components = write_temp(
        "bad-components.json",
        format!(
            r#"[{{"subtype":"GTS_PDFA1","profileFile":"{}","profileComponents":2}}]"#,
            profile.0.display()
        )
        .as_bytes(),
    );
    refused(
        &[
            "set-output-intents",
            input.0.to_str().expect("utf-8"),
            "--intents",
            bad_components.0.to_str().expect("utf-8"),
            "--out",
            failed.0.to_str().expect("utf-8"),
        ],
        2,
        &failed,
    );
    let cleared = temp("cleared.pdf");
    assert_ok(&run(&[
        "clear-output-intents",
        out.0.to_str().expect("utf-8"),
        "--out",
        cleared.0.to_str().expect("utf-8"),
    ]));
    let read = assert_ok(&run(&[
        "intents",
        cleared.0.to_str().expect("utf-8"),
        "--json",
    ]));
    assert!(read.contains("\"intents\":[]"), "{read}");
}

#[test]
fn attach_document_associates_with_catalog_and_presentation_round_trips() {
    let input = write_temp("input.pdf", &pdf());
    let payload = write_temp("payload.bin", b"policy bytes");
    let attached = temp("attached.pdf");
    assert_ok(&run(&[
        "attach",
        input.0.to_str().expect("utf-8"),
        "policy.xml",
        payload.0.to_str().expect("utf-8"),
        "--document",
        "--relationship",
        "Data",
        "--out",
        attached.0.to_str().expect("utf-8"),
    ]));
    let read = assert_ok(&run(&[
        "associated-files",
        attached.0.to_str().expect("utf-8"),
        "--json",
    ]));
    assert!(read.contains("\"filename\":\"policy.xml\""), "{read}");
    assert!(read.contains("\"relationship\":\"Data\""), "{read}");

    let transitioned = temp("transitioned.pdf");
    assert_ok(&run(&[
        "set-transition",
        attached.0.to_str().expect("utf-8"),
        "--page",
        "1",
        "--style",
        "Split",
        "--duration",
        "1.5",
        "--out",
        transitioned.0.to_str().expect("utf-8"),
    ]));
    let with_duration = temp("duration.pdf");
    assert_ok(&run(&[
        "set-duration",
        transitioned.0.to_str().expect("utf-8"),
        "--page",
        "1",
        "--seconds",
        "4",
        "--out",
        with_duration.0.to_str().expect("utf-8"),
    ]));
    let with_tabs = temp("tabs.pdf");
    assert_ok(&run(&[
        "set-tab-order",
        with_duration.0.to_str().expect("utf-8"),
        "--page",
        "1",
        "--order",
        "S",
        "--out",
        with_tabs.0.to_str().expect("utf-8"),
    ]));
    let document =
        pdf2::Document::open(std::fs::read(&with_tabs.0).expect("read")).expect("reopen");
    let transition = document
        .page_transition(0)
        .expect("transition")
        .expect("present");
    assert_eq!(transition.style.as_deref(), Some("Split"));
    assert_eq!(transition.duration, Some(1.5));
    assert_eq!(document.page_duration(0).expect("duration"), Some(4.0));
    assert_eq!(
        document.page_tab_order(0).expect("order").as_deref(),
        Some("S")
    );

    let failed = temp("failed.pdf");
    refused(
        &[
            "set-transition",
            with_tabs.0.to_str().expect("utf-8"),
            "--page",
            "1",
            "--style",
            "Bogus",
            "--out",
            failed.0.to_str().expect("utf-8"),
        ],
        2,
        &failed,
    );
    refused(
        &[
            "set-transition",
            with_tabs.0.to_str().expect("utf-8"),
            "--page",
            "1",
            "--out",
            failed.0.to_str().expect("utf-8"),
        ],
        1,
        &failed,
    );

    let cleared = temp("cleared.pdf");
    assert_ok(&run(&[
        "clear-transition",
        with_tabs.0.to_str().expect("utf-8"),
        "--page",
        "1",
        "--out",
        cleared.0.to_str().expect("utf-8"),
    ]));
    let cleared_dur = temp("cleared-dur.pdf");
    assert_ok(&run(&[
        "clear-duration",
        cleared.0.to_str().expect("utf-8"),
        "--page",
        "1",
        "--out",
        cleared_dur.0.to_str().expect("utf-8"),
    ]));
    let cleared_tabs = temp("cleared-tabs.pdf");
    assert_ok(&run(&[
        "clear-tab-order",
        cleared_dur.0.to_str().expect("utf-8"),
        "--page",
        "1",
        "--out",
        cleared_tabs.0.to_str().expect("utf-8"),
    ]));
    let document =
        pdf2::Document::open(std::fs::read(&cleared_tabs.0).expect("read")).expect("reopen");
    assert!(document.page_transition(0).expect("transition").is_none());
    assert!(document.page_duration(0).expect("duration").is_none());
    assert!(document.page_tab_order(0).expect("order").is_none());
}

#[test]
fn oversized_output_intent_profile_file_is_refused() {
    let input = write_temp("intents.pdf", &pdf());
    let profile = write_temp("huge.icc", &vec![b'x'; (16 << 20) + 1]);
    let list = write_temp(
        "huge-intents.json",
        format!(
            r#"[{{"subtype":"GTS_PDFA1","profileFile":"{}","profileComponents":4}}]"#,
            profile.0.display()
        )
        .as_bytes(),
    );
    let out = temp("out.pdf");
    let output = run(&[
        "set-output-intents",
        input.0.to_str().expect("utf-8"),
        "--intents",
        list.0.to_str().expect("utf-8"),
        "--out",
        out.0.to_str().expect("utf-8"),
    ]);
    assert_eq!(
        output.status.code(),
        Some(2),
        "stdout: {}, stderr: {}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("profile is over the 16777216-byte limit"),
        "{stderr}"
    );
    assert!(!out.0.exists(), "refused command wrote output");
}
