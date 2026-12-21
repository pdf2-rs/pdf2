//! CLI tests for `set-choice` and `regenerate-form-appearances`.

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
        "pdf2-cli-authoring-form-{}-{}-{suffix}",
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

fn choice_pdf() -> Vec<u8> {
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /AcroForm 6 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>",
        "<< /T (Choice) /FT /Ch /Opt [(one) [(two) (Second)]] >>",
        "<< /T (Pick) /FT /Ch /Ff 2097152 /Opt [(one) [(two) (Second)]] >>",
        "<< /Fields [4 0 R 5 0 R] >>",
    ])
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

fn field_value(path: &std::path::Path, name: &str) -> String {
    assert_ok(&run(&[
        "form-field",
        path.to_str().expect("utf-8"),
        name,
        "--json",
    ]))
}

#[test]
fn set_choice_writes_single_multi_and_clears() {
    let input = write_temp("choice.pdf", &choice_pdf());
    let out = temp("out.pdf");
    let output = run(&[
        "set-choice",
        input.0.to_str().expect("utf-8"),
        "Choice",
        "two",
        "--out",
        out.0.to_str().expect("utf-8"),
        "--json",
    ]);
    let stdout = assert_ok(&output);
    assert!(stdout.contains("\"field\":\"Choice\""), "{stdout}");
    assert!(stdout.contains("\"values\":[\"two\"]"), "{stdout}");
    assert!(stdout.contains("\"needAppearances\":null"), "{stdout}");
    let text = field_value(&out.0, "Choice");
    assert!(text.contains("\"value\":\"two\""), "{text}");
    let document = pdf2::Document::open(&std::fs::read(&out.0).expect("read")[..]).expect("reopen");
    let field = pdf2::field(&document, "Choice")
        .expect("lookup")
        .expect("field");
    assert_eq!(field.selected_indices(&document).expect("indices"), vec![1]);

    let multi = temp("multi.pdf");
    let output = run(&[
        "set-choice",
        input.0.to_str().expect("utf-8"),
        "Pick",
        "Second",
        "one",
        "--out",
        multi.0.to_str().expect("utf-8"),
    ]);
    assert_ok(&output);
    let document =
        pdf2::Document::open(&std::fs::read(&multi.0).expect("read")[..]).expect("reopen");
    let field = pdf2::field(&document, "Pick")
        .expect("lookup")
        .expect("field");
    assert_eq!(
        field.choice_values(&document).expect("values"),
        vec!["one".to_owned(), "two".to_owned()]
    );
    assert_eq!(
        field.selected_indices(&document).expect("indices"),
        vec![0, 1]
    );

    let cleared = temp("cleared.pdf");
    let output = run(&[
        "set-choice",
        input.0.to_str().expect("utf-8"),
        "Pick",
        "--clear",
        "--out",
        cleared.0.to_str().expect("utf-8"),
    ]);
    assert_ok(&output);
    let document =
        pdf2::Document::open(&std::fs::read(&cleared.0).expect("read")[..]).expect("reopen");
    let field = pdf2::field(&document, "Pick")
        .expect("lookup")
        .expect("field");
    assert!(field.choice_values(&document).expect("values").is_empty());
    assert!(
        field
            .selected_indices(&document)
            .expect("indices")
            .is_empty()
    );
}

#[test]
fn set_choice_handles_need_appearances_modes() {
    let input = write_temp("choice.pdf", &choice_pdf());
    let out = temp("need.pdf");
    let output = run(&[
        "set-choice",
        input.0.to_str().expect("utf-8"),
        "Choice",
        "one",
        "--need-appearances",
        "--out",
        out.0.to_str().expect("utf-8"),
        "--json",
    ]);
    let stdout = assert_ok(&output);
    assert!(stdout.contains("\"needAppearances\":true"), "{stdout}");
    let document = pdf2::Document::open(&std::fs::read(&out.0).expect("read")[..]).expect("reopen");
    let catalog = document.catalog().expect("catalog");
    let acro = catalog
        .as_dict()
        .and_then(|dict| dict.get(b"AcroForm"))
        .and_then(|value| value.as_reference())
        .expect("AcroForm reference");
    let acro = document.get_object(acro).expect("AcroForm");
    assert_eq!(
        acro.as_dict().and_then(|dict| dict.get(b"NeedAppearances")),
        Some(&pdf2::Object::Boolean(true))
    );

    let refused = temp("refused.pdf");
    let output = run(&[
        "set-choice",
        input.0.to_str().expect("utf-8"),
        "Choice",
        "one",
        "--no-appearances",
        "--out",
        refused.0.to_str().expect("utf-8"),
    ]);
    assert_eq!(output.status.code(), Some(2));
    assert!(!refused.0.exists());
}

#[test]
fn set_choice_refuses_bad_values_and_usage() {
    let input = write_temp("choice.pdf", &choice_pdf());
    let path = input.0.to_str().expect("utf-8");
    for (extra, code) in [
        (vec!["Choice", "one", "two"], Some(2)),
        (vec!["Choice", "nope"], Some(2)),
        (vec!["Missing", "one"], Some(2)),
        (vec!["Choice"], Some(1)),
        (vec!["Choice", "--clear", "one"], Some(1)),
        (
            vec!["Choice", "one", "--need-appearances", "--no-appearances"],
            Some(1),
        ),
        (vec!["Choice", "one", "--bogus"], Some(1)),
    ] {
        let out = temp("bad.pdf");
        let mut args = vec!["set-choice", path];
        args.extend(extra.iter().copied());
        args.extend(["--out", out.0.to_str().expect("utf-8")]);
        let output = run(&args);
        assert_eq!(output.status.code(), code, "{extra:?}");
        assert!(!out.0.exists(), "{extra:?} left output");
    }
}

fn appearance_content(document: &pdf2::Document, name: &str) -> String {
    let field = pdf2::field(document, name)
        .expect("lookup")
        .expect("field present");
    let ap = field.widgets[0]
        .dict
        .get(b"AP")
        .and_then(pdf2::Object::as_dict)
        .expect("/AP");
    let Some(pdf2::Object::Reference(id)) = ap.get(b"N") else {
        panic!("expected indirect appearance stream");
    };
    let pdf2::Object::Stream(stream) = document.get_object(*id).expect("stream") else {
        panic!("expected stream");
    };
    String::from_utf8_lossy(stream.data()).into_owned()
}

#[test]
fn regenerate_form_appearances_rebuilds_widget_appearances() {
    let seeded_text = temp("seeded-text.pdf");
    let output = run(&[
        "fill",
        fixture("forms-fill.pdf").to_str().expect("utf-8"),
        "Name.First",
        "Ada",
        "--need-appearances",
        "--out",
        seeded_text.0.to_str().expect("utf-8"),
    ]);
    assert_ok(&output);
    let seeded = temp("seeded.pdf");
    let output = run(&[
        "set-choice",
        seeded_text.0.to_str().expect("utf-8"),
        "Choice",
        "alpha",
        "--need-appearances",
        "--out",
        seeded.0.to_str().expect("utf-8"),
    ]);
    assert_ok(&output);
    let out = temp("regenerated.pdf");
    let output = run(&[
        "regenerate-form-appearances",
        seeded.0.to_str().expect("utf-8"),
        "--out",
        out.0.to_str().expect("utf-8"),
        "--json",
    ]);
    let stdout = assert_ok(&output);
    assert!(stdout.contains("\"out\":"), "{stdout}");
    let document = pdf2::Document::open(&std::fs::read(&out.0).expect("read")[..]).expect("reopen");
    let content = appearance_content(&document, "Name.First");
    assert!(content.contains("(Ada) Tj"), "{content}");
    let choice = appearance_content(&document, "Choice");
    assert!(choice.contains("Alpha display"), "{choice}");
    let text = field_value(&out.0, "Name.First");
    assert!(text.contains("\"value\":\"Ada\""), "{text}");
    let catalog = document.catalog().expect("catalog");
    let acro = catalog
        .as_dict()
        .and_then(|dict| dict.get(b"AcroForm"))
        .and_then(|value| value.as_reference())
        .expect("AcroForm reference");
    let acro = document.get_object(acro).expect("AcroForm");
    assert_eq!(
        acro.as_dict().and_then(|dict| dict.get(b"NeedAppearances")),
        None
    );
}

#[test]
fn usage_lists_the_grouped_authoring_commands() {
    let output = run(&["--help"]);
    let text = assert_ok(&output);
    for command in [
        "set-choice",
        "regenerate-form-appearances",
        "set-measurement",
        "clear-measurement",
        "set-geospatial",
        "clear-geospatial",
        "set-requirements",
        "clear-requirements",
        "set-piece-info",
        "clear-piece-info",
    ] {
        assert!(text.contains(command), "usage omits `{command}`");
    }
}
