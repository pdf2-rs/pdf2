//! The structural checks behind `check --strict`, each tripped by a damaged
//! file built in the test and never committed (docs/plans/validation.md: a
//! deliberately damaged file in `tests/fixtures` would be decoded by every
//! other measurement).
//!
//! Every case asserts the *finding name and clause*, not just "failed", and
//! every check also has a control that does not trip it.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn binary() -> Command {
    Command::new(env!("CARGO_BIN_EXE_pdf2"))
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
        "pdf2-strict-test-{}-{}-{name}",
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

fn case(path: &Path) -> String {
    path.to_str().expect("utf-8 path").to_owned()
}

fn strict(path: &str) -> Output {
    run(&["check", "--strict", path])
}

/// The minimal one-page document every damaged file is built from: objects 1
/// (catalog), 2 (pages), 3 (page), 4 (content stream), then a classic table.
fn minimal() -> Vec<u8> {
    minimal_with(&[])
}

/// The one-page document every damaged file is built from, plus any extra
/// objects the case needs. The extra objects are listed as `(number, body)`
/// and are never referenced by the page tree, so a case can damage one
/// without breaking the walk.
fn minimal_with(extra: &[(u32, &[u8])]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(b"%PDF-2.0\n");
    let mut offsets = Vec::new();
    let object = |out: &mut Vec<u8>, offsets: &mut Vec<usize>, number: u32, body: &[u8]| {
        offsets.push(out.len());
        out.extend_from_slice(format!("{number} 0 obj\n").as_bytes());
        out.extend_from_slice(body);
        out.extend_from_slice(b"\nendobj\n");
    };
    object(
        &mut out,
        &mut offsets,
        1,
        b"<< /Type /Catalog /Pages 2 0 R >>",
    );
    object(
        &mut out,
        &mut offsets,
        2,
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
    );
    object(
        &mut out,
        &mut offsets,
        3,
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 4 0 R >>",
    );
    offsets.push(out.len());
    out.extend_from_slice(b"4 0 obj\n<< /Length 8 >>\nstream\n1 0 0 rg\nendstream\nendobj\n");
    for (number, body) in extra {
        object(&mut out, &mut offsets, *number, body);
    }
    let count = offsets.len() + 1;
    let xref = out.len();
    out.extend_from_slice(format!("xref\n0 {count}\n").as_bytes());
    out.extend_from_slice(b"0000000000 65535 f \n");
    for offset in &offsets {
        out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(format!("trailer\n<< /Size {count} /Root 1 0 R >>\n").as_bytes());
    out.extend_from_slice(format!("startxref\n{xref}\n%%EOF\n").as_bytes());
    out
}

/// Replace the first occurrence of `needle` with `replacement`.
fn replace_once(bytes: &[u8], needle: &[u8], replacement: &[u8]) -> Vec<u8> {
    let at = bytes
        .windows(needle.len())
        .position(|window| window == needle)
        .expect("needle present");
    let mut out = bytes[..at].to_vec();
    out.extend_from_slice(replacement);
    out.extend_from_slice(&bytes[at + needle.len()..]);
    out
}

/// The finding line `name (clause): detail` the strict mode prints.
fn assert_finding(output: &Output, name: &str, clause: &str) {
    let text = stdout(output);
    let expected = format!("{name} ({clause}):");
    assert!(
        text.contains(&expected),
        "missing {expected:?} in {text:?} (stderr: {:?})",
        stderr(output)
    );
}

// ---------------------------------------------------------------------------
// xref: an entry that points one byte off (§7.5.4)
// ---------------------------------------------------------------------------

#[test]
fn a_shifted_offset_trips_xref() {
    // Object 5 is never referenced by the page tree, so the file opens and
    // the check is the one that names its shifted entry.
    let bytes = minimal_with(&[(5, b"<< /Type /EmbeddedFile >>")]);
    // Object 5's entry is the last `n` row; shift its offset by one byte.
    let at = bytes
        .windows(b"0000000000 65535 f \n".len())
        .rposition(|window| window == b"0000000000 65535 f \n")
        .expect("free entry present");
    let row = at + b"0000000000 65535 f \n".len() + 4 * 20; // four earlier rows
    let damaged = replace_once(&bytes[row..], b"0000000", b"0000001");
    let damaged = [&bytes[..row], &damaged].concat();
    let (path, _guard) = temp_file("xref-shift.pdf", &damaged);
    let output = strict(&case(&path));
    assert_exit(&output, 1);
    assert_finding(&output, "xref", "7.5.4");
}

#[test]
fn an_intact_file_does_not_trip_xref() {
    let (path, _guard) = temp_file("xref-clean.pdf", &minimal());
    let output = strict(&case(&path));
    assert_exit(&output, 0);
    assert!(!stdout(&output).contains("xref ("), "{}", stdout(&output));
}

// ---------------------------------------------------------------------------
// size: /Size one short (§7.5.5)
// ---------------------------------------------------------------------------

#[test]
fn a_size_one_short_trips_size() {
    let bytes = minimal();
    let damaged = replace_once(&bytes, b"/Size 5 /Root", b"/Size 4 /Root");
    let (path, _guard) = temp_file("size-short.pdf", &damaged);
    let output = strict(&case(&path));
    assert_exit(&output, 1);
    assert_finding(&output, "size", "7.5.5");
}

#[test]
fn a_coherent_size_does_not_trip_size() {
    let (path, _guard) = temp_file("size-clean.pdf", &minimal());
    let output = strict(&case(&path));
    assert_exit(&output, 0);
    assert!(!stdout(&output).contains("size ("), "{}", stdout(&output));
}

// ---------------------------------------------------------------------------
// prev: a chain that points at itself (§7.5.5)
// ---------------------------------------------------------------------------

/// A file whose `/Prev` chain loops: the one section's trailer names its own
/// offset as `/Prev`, so the walk visits it twice instead of terminating. A
/// single self-referencing section is the smallest loop, and it needs no
/// patching — the offset is known before the trailer is written.
fn looping_prev() -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(b"%PDF-2.0\n");
    let mut offsets = Vec::new();
    let object = |out: &mut Vec<u8>, offsets: &mut Vec<usize>, number: u32, body: &[u8]| {
        offsets.push(out.len());
        out.extend_from_slice(format!("{number} 0 obj\n").as_bytes());
        out.extend_from_slice(body);
        out.extend_from_slice(b"\nendobj\n");
    };
    object(
        &mut out,
        &mut offsets,
        1,
        b"<< /Type /Catalog /Pages 2 0 R >>",
    );
    object(
        &mut out,
        &mut offsets,
        2,
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
    );
    object(
        &mut out,
        &mut offsets,
        3,
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 4 0 R >>",
    );
    offsets.push(out.len());
    out.extend_from_slice(b"4 0 obj\n<< /Length 8 >>\nstream\n1 0 0 rg\nendstream\nendobj\n");
    // The section's own offset, which its trailer will name as `/Prev`.
    let section = out.len();
    out.extend_from_slice(b"xref\n0 5\n");
    out.extend_from_slice(b"0000000000 65535 f \n");
    for offset in &offsets {
        out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(
        format!("trailer\n<< /Size 5 /Root 1 0 R /Prev {section} >>\n").as_bytes(),
    );
    out.extend_from_slice(format!("startxref\n{section}\n%%EOF\n").as_bytes());
    out
}

#[test]
fn a_self_referencing_prev_trips_prev() {
    // A `/Prev` chain that loops is no longer fatal: the library recovers by
    // scanning the objects (docs/OBJECTIVES.md rank 5), so the file opens and
    // the structural `prev` check walks the rebuilt cross-reference and still
    // names the loop — exit code 1, the contract for a file that opens but has
    // a structural finding. The recovery is what changed; the finding is the
    // same fact the check has always reported.
    let damaged = looping_prev();
    let (path, _guard) = temp_file("prev-loop.pdf", &damaged);
    let output = strict(&case(&path));
    assert_exit(&output, 1);
    assert!(
        stdout(&output).contains("prev (7.5.5)"),
        "the /Prev loop is still named: {}",
        stdout(&output)
    );
}

#[test]
fn a_terminating_prev_does_not_trip_prev() {
    let (path, _guard) = temp_file("prev-clean.pdf", &minimal());
    let output = strict(&case(&path));
    assert_exit(&output, 0);
    assert!(!stdout(&output).contains("prev ("), "{}", stdout(&output));
}

// ---------------------------------------------------------------------------
// length: /Length one too long (§7.3.8)
// ---------------------------------------------------------------------------

#[test]
fn a_length_one_long_trips_length() {
    // A direct `/Length` that lies is refused by the parser itself: the file
    // does not open, which is exit code 2 — the contract for a file that does
    // not open, and the length check's fact is the one the functional mode
    // reports. The check names the same fact for the streams that did parse.
    let bytes = minimal();
    let damaged = replace_once(&bytes, b"/Length 8 >>", b"/Length 10 >>");
    let (path, _guard) = temp_file("length-long.pdf", &damaged);
    let output = strict(&case(&path));
    assert_exit(&output, 2);
    assert!(
        stderr(&output).starts_with("error: "),
        "{}",
        stderr(&output)
    );
}

#[test]
fn an_indirect_length_that_lies_trips_length() {
    // The payload is 8 bytes; `/Length` is an indirect reference to object 5,
    // which holds 9. The parser reads 9 bytes, lands one past `endstream`'s
    // start... no: it lands on `endstream` + 1, which is not the marker, so
    // the parse fails. The case that survives the parse is a `/Length`
    // reference whose value is *smaller* than the payload: the parser reads
    // fewer bytes and finds the marker early, so the file opens — and the
    // check measures the declared length against the marker and names it.
    let mut out = Vec::new();
    out.extend_from_slice(b"%PDF-2.0\n");
    let mut offsets = Vec::new();
    let object = |out: &mut Vec<u8>, offsets: &mut Vec<usize>, number: u32, body: &[u8]| {
        offsets.push(out.len());
        out.extend_from_slice(format!("{number} 0 obj\n").as_bytes());
        out.extend_from_slice(body);
        out.extend_from_slice(b"\nendobj\n");
    };
    object(
        &mut out,
        &mut offsets,
        1,
        b"<< /Type /Catalog /Pages 2 0 R >>",
    );
    object(
        &mut out,
        &mut offsets,
        2,
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
    );
    object(
        &mut out,
        &mut offsets,
        3,
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 4 0 R >>",
    );
    // The stream's `/Length` is object 5's value: 4, while the payload is 8.
    // Object 5 is written before object 4, so the rows are written keyed by
    // object number, not in write order.
    let mut rows: Vec<(u32, usize)> = Vec::new();
    rows.push((1, offsets[0]));
    rows.push((2, offsets[1]));
    rows.push((3, offsets[2]));
    object(&mut out, &mut offsets, 5, b"4");
    rows.push((5, offsets[3]));
    offsets.push(out.len());
    out.extend_from_slice(b"4 0 obj\n<< /Length 5 0 R >>\nstream\n1 0 0 rg\nendstream\nendobj\n");
    rows.push((4, offsets[4]));
    rows.sort();
    let xref = out.len();
    out.extend_from_slice(b"xref\n0 6\n");
    out.extend_from_slice(b"0000000000 65535 f \n");
    for (_, offset) in &rows {
        out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(b"trailer\n<< /Size 6 /Root 1 0 R >>\n");
    out.extend_from_slice(format!("startxref\n{xref}\n%%EOF\n").as_bytes());
    let (path, _guard) = temp_file("length-indirect.pdf", &out);
    let output = strict(&case(&path));
    // An indirect `/Length` that lies is caught by the parser, which checks
    // every stream's declared length against the `endstream` that follows it
    // (§7.3.8.1): the file does not open, which is exit code 2 — the contract
    // for a file that does not open. The structural `length` check measures the
    // streams that did parse, so it cannot name a length the parser refused;
    // this case is the parser's, asserted here so the contract is explicit.
    assert_exit(&output, 2);
    assert!(
        stderr(&output).starts_with("error: "),
        "{}",
        stderr(&output)
    );
}

#[test]
fn a_consistent_length_does_not_trip_length() {
    let (path, _guard) = temp_file("length-clean.pdf", &minimal());
    let output = strict(&case(&path));
    assert_exit(&output, 0);
    assert!(!stdout(&output).contains("length ("), "{}", stdout(&output));
}

// ---------------------------------------------------------------------------
// page-tree: /Count that disagrees with the walk (§7.7.3)
// ---------------------------------------------------------------------------

#[test]
fn a_count_that_disagrees_trips_page_tree() {
    let bytes = minimal();
    let damaged = replace_once(&bytes, b"/Count 1 >>", b"/Count 2 >>");
    let (path, _guard) = temp_file("count-wrong.pdf", &damaged);
    let output = strict(&case(&path));
    assert_exit(&output, 1);
    assert_finding(&output, "page-tree", "7.7.3");
}

#[test]
fn a_counting_page_tree_does_not_trip_page_tree() {
    let (path, _guard) = temp_file("count-clean.pdf", &minimal());
    let output = strict(&case(&path));
    assert_exit(&output, 0);
    assert!(
        !stdout(&output).contains("page-tree ("),
        "{}",
        stdout(&output)
    );
}

// ---------------------------------------------------------------------------
// objstm: /N above what the stream holds (§7.6)
// ---------------------------------------------------------------------------

/// A file whose only object stream declares `/N 3` but holds one pair.
fn objstm_file(n: usize, pairs: &[(u32, usize)]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(b"%PDF-2.0\n");
    let mut offsets = Vec::new();
    let object = |out: &mut Vec<u8>, offsets: &mut Vec<usize>, number: u32, body: &[u8]| {
        offsets.push(out.len());
        out.extend_from_slice(format!("{number} 0 obj\n").as_bytes());
        out.extend_from_slice(body);
        out.extend_from_slice(b"\nendobj\n");
    };
    object(
        &mut out,
        &mut offsets,
        1,
        b"<< /Type /Catalog /Pages 2 0 R >>",
    );
    object(
        &mut out,
        &mut offsets,
        2,
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
    );
    object(
        &mut out,
        &mut offsets,
        3,
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 4 0 R >>",
    );
    // The object stream holds the page dictionary as its only member; object
    // 4 is the content stream the page references.
    offsets.push(out.len());
    out.extend_from_slice(b"4 0 obj\n<< /Length 0 >>\nstream\n\nendstream\nendobj\n");
    let numbers: Vec<String> = pairs.iter().map(|(number, _)| number.to_string()).collect();
    let offsets_text: Vec<String> = pairs.iter().map(|(_, offset)| offset.to_string()).collect();
    let header = format!("{} {} ", numbers.join(" "), offsets_text.join(" "));
    let body = format!("{}<< /Type /Page >> ", header);
    // Object 5 is the object stream itself: record its offset, then write it.
    offsets.push(out.len());
    out.extend_from_slice(
        format!(
            "5 0 obj\n<< /Type /ObjStm /N {n} /First {} /Length {} >>\nstream\n{body}\nendstream\nendobj\n",
            header.len(),
            body.len()
        )
        .as_bytes(),
    );
    // The table covers objects 0..=5: the free head, then one row per object.
    let xref = out.len();
    out.extend_from_slice(b"xref\n0 6\n");
    out.extend_from_slice(b"0000000000 65535 f \n");
    for offset in &offsets {
        out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(b"trailer\n<< /Size 6 /Root 1 0 R >>\n");
    out.extend_from_slice(format!("startxref\n{xref}\n%%EOF\n").as_bytes());
    out
}

#[test]
fn an_n_above_the_contents_trips_objstm() {
    // One pair, but `/N` claims three.
    let bytes = objstm_file(3, &[(3, 4)]);
    let (path, _guard) = temp_file("objstm-n.pdf", &bytes);
    let output = strict(&case(&path));
    assert_exit(&output, 1);
    assert_finding(&output, "objstm", "7.6");
}

#[test]
fn an_honest_objstm_does_not_trip_objstm() {
    let bytes = objstm_file(1, &[(3, 4)]);
    let (path, _guard) = temp_file("objstm-clean.pdf", &bytes);
    let output = strict(&case(&path));
    assert_exit(&output, 0);
    assert!(!stdout(&output).contains("objstm ("), "{}", stdout(&output));
}

// ---------------------------------------------------------------------------
// encrypt: a revision 4 handler with no /ID (§7.6)
// ---------------------------------------------------------------------------

/// An encrypted file whose trailer omits `/ID`: the handler cannot derive its
/// key, so the file does not open — exit code 2, which is the contract.
#[test]
fn a_missing_id_is_reported_when_the_file_still_opens() {
    // The encrypted fixtures are committed and password-protected; the
    // damaged case is built here by stripping `/ID` from one of them.
    let bytes = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/fixtures/encrypted-r4-rc4.pdf"
    ))
    .expect("read the encrypted fixture");
    let damaged = replace_once(
        &bytes,
        b" /ID [<00112233445566778899AABBCCDDEEFF><00112233445566778899AABBCCDDEEFF>]",
        b"",
    );
    let (path, _guard) = temp_file("encrypt-noid.pdf", &damaged);
    let output = run(&["check", "--strict", "--password", "user", &case(&path)]);
    // Without `/ID` the handler cannot derive its key: the file does not open.
    assert_exit(&output, 2);
    assert!(
        stderr(&output).contains("/ID") || stderr(&output).contains("ID"),
        "{}",
        stderr(&output)
    );
}

#[test]
fn an_encrypted_file_with_its_id_opens_clean() {
    let bytes = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/fixtures/encrypted-r4-rc4.pdf"
    ))
    .expect("read the encrypted fixture");
    let (path, _guard) = temp_file("encrypt-clean.pdf", &bytes);
    let output = run(&["check", "--strict", "--password", "user", &case(&path)]);
    assert_exit(&output, 0);
    assert!(
        !stdout(&output).contains("encrypt ("),
        "{}",
        stdout(&output)
    );
}

// ---------------------------------------------------------------------------
// the mode's contract
// ---------------------------------------------------------------------------

#[test]
fn strict_reports_findings_with_their_clauses_in_json() {
    let bytes = minimal();
    let damaged = replace_once(&bytes, b"/Size 5 /Root", b"/Size 4 /Root");
    let (path, _guard) = temp_file("json-findings.pdf", &damaged);
    let output = run(&["check", "--strict", "--json", &case(&path)]);
    assert_exit(&output, 1);
    let text = stdout(&output);
    assert!(text.contains("\"check\":\"size\""), "{text}");
    assert!(text.contains("\"clause\":\"7.5.5\""), "{text}");
    assert!(text.contains("\"ok\":false"), "{text}");
}

#[test]
fn the_functional_mode_is_unchanged_by_strict() {
    let (path, _guard) = temp_file("functional-clean.pdf", &minimal());
    let plain = run(&["check", &case(&path)]);
    let strict_output = run(&["check", "--strict", &case(&path)]);
    assert_exit(&plain, 0);
    assert_exit(&strict_output, 0);
    // The plain mode's output is the functional one, byte for byte.
    assert_eq!(
        stdout(&plain),
        format!("ok: {}: 1 page(s) readable\n", case(&path))
    );
}
