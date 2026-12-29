use std::path::PathBuf;
use std::process::{Command, Output};

use pdf2::Document;

fn binary() -> Command {
    Command::new(env!("CARGO_BIN_EXE_pdf2"))
}

fn temp_file(name: &str, bytes: &[u8]) -> PathBuf {
    let mut path = std::env::temp_dir();
    path.push(format!("pdf2-as-{}-{name}", std::process::id()));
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

fn appearance_fixture() -> Vec<u8> {
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R 5 0 R] >>",
        "<< /Type /Annot /Subtype /Square /Rect [10 10 50 50] /AS /On \
         /AP << /N << /On 6 0 R /Off 7 0 R >> >> >>",
        "<< /Type /Annot /Subtype /Square /Rect [60 10 100 50] /AP << /N 6 0 R >> >>",
        "<< /Length 23 /Type /XObject /Subtype /Form /BBox [0 0 10 10] >>\n\
         stream\n0 1 0 rg 0 0 10 10 re f\nendstream",
        "<< /Length 23 /Type /XObject /Subtype /Form /BBox [0 0 10 10] >>\n\
         stream\n1 0 0 rg 0 0 10 10 re f\nendstream",
    ])
}

fn run(args: &[&str]) -> Output {
    binary().args(args).output().expect("runs")
}

#[test]
fn annotation_properties_command_sets_reads_clears_and_refuses_appearance_state() {
    let file = temp_file("appearance.pdf", &appearance_fixture());
    let spec = temp_file("set.json", br#"{"appearanceState":"Off"}"#);
    let out = temp_file("set-out.pdf", b"");
    let output = run(&[
        "set-annotation-properties",
        file.to_str().expect("path"),
        "--page",
        "1",
        "--annotation",
        "1",
        "--spec",
        spec.to_str().expect("path"),
        "--out",
        out.to_str().expect("path"),
    ]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let doc = Document::open(std::fs::read(&out).expect("read")).expect("opens");
    assert_eq!(
        doc.page_annotation_appearance_states(0).expect("states"),
        vec![Some("Off".to_owned()), None]
    );

    let clear = temp_file("clear.json", br#"{"appearanceState":null}"#);
    let cleared = temp_file("cleared.pdf", b"");
    let output = run(&[
        "set-annotation-properties",
        out.to_str().expect("path"),
        "--page",
        "1",
        "--annotation",
        "1",
        "--spec",
        clear.to_str().expect("path"),
        "--out",
        cleared.to_str().expect("path"),
    ]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let doc = Document::open(std::fs::read(&cleared).expect("read")).expect("opens");
    assert_eq!(
        doc.page_annotation_appearance_states(0).expect("states"),
        vec![None, None]
    );

    let missing = temp_file("missing.json", br#"{"appearanceState":"Missing"}"#);
    let refused = temp_file("refused.pdf", b"unchanged");
    let output = run(&[
        "set-annotation-properties",
        file.to_str().expect("path"),
        "--page",
        "1",
        "--annotation",
        "1",
        "--spec",
        missing.to_str().expect("path"),
        "--out",
        refused.to_str().expect("path"),
    ]);
    assert!(!output.status.success());
    assert_eq!(std::fs::read(&refused).expect("read"), b"unchanged");

    let output = run(&[
        "set-annotation-properties",
        file.to_str().expect("path"),
        "--page",
        "1",
        "--annotation",
        "2",
        "--spec",
        spec.to_str().expect("path"),
        "--out",
        refused.to_str().expect("path"),
    ]);
    assert!(!output.status.success(), "a direct stream /N is refused");
    assert_eq!(std::fs::read(&refused).expect("read"), b"unchanged");
}
