//! CLI tests for named destination authoring, named-destination links and
//! named open actions.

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
        "pdf2-cli-named-{}-{}-{suffix}",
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
        "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>",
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

fn pdf_with_destination() -> Vec<u8> {
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R /Names << /Dests << /Names [(start) [3 0 R /Fit]] >> >> >>",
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
fn set_and_clear_named_destinations_round_trip_and_refuse_bad_json() {
    let input = write_temp("input.pdf", &pdf());
    let destinations = write_temp(
        "destinations.json",
        br#"[
            {"name": "start", "destination": {"page": 1, "view": "fit"}},
            {"name": "end", "page": 2},
            {"name": "jm", "destination": {"page": 2, "view": "xyz", "left": 10, "top": 20, "zoom": 1.5}}
        ]"#,
    );
    let out = temp("out.pdf");
    let stdout = assert_ok(&run(&[
        "set-named-destinations",
        input.0.to_str().expect("utf-8"),
        "--destinations",
        destinations.0.to_str().expect("utf-8"),
        "--out",
        out.0.to_str().expect("utf-8"),
        "--json",
    ]));
    assert!(stdout.contains("\"destinations\":3"), "{stdout}");
    let document = pdf2::Document::open(std::fs::read(&out.0).expect("read")).expect("reopen");
    assert_eq!(
        document.named_destination_names().expect("names"),
        ["end", "jm", "start"]
    );
    let jm = document
        .named_destination("jm")
        .expect("lookup")
        .expect("present");
    assert_eq!(jm.destination.page, Some(1));
    assert_eq!(jm.destination.kind, pdf2::DestinationKind::Xyz);

    let listing = assert_ok(&run(&[
        "destinations",
        out.0.to_str().expect("utf-8"),
        "--json",
    ]));
    assert!(listing.contains("\"name\":\"jm\""), "{listing}");
    assert!(listing.contains("\"page\":2"), "{listing}");
    assert!(listing.contains("\"kind\":\"xyz\""), "{listing}");

    let cleared = temp("cleared.pdf");
    let stdout = assert_ok(&run(&[
        "clear-named-destinations",
        out.0.to_str().expect("utf-8"),
        "--out",
        cleared.0.to_str().expect("utf-8"),
        "--json",
    ]));
    assert!(stdout.contains("\"out\""), "{stdout}");
    let document = pdf2::Document::open(std::fs::read(&cleared.0).expect("read")).expect("reopen");
    assert!(document.named_destinations().expect("named").is_empty());

    let bad_cases = [
        (
            "unknown.json",
            "[{\"name\":\"x\",\"page\":1,\"extra\":true}]",
        ),
        ("missing.json", "[{\"name\":\"x\"}]"),
        ("zero.json", "[{\"name\":\"x\",\"page\":0}]"),
        (
            "both.json",
            "[{\"name\":\"x\",\"page\":1,\"destination\":{\"page\":1}}]",
        ),
        (
            "view.json",
            "[{\"name\":\"x\",\"destination\":{\"page\":1,\"view\":\"nope\"}}]",
        ),
        ("far.json", "[{\"name\":\"x\",\"page\":9}]"),
        (
            "dup.json",
            "[{\"name\":\"x\",\"page\":1},{\"name\":\"x\",\"page\":2}]",
        ),
        ("empty.json", "[{\"name\":\"\",\"page\":1}]"),
        ("malformed.json", "not json"),
    ];
    for (suffix, content) in bad_cases {
        let json = write_temp(suffix, content.as_bytes());
        let out = temp("refused.pdf");
        refused(
            &[
                "set-named-destinations",
                input.0.to_str().expect("utf-8"),
                "--destinations",
                json.0.to_str().expect("utf-8"),
                "--out",
                out.0.to_str().expect("utf-8"),
            ],
            2,
            &out,
        );
    }
    let out = temp("refused.pdf");
    refused(
        &[
            "set-named-destinations",
            input.0.to_str().expect("utf-8"),
            "--out",
            out.0.to_str().expect("utf-8"),
        ],
        1,
        &out,
    );
}

#[test]
fn named_links_and_open_action_destination_round_trip_and_refuse() {
    let input = write_temp("start.pdf", &pdf_with_destination());
    let linked = temp("linked.pdf");
    let stdout = assert_ok(&run(&[
        "add-link",
        input.0.to_str().expect("utf-8"),
        "--page",
        "1",
        "--rect",
        "10",
        "10",
        "50",
        "50",
        "--named-dest",
        "start",
        "--out",
        linked.0.to_str().expect("utf-8"),
        "--json",
    ]));
    assert!(stdout.contains("\"subtype\":\"Link\""), "{stdout}");
    let document = pdf2::Document::open(std::fs::read(&linked.0).expect("read")).expect("reopen");
    let links = document.links().expect("links");
    assert_eq!(links.len(), 1);
    let pdf2::LinkAction::GoTo(destination) = &links[0].1.action else {
        panic!("named link should resolve to /GoTo");
    };
    assert_eq!(destination.page, Some(0));
    assert_eq!(destination.kind, pdf2::DestinationKind::Fit);
    let listing = assert_ok(&run(&[
        "links",
        linked.0.to_str().expect("utf-8"),
        "--json",
    ]));
    assert!(listing.contains("\"action\":\"goto\""), "{listing}");
    assert!(listing.contains("\"target\":1"), "{listing}");

    let acted = temp("acted.pdf");
    let stdout = assert_ok(&run(&[
        "set-open-action",
        input.0.to_str().expect("utf-8"),
        "--dest",
        "start",
        "--out",
        acted.0.to_str().expect("utf-8"),
        "--json",
    ]));
    assert!(stdout.contains("\"out\""), "{stdout}");
    let document = pdf2::Document::open(std::fs::read(&acted.0).expect("read")).expect("reopen");
    assert!(matches!(
        document.open_action().expect("open action"),
        Some(pdf2::LinkAction::GoTo(destination)) if destination.page == Some(0)
    ));
    let listing = assert_ok(&run(&[
        "open-action",
        acted.0.to_str().expect("utf-8"),
        "--json",
    ]));
    assert!(listing.contains("\"action\":\"goto\""), "{listing}");
    assert!(listing.contains("\"page\":1"), "{listing}");

    let out = temp("refused.pdf");
    refused(
        &[
            "add-link",
            input.0.to_str().expect("utf-8"),
            "--page",
            "1",
            "--rect",
            "10",
            "10",
            "50",
            "50",
            "--named-dest",
            "start",
            "--fit",
            "--out",
            out.0.to_str().expect("utf-8"),
        ],
        1,
        &out,
    );
    refused(
        &[
            "add-link",
            input.0.to_str().expect("utf-8"),
            "--page",
            "1",
            "--rect",
            "10",
            "10",
            "50",
            "50",
            "--named-dest",
            "start",
            "--uri",
            "https://example.test/",
            "--out",
            out.0.to_str().expect("utf-8"),
        ],
        1,
        &out,
    );
    refused(
        &[
            "add-link",
            input.0.to_str().expect("utf-8"),
            "--page",
            "1",
            "--rect",
            "10",
            "10",
            "50",
            "50",
            "--named-dest",
            "",
            "--out",
            out.0.to_str().expect("utf-8"),
        ],
        2,
        &out,
    );
    refused(
        &[
            "set-open-action",
            input.0.to_str().expect("utf-8"),
            "--dest",
            "missing",
            "--out",
            out.0.to_str().expect("utf-8"),
        ],
        2,
        &out,
    );
    refused(
        &[
            "set-open-action",
            input.0.to_str().expect("utf-8"),
            "--dest",
            "start",
            "--uri",
            "https://example.test/",
            "--out",
            out.0.to_str().expect("utf-8"),
        ],
        1,
        &out,
    );
}
