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

fn temp_path(name: &str) -> PathBuf {
    let mut path = std::env::temp_dir();
    path.push(format!("pdf2-font-program-{}-{name}", std::process::id()));
    path
}

#[test]
fn extracts_programs_to_file_stdout_and_json() {
    let book = fixture("book.pdf");
    let crimson = std::fs::read(fixture("fonts/CrimsonText-Regular-subset.ttf")).expect("font");
    let out = temp_path("book.ttf");

    let text = assert_success(&run(&[
        "fonts",
        path(&book),
        "--extract",
        "F1",
        "--out",
        path(&out),
    ]));
    assert!(text.contains("27888 bytes"), "{text}");
    assert_eq!(std::fs::read(&out).expect("written program"), crimson);
    let _ = std::fs::remove_file(&out);

    let raw = run(&["fonts", path(&book), "--extract", "F1"]);
    assert!(raw.status.success(), "stderr: {}", stderr(&raw));
    assert_eq!(
        raw.stdout, crimson,
        "stdout carries the raw decoded program"
    );

    let json = assert_success(&run(&[
        "fonts",
        path(&book),
        "--extract",
        "F1",
        "--out",
        path(&out),
        "--json",
    ]));
    for expected in [
        "\"file\":",
        "\"page\":1",
        "\"name\":\"F1\"",
        "\"bytes\":27888",
        "\"out\":",
    ] {
        assert!(json.contains(expected), "missing {expected:?} in {json}");
    }
    assert_eq!(std::fs::read(&out).expect("written program"), crimson);
    let _ = std::fs::remove_file(&out);

    let inline = assert_success(&run(&["fonts", path(&book), "--extract", "F1", "--json"]));
    assert!(inline.contains("\"bytes\":27888"), "{inline}");
    assert!(inline.contains("\"data\":"), "{inline}");
}

#[test]
fn extracts_composite_descendants_and_reports_missing_programs() {
    let open = fixture("opentype-truetype.pdf");
    let out = temp_path("open.ttf");
    let text = assert_success(&run(&[
        "fonts",
        path(&open),
        "--page",
        "2",
        "--extract",
        "F1",
        "--out",
        path(&out),
    ]));
    assert!(text.contains("1276 bytes"), "{text}");
    let data = std::fs::read(&out).expect("written descendant program");
    assert_eq!(data.len(), 1276);
    assert_eq!(&data[..4], &[0, 1, 0, 0]);
    let _ = std::fs::remove_file(&out);

    let book = fixture("book.pdf");
    let missing = run(&["fonts", path(&book), "--extract", "Nope"]);
    assert_eq!(missing.status.code(), Some(2));
    assert!(
        stderr(&missing).contains("no embedded font program for /Nope"),
        "{}",
        stderr(&missing)
    );

    let unembedded = fixture("text.pdf");
    let missing = run(&["fonts", path(&unembedded), "--extract", "F1"]);
    assert_eq!(missing.status.code(), Some(2));
    assert!(
        stderr(&missing).contains("no embedded font program for /F1"),
        "{}",
        stderr(&missing)
    );

    let missing_page = run(&["fonts", path(&book), "--page", "2", "--extract", "F1"]);
    assert_eq!(missing_page.status.code(), Some(2));
    assert!(
        stderr(&missing_page).contains("does not exist"),
        "{}",
        stderr(&missing_page)
    );
}

#[test]
fn validates_extract_options_and_refuses_decode_failures() {
    let book = fixture("book.pdf");
    let out = temp_path("unused.ttf");
    let no_extract = run(&["fonts", path(&book), "--out", path(&out)]);
    assert_eq!(no_extract.status.code(), Some(1));
    assert!(
        stderr(&no_extract).contains("`--out` needs `--extract <name>`"),
        "{}",
        stderr(&no_extract)
    );
    let all = run(&["fonts", path(&book), "--all", "--extract", "F1"]);
    assert_eq!(all.status.code(), Some(1));
    assert!(
        stderr(&all).contains("`--extract` needs one page"),
        "{}",
        stderr(&all)
    );

    let mut pdf = b"%PDF-2.0\n".to_vec();
    let objects: [&[u8]; 6] = [
        b"<< /Type /Catalog /Pages 2 0 R >>",
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Resources << /Font << /F1 4 0 R >> >> >>",
        b"<< /Type /Font /Subtype /TrueType /BaseFont /A /FontDescriptor 5 0 R >>",
        b"<< /Type /FontDescriptor /FontName /A /FontFile2 6 0 R >>",
        b"<< /Length 4 /Filter /Bogus >>\nstream\ndata\nendstream",
    ];
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(pdf.len());
        pdf.extend_from_slice(format!("{} 0 obj\n", index + 1).as_bytes());
        pdf.extend_from_slice(body);
        pdf.extend_from_slice(b"\nendobj\n");
    }
    let xref = pdf.len();
    pdf.extend_from_slice(
        format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).as_bytes(),
    );
    for offset in offsets {
        pdf.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    pdf.extend_from_slice(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
            objects.len() + 1
        )
        .as_bytes(),
    );
    let bad = temp_path("bad.pdf");
    std::fs::write(&bad, &pdf).expect("write bad fixture");
    let refused = run(&["fonts", path(&bad), "--extract", "F1"]);
    assert_eq!(refused.status.code(), Some(2));
    assert!(
        stderr(&refused).contains("unknown /Filter name"),
        "{}",
        stderr(&refused)
    );
    let _ = std::fs::remove_file(&bad);
}
