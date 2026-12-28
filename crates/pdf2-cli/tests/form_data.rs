//! CLI tests for `export-form-data` and `import-form-data`.

use std::path::PathBuf;
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};

fn binary() -> Command {
    Command::new(env!("CARGO_BIN_EXE_pdf2"))
}

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures")
        .join(name)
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
        "pdf2-cli-form-data-{}-{}-{suffix}",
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

#[test]
fn export_import_round_trips_through_json_files() {
    let forms = fixture("forms-fill.pdf");
    let forms_text = forms.to_str().expect("utf-8");
    let filled_text = temp("filled-text.pdf");
    assert_ok(&run(&[
        "fill",
        forms_text,
        "Name.First",
        "Ada",
        "--out",
        filled_text.0.to_str().expect("utf-8"),
    ]));
    let filled_button = temp("filled-button.pdf");
    assert_ok(&run(&[
        "set-button",
        filled_text.0.to_str().expect("utf-8"),
        "Agree",
        "On",
        "--out",
        filled_button.0.to_str().expect("utf-8"),
    ]));
    let filled = temp("filled.pdf");
    assert_ok(&run(&[
        "set-choice",
        filled_button.0.to_str().expect("utf-8"),
        "Choice",
        "alpha",
        "--out",
        filled.0.to_str().expect("utf-8"),
    ]));

    let data = temp("data.json");
    let exported = assert_ok(&run(&[
        "export-form-data",
        filled.0.to_str().expect("utf-8"),
        "--out",
        data.0.to_str().expect("utf-8"),
    ]));
    assert!(exported.contains("form fields"), "{exported}");
    let json = std::fs::read_to_string(&data.0).expect("exported JSON");
    assert!(json.contains("\"name\":\"Name.First\""), "{json}");
    assert!(json.contains("\"value\":\"Ada\""), "{json}");
    assert!(json.contains("\"name\":\"Agree\""), "{json}");
    assert!(json.contains("\"value\":\"On\""), "{json}");
    assert!(json.contains("\"export\":\"alpha\""), "{json}");
    assert!(json.contains("\"display\":\"Alpha display\""), "{json}");
    let stdout = assert_ok(&run(&[
        "export-form-data",
        filled.0.to_str().expect("utf-8"),
        "--json",
    ]));
    assert_eq!(stdout.trim_end(), json.trim_end());

    let imported = temp("imported.pdf");
    let report = assert_ok(&run(&[
        "import-form-data",
        forms_text,
        data.0.to_str().expect("utf-8"),
        "--out",
        imported.0.to_str().expect("utf-8"),
        "--json",
    ]));
    assert!(report.contains("\"fields\":7"), "{report}");
    let reexported = temp("reexported.json");
    assert_ok(&run(&[
        "export-form-data",
        imported.0.to_str().expect("utf-8"),
        "--out",
        reexported.0.to_str().expect("utf-8"),
    ]));
    assert_eq!(
        std::fs::read(&data.0).expect("data"),
        std::fs::read(&reexported.0).expect("reexported"),
        "imported form data must re-export identically"
    );
}

#[test]
fn import_refuses_bad_json_kinds_and_fields_without_writing() {
    let forms = fixture("forms-fill.pdf");
    let forms_text = forms.to_str().expect("utf-8");

    let unknown = write_temp(
        "unknown.json",
        br#"{"fields":[
          {"name":"Name.First","kind":"Tx","value":"Changed","values":[],"default":null,"choices":[]},
          {"name":"Missing","kind":"Tx","value":"x","values":[],"default":null,"choices":[]}
        ]}"#,
    );
    let out = temp("unknown-out.pdf");
    let output = run(&[
        "import-form-data",
        forms_text,
        unknown.0.to_str().expect("utf-8"),
        "--out",
        out.0.to_str().expect("utf-8"),
    ]);
    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stderr).contains("Missing"));
    assert!(!out.0.exists(), "refused import wrote output");

    let wrong_kind = write_temp(
        "wrong-kind.json",
        br#"{"fields":[
          {"name":"Name.First","kind":"Ch","value":"alpha","values":[],"default":null,"choices":[]}
        ]}"#,
    );
    let output = run(&[
        "import-form-data",
        forms_text,
        wrong_kind.0.to_str().expect("utf-8"),
        "--out",
        out.0.to_str().expect("utf-8"),
    ]);
    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stderr).contains("Name.First"));
    assert!(!out.0.exists(), "wrong-kind import wrote output");

    let malformed = write_temp("malformed.json", b"{\"fields\":[");
    let output = run(&[
        "import-form-data",
        forms_text,
        malformed.0.to_str().expect("utf-8"),
        "--out",
        out.0.to_str().expect("utf-8"),
    ]);
    assert_eq!(output.status.code(), Some(2));
    assert!(!out.0.exists(), "malformed import wrote output");

    // A missing --out is a usage error (exit 1), not an input error.
    let valid = write_temp("valid.json", br#"{"fields":[]}"#);
    let output = run(&[
        "import-form-data",
        forms_text,
        valid.0.to_str().expect("utf-8"),
    ]);
    assert_eq!(output.status.code(), Some(1));
    assert!(!out.0.exists());
}

fn fdf(fields: &str) -> Vec<u8> {
    format!(
        "%FDF-1.2\n1 0 obj\n<< /FDF << /Fields [{fields}] >> >>\nendobj\n\
         trailer\n<< /Root 1 0 R >>\n%%EOF\n"
    )
    .into_bytes()
}

#[test]
fn export_import_round_trips_through_fdf_files() {
    let forms = fixture("forms-fill.pdf");
    let forms_text = forms.to_str().expect("utf-8");
    let filled_text = temp("fdf-filled-text.pdf");
    assert_ok(&run(&[
        "fill",
        forms_text,
        "Name.First",
        "Ada (L.)",
        "--out",
        filled_text.0.to_str().expect("utf-8"),
    ]));
    let filled_button = temp("fdf-filled-button.pdf");
    assert_ok(&run(&[
        "set-button",
        filled_text.0.to_str().expect("utf-8"),
        "Agree",
        "On",
        "--out",
        filled_button.0.to_str().expect("utf-8"),
    ]));
    let filled = temp("fdf-filled.pdf");
    assert_ok(&run(&[
        "set-choice",
        filled_button.0.to_str().expect("utf-8"),
        "Choice",
        "alpha",
        "--out",
        filled.0.to_str().expect("utf-8"),
    ]));

    let default_json = assert_ok(&run(&["export-form-data", forms_text, "--json"]));
    let explicit_json = assert_ok(&run(&[
        "export-form-data",
        forms_text,
        "--format",
        "json",
        "--json",
    ]));
    assert_eq!(default_json, explicit_json, "default format stays JSON");

    let data = temp("data.fdf");
    let exported = assert_ok(&run(&[
        "export-form-data",
        filled.0.to_str().expect("utf-8"),
        "--format",
        "fdf",
        "--out",
        data.0.to_str().expect("utf-8"),
    ]));
    assert!(exported.contains("form fields"), "{exported}");
    let bytes = std::fs::read(&data.0).expect("exported FDF");
    assert!(
        bytes.starts_with(b"%FDF-1.2\n1 0 obj\n<< /FDF << /Fields ["),
        "{bytes:?}"
    );
    let text = String::from_utf8(bytes).expect("FDF is ASCII escaped");
    assert!(
        text.contains("/T (Name.First) /FT /Tx /V (Ada \\(L.\\))"),
        "{text}"
    );
    assert!(text.contains("/T (Agree) /FT /Btn /V /On"), "{text}");
    assert!(text.contains("/FT /Ch") && text.contains("/I ["), "{text}");

    let imported = temp("fdf-imported.pdf");
    let report = assert_ok(&run(&[
        "import-form-data",
        forms_text,
        data.0.to_str().expect("utf-8"),
        "--format",
        "fdf",
        "--out",
        imported.0.to_str().expect("utf-8"),
        "--json",
    ]));
    assert!(report.contains("\"fields\":7"), "{report}");
    let reexported = temp("reexported.fdf");
    assert_ok(&run(&[
        "export-form-data",
        imported.0.to_str().expect("utf-8"),
        "--format",
        "fdf",
        "--out",
        reexported.0.to_str().expect("utf-8"),
    ]));
    assert_eq!(
        std::fs::read(&data.0).expect("data"),
        std::fs::read(&reexported.0).expect("reexported"),
        "imported form data must re-export as identical FDF"
    );
}

#[test]
fn import_fdf_refuses_malformed_truncated_unknown_and_over_cap_without_output() {
    let forms = fixture("forms-fill.pdf");
    let forms_text = forms.to_str().expect("utf-8");
    let out = temp("fdf-refused.pdf");
    let cases = vec![
        (
            write_temp(
                "unknown-field.fdf",
                &fdf("<< /T (Name.First) /FT /Tx /V (Changed) >> \
                     << /T (Missing) /FT /Tx /V (x) >>"),
            ),
            "Missing",
        ),
        (
            write_temp("truncated.fdf", b"%FDF-1.2\n1 0 obj\n<< /FDF << /Fields ["),
            "unexpected end",
        ),
        (write_temp("header.fdf", b"%PDF-2.0\n"), "FDF header"),
        (
            write_temp(
                "unknown-key.fdf",
                &fdf("<< /T (Name.First) /FT /Tx /V (Changed) /Bogus 1 >>"),
            ),
            "unknown key /Bogus",
        ),
        (
            write_temp(
                "over-cap.fdf",
                &fdf(&format!(
                    "<< /T (Name.First) /FT /Tx /V ({}) >>",
                    "a".repeat(4097)
                )),
            ),
            "limit",
        ),
    ];
    for (file, needle) in cases {
        let output = run(&[
            "import-form-data",
            forms_text,
            file.0.to_str().expect("utf-8"),
            "--format",
            "fdf",
            "--out",
            out.0.to_str().expect("utf-8"),
        ]);
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(2), "stderr: {stderr}");
        assert!(stderr.contains(needle), "{needle}: {stderr}");
        assert!(!out.0.exists(), "refused import wrote output");
        assert!(
            output.stdout.is_empty(),
            "refused import printed stdout: {}",
            String::from_utf8_lossy(&output.stdout)
        );
    }

    let valid = write_temp("valid.fdf", &fdf("<< /T (Name.First) /FT /Tx /V (Ada) >>"));
    let output = run(&[
        "import-form-data",
        forms_text,
        valid.0.to_str().expect("utf-8"),
        "--format",
        "xml",
        "--out",
        out.0.to_str().expect("utf-8"),
    ]);
    assert_eq!(output.status.code(), Some(1));
    assert!(!out.0.exists());
    let output = run(&["export-form-data", forms_text, "--format", "fdf"]);
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    let output = run(&[
        "export-form-data",
        forms_text,
        "--format",
        "xml",
        "--out",
        out.0.to_str().expect("utf-8"),
    ]);
    assert_eq!(output.status.code(), Some(1));
    assert!(!out.0.exists());
}
