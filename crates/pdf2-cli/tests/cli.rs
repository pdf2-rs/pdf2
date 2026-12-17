//! The binary as a user runs it: `CARGO_BIN_EXE_pdf2` plus the committed
//! fixtures, so these tests fail if the shipped command misbehaves rather than
//! if an internal function does.
//!
//! Exit codes are part of the contract: 0 success, 1 bad command line, 2 the
//! file could not be read, decrypted, parsed or interpreted.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// Every plain fixture; `encrypted-r6.pdf` needs a password and is handled
/// separately.
const PLAIN_FIXTURES: &[&str] = &[
    "classic-xref.pdf",
    "classic-twin.pdf",
    "xref-stream.pdf",
    "xref-stream-prev.pdf",
    "hybrid-xref.pdf",
    "page-tree.pdf",
    "text.pdf",
    "plain-twin.pdf",
];

fn binary() -> Command {
    Command::new(env!("CARGO_BIN_EXE_pdf2"))
}

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures")
        .join(name)
}

fn path(name: &str) -> String {
    fixture(name).to_str().expect("utf-8 path").to_owned()
}

fn run(args: &[&str]) -> Output {
    binary().args(args).output().expect("spawn pdf2")
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

fn assert_success(output: &Output) {
    assert!(
        output.status.success(),
        "exit {:?}, stderr: {}",
        output.status.code(),
        stderr(output)
    );
}

fn assert_exit(output: &Output, code: i32) {
    assert_eq!(
        output.status.code(),
        Some(code),
        "stdout: {}, stderr: {}",
        stdout(output),
        stderr(output)
    );
}

/// Write bytes to a unique temporary file and return (path, guard).
fn temp_file(name: &str, bytes: &[u8]) -> (PathBuf, TempFile) {
    let mut path = std::env::temp_dir();
    path.push(format!(
        "pdf2-cli-test-{}-{}-{name}",
        std::process::id(),
        format_args!(
            "{}-{}",
            std::thread::current().name().unwrap_or(""),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("clock")
                .as_nanos()
        )
    ));
    std::fs::write(&path, bytes).expect("write temp fixture");
    let guard = TempFile(path.clone());
    (path, guard)
}

struct TempFile(PathBuf);

impl Drop for TempFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn fixture_bytes(name: &str) -> Vec<u8> {
    std::fs::read(fixture(name)).expect("read fixture")
}

fn case(path: &Path) -> String {
    path.to_str().expect("utf-8 path").to_owned()
}

#[test]
fn info_reports_a_plain_document() {
    let output = run(&["info", &path("text.pdf")]);
    assert_success(&output);
    let text = stdout(&output);
    assert!(text.contains("version: 2.0"), "{text}");
    assert!(text.contains("pages: 1"), "{text}");
    assert!(text.contains("encrypted: no"), "{text}");
    assert!(text.contains("metadata: no"), "{text}");
}

#[test]
fn info_json_is_machine_readable() {
    let output = run(&[
        "info",
        &path("encrypted-r6.pdf"),
        "--password",
        "user",
        "--json",
    ]);
    assert_success(&output);
    let text = stdout(&output);
    assert!(
        text.starts_with('{') && text.trim_end().ends_with('}'),
        "{text}"
    );
    assert!(text.contains("\"version\":\"2.0\""), "{text}");
    assert!(text.contains("\"pages\":1"), "{text}");
    assert!(text.contains("\"encrypted\":true"), "{text}");
    assert!(text.contains("\"metadata\":true"), "{text}");
}

fn xmp_pdf() -> Vec<u8> {
    let xmp = "<x:xmpmeta xmlns:x='adobe:ns:meta/'><rdf:RDF xmlns:rdf='http://www.w3.org/1999/02/22-rdf-syntax-ns#'><rdf:Description \
xmlns:dc='http://purl.org/dc/elements/1.1/' xmlns:pdf='http://ns.adobe.com/pdf/1.3/'>\
<dc:title><rdf:Alt><rdf:li xml:lang='x-default'>A &amp; B</rdf:li></rdf:Alt></dc:title>\
<pdf:Producer>pdf2</pdf:Producer></rdf:Description></rdf:RDF></x:xmpmeta>";
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R /Metadata 4 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>".to_owned(),
        format!(
            "<< /Type /Metadata /Subtype /XML /Length {} >>\nstream\n{}\nendstream",
            xmp.len(),
            xmp
        ),
    ];
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n{}\nendobj\n", index + 1, body).as_bytes());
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

fn embedded_pdf() -> Vec<u8> {
    let data = b"hello";
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R /Names << /EmbeddedFiles << /Names [(notes.txt) 4 0 R] >> >> >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>".to_owned(),
        "<< /Type /Filespec /F (notes.txt) /UF (notes.txt) /Desc (A note) /EF << /F 5 0 R >> >>".to_owned(),
        format!(
            "<< /Type /EmbeddedFile /Length {} >>\nstream\n{}\nendstream",
            data.len(),
            String::from_utf8_lossy(data)
        ),
    ];
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n{}\nendobj\n", index + 1, body).as_bytes());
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
fn info_reports_structured_xmp_metadata_in_text_and_json() {
    let (file, _guard) = temp_file("xmp.pdf", &xmp_pdf());
    let output = run(&["info", &case(&file)]);
    assert_success(&output);
    let text = stdout(&output);
    assert!(text.contains("metadata: yes"), "{text}");
    assert!(text.contains("title: A & B"), "{text}");
    assert!(text.contains("producer: pdf2"), "{text}");

    let output = run(&["info", &case(&file), "--json"]);
    assert_success(&output);
    let text = stdout(&output);
    assert!(text.contains("\"metadata\":true"), "{text}");
    assert!(text.contains("\"permissions\":null"), "{text}");
    assert!(text.contains("\"xmp\":{\"title\":\"A & B\""), "{text}");
    assert!(text.contains("\"producer\":\"pdf2\""), "{text}");
}

#[test]
fn info_opens_an_encrypted_document_with_its_password() {
    let output = run(&["info", &path("encrypted-r6.pdf"), "--password", "user"]);
    assert_success(&output);
    let text = stdout(&output);
    assert!(text.contains("encrypted: yes"), "{text}");
    assert!(text.contains("permissions: -1"), "{text}");
    assert!(text.contains("metadata: yes"), "{text}");

    let output = run(&[
        "info",
        &path("encrypted-r6.pdf"),
        "--password",
        "user",
        "--json",
    ]);
    assert_success(&output);
    let text = stdout(&output);
    assert!(text.contains("\"permissions\":-1"), "{text}");
}

#[test]
fn pages_lists_every_page_with_its_boxes() {
    let output = run(&["pages", &path("page-tree.pdf")]);
    assert_success(&output);
    let text = stdout(&output);
    for expected in [
        "page 1",
        "object: 5 0",
        "media box: 0 0 200 300",
        "trim box: 0 0 200 300",
        "bleed box: 0 0 200 300",
        "art box: 0 0 200 300",
        "rotate: 90",
        "contents: 4 0",
        "page 2",
        "crop box: 10 20 190 280",
        "trim box: 10 20 190 280",
        "page 3",
        "rotate: 180",
    ] {
        assert!(text.contains(expected), "missing {expected:?} in {text}");
    }
}

fn labeled_pdf() -> Vec<u8> {
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R /PageLabels << /Nums [0 << /S /r /P (pre-) >>] >> >>"
            .to_owned(),
        "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>".to_owned(),
    ];
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n{}\nendobj\n", index + 1, body).as_bytes());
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
fn pages_reports_page_labels_in_text_and_json() {
    let (file, _guard) = temp_file("labels.pdf", &labeled_pdf());
    let output = run(&["pages", &case(&file)]);
    assert_success(&output);
    let text = stdout(&output);
    assert!(text.contains("page 1"), "{text}");
    assert!(text.contains("label: pre-i"), "{text}");
    assert!(text.contains("label: pre-ii"), "{text}");
    let output = run(&["pages", &case(&file), "--json"]);
    assert_success(&output);
    let text = stdout(&output);
    assert!(text.contains("\"label\":\"pre-i\""), "{text}");
    assert!(text.contains("\"label\":\"pre-ii\""), "{text}");
}

#[test]
fn pages_json_reports_the_same_facts() {
    let output = run(&["pages", &path("page-tree.pdf"), "--json"]);
    assert_success(&output);
    let text = stdout(&output);
    for expected in [
        "\"index\":1",
        "\"object\":\"5 0\"",
        "\"mediaBox\":[0, 0, 200, 300]",
        "\"cropBox\":[10, 20, 190, 280]",
        "\"trimBox\":[10, 20, 190, 280]",
        "\"bleedBox\":[10, 20, 190, 280]",
        "\"artBox\":[10, 20, 190, 280]",
        "\"rotate\":180",
        "\"contents\":[\"4 0\"]",
    ] {
        assert!(text.contains(expected), "missing {expected:?} in {text}");
    }
}

#[test]
fn text_prints_the_first_page_by_default() {
    let output = run(&["text", &path("text.pdf")]);
    assert_success(&output);
    let text = stdout(&output);
    assert!(text.contains("Hello, PDF 2.0"), "{text}");
    assert!(text.contains("caf\u{e9} ok"), "{text}");
}

#[test]
fn text_can_select_a_page_or_every_page() {
    let first = run(&["text", &path("text.pdf"), "--page", "1"]);
    assert_success(&first);
    assert_eq!(stdout(&first), stdout(&run(&["text", &path("text.pdf")])));

    let all = run(&["text", &path("page-tree.pdf"), "--all"]);
    assert_success(&all);
    assert!(stdout(&all).contains("page one"), "{}", stdout(&all));

    let json = run(&["text", &path("text.pdf"), "--json"]);
    assert_success(&json);
    let text = stdout(&json);
    assert!(text.contains("\"index\":1"), "{text}");
    assert!(text.contains("Hello, PDF 2.0"), "{text}");
}

#[test]
fn check_accepts_every_committed_fixture() {
    for name in PLAIN_FIXTURES {
        let output = run(&["check", &path(name)]);
        assert!(
            output.status.success(),
            "{name}: exit {:?}, {}",
            output.status.code(),
            stderr(&output)
        );
        assert!(
            stdout(&output).starts_with("ok: "),
            "{name}: {}",
            stdout(&output)
        );
    }
    let output = run(&["check", &path("encrypted-r6.pdf"), "--password", "user"]);
    assert_success(&output);
    assert!(stdout(&output).starts_with("ok: "), "{}", stdout(&output));
}

#[test]
fn check_json_reports_its_verdict() {
    let output = run(&["check", &path("page-tree.pdf"), "--json"]);
    assert_success(&output);
    let text = stdout(&output);
    assert!(text.contains("\"pages\":3"), "{text}");
    assert!(text.contains("\"ok\":true"), "{text}");
    assert!(text.contains("\"failures\":[]"), "{text}");
}

#[test]
fn a_wrong_password_is_an_input_error() {
    let output = run(&["info", &path("encrypted-r6.pdf"), "--password", "wrong"]);
    assert_exit(&output, 2);
    assert!(stdout(&output).is_empty(), "{}", stdout(&output));
    assert!(
        stderr(&output).starts_with("error: "),
        "{}",
        stderr(&output)
    );
}

#[test]
fn a_truncated_file_is_an_input_error() {
    let bytes = fixture_bytes("text.pdf");
    let (path, _guard) = temp_file("truncated.pdf", &bytes[..100]);
    let output = run(&["check", &case(&path)]);
    assert_exit(&output, 2);
    assert!(
        stderr(&output).starts_with("error: "),
        "{}",
        stderr(&output)
    );
}

#[test]
fn a_missing_file_is_an_input_error() {
    let output = run(&["info", "/no/such/file.pdf"]);
    assert_exit(&output, 2);
    assert!(
        stderr(&output).contains("/no/such/file.pdf"),
        "{}",
        stderr(&output)
    );
}

#[test]
fn a_page_that_does_not_exist_is_an_input_error() {
    let output = run(&["text", &path("text.pdf"), "--page", "9"]);
    assert_exit(&output, 2);
    assert!(
        stderr(&output).contains("does not exist"),
        "{}",
        stderr(&output)
    );
}

#[test]
fn bad_command_lines_exit_one() {
    for arguments in [
        vec![],
        vec!["frobnicate"],
        vec!["info"],
        vec!["info", "a.pdf", "--nope"],
        vec!["text", "a.pdf", "--page", "0"],
        vec!["text", "a.pdf", "--all", "--page", "2"],
    ] {
        let output = binary().args(&arguments).output().expect("spawn pdf2");
        assert_exit(&output, 1);
        assert!(
            stderr(&output).starts_with("error: "),
            "{arguments:?}: {}",
            stderr(&output)
        );
    }
}

#[test]
fn render_writes_a_png_of_one_page() {
    // `render` rasterises page 1 at 1x by default: a 200x200 page becomes a
    // 200x200 PNG, and the file is a valid PNG (the eight-byte signature).
    let file = path("paths.pdf");
    let out = std::env::temp_dir().join(format!("pdf2-cli-render-{}.png", std::process::id()));
    let output = run(&["render", &file, "--out", out.to_str().expect("utf-8")]);
    assert_success(&output);
    let png = std::fs::read(&out).expect("read the rendered PNG");
    assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n", "the output is a PNG");
    // The stdout names the file and its size.
    let text = stdout(&output);
    assert!(text.contains("wrote "), "{text}");
    assert!(text.contains("200x200"), "{text}");
    let _ = std::fs::remove_file(&out);
}

#[test]
fn render_scale_changes_the_pixel_size() {
    // `--scale 2` doubles the device pixels per point, so a 200x200 page at
    // 2x is a 400x400 PNG.
    let file = path("paths.pdf");
    let out =
        std::env::temp_dir().join(format!("pdf2-cli-render-scale-{}.png", std::process::id()));
    let output = run(&[
        "render",
        &file,
        "--scale",
        "2",
        "--out",
        out.to_str().expect("utf-8"),
    ]);
    assert_success(&output);
    let text = stdout(&output);
    assert!(text.contains("400x400"), "{text}");
    let _ = std::fs::remove_file(&out);
}

#[test]
fn render_needs_an_out_path() {
    let output = run(&["render", &path("paths.pdf")]);
    assert_exit(&output, 1);
    assert!(
        stderr(&output).contains("--out"),
        "the error names the missing option: {}",
        stderr(&output)
    );
}

#[test]
fn render_rejects_a_bad_scale() {
    let output = run(&[
        "render",
        &path("paths.pdf"),
        "--scale",
        "abc",
        "--out",
        "/tmp/x.png",
    ]);
    assert_exit(&output, 1);
    assert!(
        stderr(&output).contains("--scale"),
        "the error names the bad option: {}",
        stderr(&output)
    );
}

#[test]
fn render_rejects_all_and_a_missing_page() {
    // `render` draws one page, so `--all` is refused.
    let output = run(&["render", &path("paths.pdf"), "--all", "--out", "/tmp/x.png"]);
    assert_exit(&output, 1);
    // A page that does not exist is an input error, like `text`.
    let output = run(&[
        "render",
        &path("paths.pdf"),
        "--page",
        "99",
        "--out",
        "/tmp/x.png",
    ]);
    assert_exit(&output, 2);
}

#[test]
fn help_and_version_exit_zero() {
    for flag in ["--help", "-h", "help"] {
        let output = run(&[flag]);
        assert_success(&output);
        let text = stdout(&output);
        assert!(text.contains("pdf2 info <file>"), "{flag}: {text}");
        assert!(text.contains("Exit codes:"), "{flag}: {text}");
    }
    let output = run(&["--version"]);
    assert_success(&output);
    // The version comes from the crate itself, so a release bump cannot stale
    // this assertion.
    assert!(
        stdout(&output).starts_with(&format!("pdf2-cli {}", env!("CARGO_PKG_VERSION"))),
        "{}",
        stdout(&output)
    );
}

/// Every command, on every committed fixture, in both output modes.
#[test]
fn every_command_accepts_every_committed_fixture() {
    let mut runs = 0;
    for name in PLAIN_FIXTURES {
        let file = path(name);
        for command in ["info", "pages", "annotations", "text", "check"] {
            for json in [false, true] {
                let mut arguments: Vec<&str> = vec![command, &file];
                if json {
                    arguments.push("--json");
                }
                let output = run(&arguments);
                assert!(
                    output.status.success(),
                    "{arguments:?}: exit {:?}, {}",
                    output.status.code(),
                    stderr(&output)
                );
                runs += 1;
            }
        }
    }
    let encrypted = path("encrypted-r6.pdf");
    for command in ["info", "pages", "annotations", "text", "check"] {
        for json in [false, true] {
            let mut arguments: Vec<&str> = vec![command, &encrypted, "--password", "user"];
            if json {
                arguments.push("--json");
            }
            let output = run(&arguments);
            assert!(
                output.status.success(),
                "{arguments:?}: exit {:?}, {}",
                output.status.code(),
                stderr(&output)
            );
            runs += 1;
        }
    }
    assert_eq!(runs, PLAIN_FIXTURES.len() * 5 * 2 + 5 * 2);
}

#[test]
fn annotations_lists_subtype_rect_contents_and_flags() {
    let output = run(&["annotations", &path("annotations.pdf")]);
    assert_success(&output);
    let text = stdout(&output);
    assert!(text.contains("page 1:"), "{text}");
    assert!(text.contains("rect ["), "{text}");
    let output = run(&["annotations", &path("annotations.pdf"), "--json"]);
    assert_success(&output);
    let text = stdout(&output);
    assert!(text.contains("\"annotations\":["), "{text}");
    assert!(text.contains("\"subtype\":\""), "{text}");
    assert!(text.contains("\"rect\":["), "{text}");
}

#[test]
fn attachments_lists_and_extracts_an_embedded_file() {
    let (attachment, _attachment_guard) = temp_file("embedded.pdf", &embedded_pdf());
    let file = case(&attachment);
    let output = run(&["attachments", &file]);
    assert_success(&output);
    let text = stdout(&output);
    assert!(text.contains("notes.txt"), "{text}");
    let output = run(&["attachments", &file, "--json"]);
    assert_success(&output);
    let text = stdout(&output);
    assert!(text.contains("\"attachments\":["), "{text}");
    assert!(text.contains("\"name\":\"notes.txt\""), "{text}");
    let (out, _guard) = temp_file("extracted.bin", b"");
    let output = run(&[
        "attachments",
        &file,
        "--extract",
        "notes.txt",
        "--out",
        &case(&out),
    ]);
    assert_success(&output);
    assert_eq!(std::fs::read(&out).expect("extracted bytes"), b"hello");
    let output = run(&["attachments", &file, "--extract", "missing.txt"]);
    assert_exit(&output, 2);
}

#[test]
fn links_lists_uri_and_goto_targets() {
    let (file, _guard) = temp_file("links.pdf", &link_pdf());
    let file = case(&file);
    let output = run(&["links", &file]);
    assert_success(&output);
    let text = stdout(&output);
    assert!(text.contains("uri https://example.test/"), "{text}");
    assert!(text.contains("goto page 1"), "{text}");
    let output = run(&["links", &file, "--json"]);
    assert_success(&output);
    let text = stdout(&output);
    assert!(text.contains("\"action\":\"uri\""), "{text}");
    assert!(
        text.contains("\"target\":\"https://example.test/\""),
        "{text}"
    );
    assert!(text.contains("\"action\":\"goto\""), "{text}");
}

fn link_pdf() -> Vec<u8> {
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Annots [4 0 R 5 0 R] >>",
        "<< /Type /Annot /Subtype /Link /Rect [1 1 20 20] /A << /S /URI /URI (https://example.test/) >> /Contents (web) >>",
        "<< /Type /Annot /Subtype /Link /Rect [2 2 30 30] /A << /S /GoTo /D [3 0 R /Fit] >> /Contents (page) >>",
    ];
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n{}\nendobj\n", index + 1, body).as_bytes());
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
fn outlines_prints_the_bookmark_tree() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../corpus/tier-a/bug_jpx.pdf");
    let file = case(&path);
    let output = run(&["outlines", &file]);
    assert_success(&output);
    let text = stdout(&output);
    assert!(text.contains("Blank Page"), "{text}");
    assert!(text.contains("-> page 1"), "{text}");
    let output = run(&["outlines", &file, "--json"]);
    assert_success(&output);
    let text = stdout(&output);
    assert!(text.contains("\"outlines\":["), "{text}");
    assert!(text.contains("\"title\":\"Blank Page\""), "{text}");
}

#[test]
fn search_prints_hits_and_json() {
    let output = run(&["search", &path("reading-order.pdf"), "first line"]);
    assert_success(&output);
    let text = stdout(&output);
    assert!(text.contains("page 1: first line ["), "{text}");
    let output = run(&["search", &path("reading-order.pdf"), "FIRST LINE", "--json"]);
    assert_success(&output);
    let text = stdout(&output);
    assert!(text.contains("\"matches\":["), "{text}");
    assert!(text.contains("\"text\":\"first line\""), "{text}");
    let output = run(&["search", &path("reading-order.pdf"), "missing phrase"]);
    assert_success(&output);
    assert!(stdout(&output).trim().is_empty());
    let output = run(&["search", &path("reading-order.pdf")]);
    assert_exit(&output, 1);
}

#[test]
fn measurements_lists_page_entries() {
    let (file, _guard) = temp_file("measure.pdf", &measure_pdf());
    let file = case(&file);
    let output = run(&["measurements", &file]);
    assert_success(&output);
    let text = stdout(&output);
    assert!(text.contains("page 1: RL ratio: 1 in = 1 ft"), "{text}");
    let output = run(&["measurements", &file, "--json"]);
    assert_success(&output);
    let text = stdout(&output);
    assert!(text.contains("\"measurements\":["), "{text}");
    assert!(text.contains("\"subtype\":\"RL\""), "{text}");
    assert!(text.contains("\"scaleRatio\":\"1 in = 1 ft\""), "{text}");
    let output = run(&["measurements", &path("text.pdf")]);
    assert_success(&output);
    assert!(stdout(&output).trim().is_empty());
}

fn measure_pdf() -> Vec<u8> {
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Measure << /Type /Measure /Subtype /RL /R (1 in = 1 ft) >> >>",
    ];
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n{}\nendobj\n", index + 1, body).as_bytes());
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
fn geospatial_prints_bounds_and_points() {
    let (file, _guard) = temp_file("geo.pdf", &geo_pdf());
    let file = case(&file);
    let output = run(&["geospatial", &file]);
    assert_success(&output);
    let text = stdout(&output);
    assert!(text.contains("gcs: GEOGCS EPSG 4326"), "{text}");
    assert!(text.contains("pdu: M SQM DEG"), "{text}");
    assert!(text.contains("gpts: 51.5 -0.12"), "{text}");
    let output = run(&["geospatial", &file, "--json"]);
    assert_success(&output);
    let text = stdout(&output);
    assert!(
        text.contains("\"gcs\":{\"type\":\"GEOGCS\",\"epsg\":4326"),
        "{text}"
    );
    assert!(text.contains("\"pdu\":[\"M\",\"SQM\",\"DEG\"]"), "{text}");
    let output = run(&["geospatial", &path("text.pdf")]);
    assert_success(&output);
    assert!(stdout(&output).trim().is_empty());
}

fn geo_pdf() -> Vec<u8> {
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Measure << /Type /Measure /Subtype /GEO /Bounds [0 0 0 1 1 1 1 0] /GCS << /Type /GEOGCS /EPSG 4326 >> /PDU [/M /SQM /DEG] /GPTS [51.5 -0.12 48.85 2.35] /LPTS [0 0 1 1] /PCSM [1 0 0 0 1 0 0 0 1 0 0 0] >> >>",
    ];
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n{}\nendobj\n", index + 1, body).as_bytes());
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
fn transparency_reports_pages() {
    let output = run(&["transparency", &path("alpha.pdf")]);
    assert_success(&output);
    assert!(
        stdout(&output).contains("page 1: yes"),
        "{}",
        stdout(&output)
    );
    let output = run(&["transparency", &path("text.pdf"), "--json"]);
    assert_success(&output);
    let text = stdout(&output);
    assert!(text.contains("\"transparent\":false"), "{text}");
    let output = run(&["transparency", &path("alpha.pdf"), "--all"]);
    assert_success(&output);
    assert!(stdout(&output).contains("page 1: yes"));
}

#[test]
fn forms_lists_fields() {
    let output = run(&["forms", &path("forms-fill.pdf")]);
    assert_success(&output);
    let text = stdout(&output);
    assert!(text.contains("Agree"), "{text}");
    assert!(text.contains("value "), "{text}");
    let output = run(&["forms", &path("forms-fill.pdf"), "--json"]);
    assert_success(&output);
    let text = stdout(&output);
    assert!(text.contains("\"fields\":["), "{text}");
    assert!(text.contains("\"name\":\"Agree\""), "{text}");
}
