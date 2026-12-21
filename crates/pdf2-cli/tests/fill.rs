use std::path::PathBuf;
use std::process::Command;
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

fn temp_out() -> Temp {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let mut path = std::env::temp_dir();
    path.push(format!(
        "pdf2-cli-fill-{}-{}.pdf",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    Temp(path)
}

#[test]
fn fill_sets_a_text_field_and_round_trips() {
    let out = temp_out();
    let output = binary()
        .args([
            "fill",
            fixture("forms-fill.pdf").to_str().expect("utf-8"),
            "Bare",
            "hello",
            "--out",
            out.0.to_str().expect("utf-8"),
        ])
        .output()
        .expect("spawn pdf2");
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let saved = std::fs::read(&out.0).expect("read output");
    let document = pdf2::Document::open(&saved[..]).expect("reopen");
    let field = pdf2::field(&document, "Bare")
        .expect("field read")
        .expect("field present");
    assert_eq!(field.value, Some(pdf2::FieldValue::Text("hello".into())));
}

fn choice_pdf(field_object: &str) -> Vec<u8> {
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R /AcroForm 5 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>".to_owned(),
        field_object.to_owned(),
        "<< /Fields [4 0 R] >>".to_owned(),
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

#[test]
fn fill_sets_a_choice_field_and_records_the_selected_index() {
    let input = temp_out();
    std::fs::write(
        &input.0,
        choice_pdf("<< /T (Choice) /FT /Ch /Opt [(one) [(two) (Second)]] >>"),
    )
    .expect("write input");
    let out = temp_out();
    let output = binary()
        .args([
            "fill",
            input.0.to_str().expect("utf-8"),
            "Choice",
            "two",
            "--out",
            out.0.to_str().expect("utf-8"),
        ])
        .output()
        .expect("spawn pdf2");
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let saved = std::fs::read(&out.0).expect("read output");
    let document = pdf2::Document::open(&saved[..]).expect("reopen");
    let field = pdf2::field(&document, "Choice")
        .expect("field read")
        .expect("field present");
    assert_eq!(field.value, Some(pdf2::FieldValue::Text("two".into())));
    assert_eq!(field.selected_indices(&document).expect("indices"), vec![1]);
}

#[test]
fn fill_refuses_an_unknown_field_without_writing() {
    let out = temp_out();
    let output = binary()
        .args([
            "fill",
            fixture("forms-fill.pdf").to_str().expect("utf-8"),
            "Missing",
            "hello",
            "--out",
            out.0.to_str().expect("utf-8"),
        ])
        .output()
        .expect("spawn pdf2");
    assert_eq!(output.status.code(), Some(2));
    assert!(!out.0.exists());
}
