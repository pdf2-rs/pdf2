//! The PDF/A-2b profile clauses behind `check --profile pdfa-2b`
//! (ISO 19005-2): the file version, the output intent, and the XMP
//! identification metadata. Each is tripped by a file built in the test and
//! never committed, and each has a control that does not trip it.
//!
//! These are the clauses a reader can check from the object model alone; the
//! font-embedding, colour-space and full-metadata-schema clauses, and the
//! veraPDF corpus agreement, are later rounds of `docs/plans/validation.md`.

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

fn temp_file(name: &str, bytes: &[u8]) -> (PathBuf, TempFile) {
    let mut path = std::env::temp_dir();
    path.push(format!(
        "pdf2-pdfa-test-{}-{}-{name}",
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

/// A one-page PDF/A-2b document: header 1.7, a catalog with an `/OutputIntents`
/// (referencing a `/DestOutputProfile`) and a `/Metadata` stream, then the page
/// tree. `header` lets a case degrade the version; the rest is conforming.
/// `prefix` is written before the header, so a case can bury the `%PDF-`
/// signature at a non-zero offset (the xref offsets stay correct because they
/// are measured from the start of the whole file).
fn pdfa2b(header: &[u8], output_intent: bool, metadata: bool) -> Vec<u8> {
    pdfa2b_with_prefix(header, output_intent, metadata, b"")
}

fn pdfa2b_with_prefix(
    header: &[u8],
    output_intent: bool,
    metadata: bool,
    prefix: &[u8],
) -> Vec<u8> {
    use std::collections::BTreeMap;
    let mut out = Vec::new();
    out.extend_from_slice(prefix);
    out.extend_from_slice(header);
    out.extend_from_slice(b"\n");
    // Rule 6.1.2-2: the binary comment — a % followed by four bytes above 127 —
    // marks the file as containing 8-bit data and PDF/A requires it.
    out.extend_from_slice(b"%\xe2\xe3\xcf\xd3\n");
    // Object number → its byte offset. A case that omits an optional object
    // simply does not insert its number, and the xref writes a free entry.
    let mut offsets: BTreeMap<u32, usize> = BTreeMap::new();
    let object =
        |out: &mut Vec<u8>, offsets: &mut BTreeMap<u32, usize>, number: u32, body: &[u8]| {
            offsets.insert(number, out.len());
            out.extend_from_slice(format!("{number} 0 obj\n").as_bytes());
            out.extend_from_slice(body);
            out.extend_from_slice(b"\nendobj\n");
        };
    // 1 catalog, 2 pages, 3 page, 4 content, 5 output intent, 6 dest profile,
    // 7 metadata stream.
    let mut catalog = b"<< /Type /Catalog /Pages 2 0 R".to_vec();
    if output_intent {
        catalog.extend_from_slice(b" /OutputIntents [5 0 R]");
    }
    if metadata {
        catalog.extend_from_slice(b" /Metadata 7 0 R");
    }
    catalog.extend_from_slice(b" >>");
    object(&mut out, &mut offsets, 1, &catalog);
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
    offsets.insert(4, out.len());
    out.extend_from_slice(b"4 0 obj\n<< /Length 8 >>\nstream\n1 0 0 rg\nendstream\nendobj\n");
    if output_intent {
        object(
            &mut out,
            &mut offsets,
            5,
            b"<< /Type /OutputIntent /S /GTS_PDFA1 /DestOutputProfile 6 0 R >>",
        );
        object(
            &mut out,
            &mut offsets,
            6,
            b"<< /N 3 /Alternate /DeviceRGB /Length 3 >>\nstream\nICC\nendstream",
        );
    }
    if metadata {
        let xmp = b"<?xmp? <x:xmpmeta xmlns:x='adobe:ns:meta/'><rdf:RDF xmlns:rdf='http://www.w3.org/1999/02/22-rdf-syntax-ns#'><rdf:Description rdf:about='' xmlns:pdfaid='http://www.aiim.org/pdfa/ns/id/'><pdfaid:part>2</pdfaid:part><pdfaid:conformance>b</pdfaid:conformance></rdf:Description></rdf:RDF></x:xmpmeta>";
        offsets.insert(7, out.len());
        out.extend_from_slice(b"7 0 obj\n");
        out.extend_from_slice(
            format!(
                "<< /Type /Metadata /Subtype /XML /Length {} >>\nstream\n",
                xmp.len()
            )
            .as_bytes(),
        );
        out.extend_from_slice(xmp);
        out.extend_from_slice(b"\nendstream\nendobj\n");
    }
    // The xref lists every object number 1..=7; one this case did not build is a
    // free entry, so the table stays contiguous whatever the optional objects.
    let count = 8;
    let xref = out.len();
    out.extend_from_slice(format!("xref\n0 {count}\n").as_bytes());
    out.extend_from_slice(b"0000000000 65535 f \n");
    for number in 1..count {
        match offsets.get(&number) {
            Some(offset) => out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes()),
            None => out.extend_from_slice(b"0000000000 00000 f \n"),
        }
    }
    out.extend_from_slice(format!("trailer\n<< /Size {count} /Root 1 0 R /ID [<00112233445566778899AABBCCDDEEFF><00112233445566778899AABBCCDDEEFF>] >>\n").as_bytes());
    out.extend_from_slice(format!("startxref\n{xref}\n%%EOF\n").as_bytes());
    out
}

#[test]
fn a_conforming_pdfa2b_file_has_no_profile_findings() {
    // Header 1.7, an output intent, metadata and a trailer /ID: none trips.
    let pdf = pdfa2b(b"%PDF-1.7", true, true);
    let (path, _guard) = temp_file("pdfa-clean.pdf", &pdf);
    let output = run(&["check", &case(&path), "--profile", "pdfa-2b"]);
    let text = stdout(&output);
    assert!(
        !text.contains("pdfa-version")
            && !text.contains("pdfa-output-intent")
            && !text.contains("pdfa-metadata")
            && !text.contains("pdfa-trailer-id"),
        "a conforming PDF/A-2b file has no profile findings: {text}"
    );
}

#[test]
fn a_missing_trailer_id_trips_its_clause() {
    // §6.1.3 rule 6.1.3-1: the trailer shall carry a non-empty /ID. Strip it
    // from an otherwise conforming file and the clause trips.
    let pdf = pdfa2b(b"%PDF-1.7", true, true);
    let stripped = replace_once(
        &pdf,
        b" /ID [<00112233445566778899AABBCCDDEEFF><00112233445566778899AABBCCDDEEFF>]",
        b"",
    );
    let (path, _guard) = temp_file("pdfa-no-id.pdf", &stripped);
    let output = run(&["check", &case(&path), "--profile", "pdfa-2b"]);
    assert!(
        stdout(&output).contains("pdfa-trailer-id") && stdout(&output).contains("6.1.3"),
        "a missing trailer /ID trips its clause: {}",
        stdout(&output)
    );
}

#[test]
fn an_empty_trailer_id_trips_its_clause() {
    // §6.1.3 rule 6.1.3-1: the /ID entries shall be non-empty. `/ID [<><>]` —
    // two empty identifiers — is missing a real identifier (the veraPDF corpus
    // case 6-1-3-t01-fail-b is exactly this).
    let pdf = pdfa2b(b"%PDF-1.7", true, true);
    let emptied = replace_once(
        &pdf,
        b" /ID [<00112233445566778899AABBCCDDEEFF><00112233445566778899AABBCCDDEEFF>]",
        b" /ID [<><>]",
    );
    let (path, _guard) = temp_file("pdfa-empty-id.pdf", &emptied);
    let output = run(&["check", &case(&path), "--profile", "pdfa-2b"]);
    assert!(
        stdout(&output).contains("pdfa-trailer-id") && stdout(&output).contains("6.1.3"),
        "an empty trailer /ID trips its clause: {}",
        stdout(&output)
    );
}

#[test]
fn a_wrong_version_trips_the_version_clause() {
    // Rule 6.1.2-1 requires `%PDF-1.n` (n from 0 to 7); a 2.0 header is not.
    let pdf = pdfa2b(b"%PDF-2.0", true, true);
    let (path, _guard) = temp_file("pdfa-version.pdf", &pdf);
    let output = run(&["check", &case(&path), "--profile", "pdfa-2b"]);
    assert!(
        stdout(&output).contains("pdfa-version") && stdout(&output).contains("6.1.2"),
        "a 2.0 header trips the version clause: {}",
        stdout(&output)
    );
}

#[test]
fn a_1_4_header_is_a_valid_pdfa2_header() {
    // Rule 6.1.2-1 accepts any `%PDF-1.n` (n from 0 to 7), so a 1.4 header is a
    // valid PDF/A-2 header — not only 1.7. The veraPDF corpus case
    // 6-1-3-t01-pass-a is exactly this, and it is compliant under veraPDF.
    let pdf = pdfa2b(b"%PDF-1.4", true, true);
    let (path, _guard) = temp_file("pdfa-14.pdf", &pdf);
    let output = run(&["check", &case(&path), "--profile", "pdfa-2b"]);
    assert!(
        !stdout(&output).contains("pdfa-version"),
        "a 1.4 header is a valid PDF/A-2 header: {}",
        stdout(&output)
    );
}

#[test]
fn a_missing_output_intent_trips_its_clause() {
    let pdf = pdfa2b(b"%PDF-1.7", false, true);
    let (path, _guard) = temp_file("pdfa-no-oi.pdf", &pdf);
    let output = run(&["check", &case(&path), "--profile", "pdfa-2b"]);
    assert!(
        stdout(&output).contains("pdfa-output-intent") && stdout(&output).contains("6.1.3"),
        "a missing /OutputIntents trips its clause: {}",
        stdout(&output)
    );
}

#[test]
fn a_header_not_at_byte_zero_trips_the_version_clause() {
    // §6.1.2 test 1: the %PDF- header shall begin at byte zero. A signature
    // buried in leading bytes is not a valid PDF/A header (the veraPDF corpus
    // case 6-1-2-t01-fail-b is exactly this). The prefix shifts the header off
    // byte zero while the xref offsets stay correct.
    let pdf = pdfa2b_with_prefix(b"%PDF-1.7", true, true, b"SomeData\n");
    let (path, _guard) = temp_file("pdfa-header-offset.pdf", &pdf);
    let output = run(&["check", &case(&path), "--profile", "pdfa-2b"]);
    assert!(
        stdout(&output).contains("pdfa-version") && stdout(&output).contains("6.1.2"),
        "a header not at byte zero trips the version clause: {}",
        stdout(&output)
    );
}

#[test]
fn a_missing_binary_comment_trips_the_version_clause() {
    // §6.1.2 test 2: the header EOL marker shall be followed by a % and four
    // bytes above 127. Replace the binary comment's high bytes with null bytes
    // (same length, so the xref offsets stay correct) and the clause trips — the
    // veraPDF corpus case 6-1-2-t02-fail-a is exactly this.
    let pdf = pdfa2b(b"%PDF-1.7", true, true);
    let stripped = replace_once(&pdf, b"%\xe2\xe3\xcf\xd3\n", b"%\x00\x00\x00\x00\n");
    let (path, _guard) = temp_file("pdfa-no-binary-comment.pdf", &stripped);
    let output = run(&["check", &case(&path), "--profile", "pdfa-2b"]);
    assert!(
        stdout(&output).contains("pdfa-version") && stdout(&output).contains("6.1.2"),
        "a missing binary comment trips the version clause: {}",
        stdout(&output)
    );
}

#[test]
fn a_header_with_trailing_whitespace_trips_the_version_clause() {
    // §6.1.2 test 1: the header line shall be `%PDF-1.n` followed by a single
    // EOL marker, with no trailing whitespace. The veraPDF corpus case
    // 6-1-2-t01-fail-e is `%PDF-1.7   \n`. A minimal document built here carries
    // that header and a correct xref, so it opens and the clause is what trips.
    use std::collections::BTreeMap;
    let mut out = Vec::new();
    out.extend_from_slice(b"%PDF-1.7   \n%\xe2\xe3\xcf\xd3\n");
    let mut offsets: BTreeMap<u32, usize> = BTreeMap::new();
    let object =
        |out: &mut Vec<u8>, offsets: &mut BTreeMap<u32, usize>, number: u32, body: &[u8]| {
            offsets.insert(number, out.len());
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
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>",
    );
    let count = 4;
    let xref = out.len();
    out.extend_from_slice(format!("xref\n0 {count}\n").as_bytes());
    out.extend_from_slice(b"0000000000 65535 f \n");
    for number in 1..count {
        match offsets.get(&number) {
            Some(offset) => out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes()),
            None => out.extend_from_slice(b"0000000000 00000 f \n"),
        }
    }
    out.extend_from_slice(
        format!(
            "trailer\n<< /Size {count} /Root 1 0 R /ID [<00112233445566778899AABBCCDDEEFF><00112233445566778899AABBCCDDEEFF>] >>\n"
        )
        .as_bytes(),
    );
    out.extend_from_slice(format!("startxref\n{xref}\n%%EOF\n").as_bytes());
    let (path, _guard) = temp_file("pdfa-trailing-ws.pdf", &out);
    let output = run(&["check", &case(&path), "--profile", "pdfa-2b"]);
    assert!(
        stdout(&output).contains("pdfa-version") && stdout(&output).contains("6.1.2"),
        "a header with trailing whitespace trips the version clause: {}",
        stdout(&output)
    );
}

#[test]
fn a_missing_metadata_trips_its_clause() {
    let pdf = pdfa2b(b"%PDF-1.7", true, false);
    let (path, _guard) = temp_file("pdfa-no-meta.pdf", &pdf);
    let output = run(&["check", &case(&path), "--profile", "pdfa-2b"]);
    assert!(
        stdout(&output).contains("pdfa-metadata") && stdout(&output).contains("6.2"),
        "a missing /Metadata trips its clause: {}",
        stdout(&output)
    );
}

#[test]
fn a_packet_without_pdfaid_part_trips_the_clause() {
    // §6.2: the XMP packet shall declare `pdfaid:part` 2. A packet that carries
    // metadata but not the identification does not identify the file as PDF/A.
    let pdf = pdfa2b(b"%PDF-1.7", true, true);
    let weakened = replace_once(
        &pdf,
        b"<pdfaid:part>2</pdfaid:part>",
        b"<pdfaid:part>1</pdfaid:part>",
    );
    let (path, _guard) = temp_file("pdfa-wrong-part.pdf", &weakened);
    let output = run(&["check", &case(&path), "--profile", "pdfa-2b"]);
    assert!(
        stdout(&output).contains("pdfa-metadata") && stdout(&output).contains("6.2"),
        "a packet without `pdfaid:part` 2 trips the clause: {}",
        stdout(&output)
    );
}

#[test]
fn a_packet_without_conformance_trips_the_clause() {
    // §6.2: the XMP packet shall declare `pdfaid:conformance` b.
    let pdf = pdfa2b(b"%PDF-1.7", true, true);
    let weakened = replace_once(
        &pdf,
        b"<pdfaid:conformance>b</pdfaid:conformance>",
        b"<pdfaid:conformance>a</pdfaid:conformance>",
    );
    let (path, _guard) = temp_file("pdfa-wrong-conf.pdf", &weakened);
    let output = run(&["check", &case(&path), "--profile", "pdfa-2b"]);
    assert!(
        stdout(&output).contains("pdfa-metadata") && stdout(&output).contains("6.2"),
        "a packet without `pdfaid:conformance` b trips the clause: {}",
        stdout(&output)
    );
}

#[test]
fn an_attribute_form_identification_is_accepted() {
    // §6.2: XMP allows the identification as an element (`<pdfaid:part>2</…>`)
    // or as an attribute on a description (`pdfaid:part="2"`). Most writers —
    // and the whole veraPDF corpus — use the attribute form, so a reader that
    // matched only the element form rejected every real PDF/A file. The
    // attribute form must carry no metadata finding.
    //
    // The replacement is padded with an XML comment to the element form's byte
    // length, so the stream's `/Length` stays correct and the packet still
    // reads; the comment is ignored by every XMP parser.
    let pdf = pdfa2b(b"%PDF-1.7", true, true);
    let attributed = replace_once(
        &pdf,
        b"<pdfaid:part>2</pdfaid:part><pdfaid:conformance>b</pdfaid:conformance>",
        b"pdfaid:part=\"2\" pdfaid:conformance=\"B\"<!----------------------------->",
    );
    let (path, _guard) = temp_file("pdfa-attr-id.pdf", &attributed);
    let output = run(&["check", &case(&path), "--profile", "pdfa-2b"]);
    let text = stdout(&output);
    assert!(
        !text.contains("pdfa-metadata"),
        "an attribute-form identification is accepted: {text}"
    );
}

#[test]
fn an_attribute_form_wrong_part_still_trips_the_clause() {
    // The attribute form is matched, but a wrong value still trips: the fix
    // accepts the form, not any value.
    let pdf = pdfa2b(b"%PDF-1.7", true, true);
    let attributed = replace_once(
        &pdf,
        b"<pdfaid:part>2</pdfaid:part><pdfaid:conformance>b</pdfaid:conformance>",
        b"pdfaid:part=\"1\" pdfaid:conformance=\"B\"<!----------------------------->",
    );
    let (path, _guard) = temp_file("pdfa-attr-wrong.pdf", &attributed);
    let output = run(&["check", &case(&path), "--profile", "pdfa-2b"]);
    assert!(
        stdout(&output).contains("pdfa-metadata") && stdout(&output).contains("6.2"),
        "a wrong attribute-form part trips the clause: {}",
        stdout(&output)
    );
}

#[test]
fn an_unembedded_font_trips_the_font_clause() {
    // §6.2.11.4.1: a font whose descriptor carries no `/FontFile*` is not
    // embedded, so it is drawn from a substitute.
    let pdf = font_pdf(false);
    let (path, _guard) = temp_file("pdfa-no-embed.pdf", &pdf);
    let output = run(&["check", &case(&path), "--profile", "pdfa-2b"]);
    assert!(
        stdout(&output).contains("pdfa-font") && stdout(&output).contains("6.2.11.4.1"),
        "an unembedded font trips its clause: {}",
        stdout(&output)
    );
}

#[test]
fn an_embedded_font_does_not_trip_the_font_clause() {
    // The control: the same page with an embedded program in the descriptor does
    // not trip §6.2.11.4.1.
    let pdf = font_pdf(true);
    let (path, _guard) = temp_file("pdfa-embedded.pdf", &pdf);
    let output = run(&["check", &case(&path), "--profile", "pdfa-2b"]);
    assert!(
        !stdout(&output).contains("pdfa-font"),
        "an embedded font does not trip §6.2.11.4.1: {}",
        stdout(&output)
    );
}

#[test]
fn a_font_file_referencing_a_null_object_trips_the_clause() {
    // §6.2.11.4.1: a `/FontFile2` key naming a null object is a reference to a
    // program that is not there, so the font is not embedded. The veraPDF corpus
    // case 6-2-11-4-1-t01-fail-a is exactly this.
    let pdf = font_pdf_null_file();
    let (path, _guard) = temp_file("pdfa-null-fontfile.pdf", &pdf);
    let output = run(&["check", &case(&path), "--profile", "pdfa-2b"]);
    assert!(
        stdout(&output).contains("pdfa-font") && stdout(&output).contains("6.2.11.4.1"),
        "a /FontFile2 naming a null object trips §6.2.11.4.1: {}",
        stdout(&output)
    );
}

/// A one-page PDF/A-2b document whose font descriptor carries `/FontFile2 6 0 R`
/// but object 6 is `null` — a reference to a font program that is not there.
fn font_pdf_null_file() -> Vec<u8> {
    use std::collections::BTreeMap;
    let mut out = Vec::new();
    out.extend_from_slice(b"%PDF-1.7\n");
    let mut offsets: BTreeMap<u32, usize> = BTreeMap::new();
    let object =
        |out: &mut Vec<u8>, offsets: &mut BTreeMap<u32, usize>, number: u32, body: &[u8]| {
            offsets.insert(number, out.len());
            out.extend_from_slice(format!("{number} 0 obj\n").as_bytes());
            out.extend_from_slice(body);
            out.extend_from_slice(b"\nendobj\n");
        };
    object(
        &mut out,
        &mut offsets,
        1,
        b"<< /Type /Catalog /Pages 2 0 R /OutputIntents [7 0 R] /Metadata 9 0 R >>",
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
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Resources << /Font << /F1 4 0 R >> >> >>",
    );
    object(
        &mut out,
        &mut offsets,
        4,
        b"<< /Type /Font /Subtype /TrueType /BaseFont /F1 /FontDescriptor 5 0 R >>",
    );
    object(
        &mut out,
        &mut offsets,
        5,
        b"<< /Type /FontDescriptor /FontName /F1 /FontFile2 6 0 R >>",
    );
    // Object 6 is null: the reference names a program that is not there.
    object(&mut out, &mut offsets, 6, b"null");
    object(
        &mut out,
        &mut offsets,
        7,
        b"<< /Type /OutputIntent /S /GTS_PDFX /DestOutputProfile 8 0 R >>",
    );
    object(
        &mut out,
        &mut offsets,
        8,
        b"<< /N 3 /Alternate /DeviceRGB /Length 3 >>\nstream\nICC\nendstream",
    );
    let xmp = b"<?xmp? <x:xmpmeta xmlns:x='adobe:ns:meta/'><rdf:RDF xmlns:rdf='http://www.w3.org/1999/02/22-rdf-syntax-ns#'><rdf:Description rdf:about='' xmlns:pdfaid='http://www.aiim.org/pdfa/ns/id/'><pdfaid:part>2</pdfaid:part><pdfaid:conformance>b</pdfaid:conformance></rdf:Description></rdf:RDF></x:xmpmeta>";
    offsets.insert(9, out.len());
    out.extend_from_slice(b"9 0 obj\n");
    out.extend_from_slice(
        format!(
            "<< /Type /Metadata /Subtype /XML /Length {} >>\nstream\n",
            xmp.len()
        )
        .as_bytes(),
    );
    out.extend_from_slice(xmp);
    out.extend_from_slice(b"\nendstream\nendobj\n");
    let count = 10;
    let xref = out.len();
    out.extend_from_slice(format!("xref\n0 {count}\n").as_bytes());
    out.extend_from_slice(b"0000000000 65535 f \n");
    for number in 1..count {
        match offsets.get(&number) {
            Some(offset) => out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes()),
            None => out.extend_from_slice(b"0000000000 00000 f \n"),
        }
    }
    out.extend_from_slice(format!("trailer\n<< /Size {count} /Root 1 0 R /ID [<00112233445566778899AABBCCDDEEFF><00112233445566778899AABBCCDDEEFF>] >>\n").as_bytes());
    out.extend_from_slice(format!("startxref\n{xref}\n%%EOF\n").as_bytes());
    out
}

/// A one-page PDF/A-2b document (header 1.7, output intent, metadata) whose page
/// resources declare a font `/F1`; `embedded` decides whether the font's
/// descriptor carries a `/FontFile2` program.
fn font_pdf(embedded: bool) -> Vec<u8> {
    use std::collections::BTreeMap;
    let mut out = Vec::new();
    out.extend_from_slice(b"%PDF-1.7\n");
    let mut offsets: BTreeMap<u32, usize> = BTreeMap::new();
    let object =
        |out: &mut Vec<u8>, offsets: &mut BTreeMap<u32, usize>, number: u32, body: &[u8]| {
            offsets.insert(number, out.len());
            out.extend_from_slice(format!("{number} 0 obj\n").as_bytes());
            out.extend_from_slice(body);
            out.extend_from_slice(b"\nendobj\n");
        };
    // 1 catalog, 2 pages, 3 page (with /Font << /F1 4 0 R >>), 4 font, 5
    // descriptor, 6 program stream, 7 output intent, 8 dest profile, 9 metadata.
    object(
        &mut out,
        &mut offsets,
        1,
        b"<< /Type /Catalog /Pages 2 0 R /OutputIntents [7 0 R] /Metadata 9 0 R >>",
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
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Resources << /Font << /F1 4 0 R >> >> >>",
    );
    let descriptor: &[u8] = if embedded {
        b"<< /Type /FontDescriptor /FontName /F1 /FontFile2 6 0 R >>"
    } else {
        b"<< /Type /FontDescriptor /FontName /F1 >>"
    };
    object(
        &mut out,
        &mut offsets,
        4,
        b"<< /Type /Font /Subtype /TrueType /BaseFont /F1 /FirstChar 65 /LastChar 65 /Widths [500] /FontDescriptor 5 0 R >>",
    );
    object(&mut out, &mut offsets, 5, descriptor);
    if embedded {
        offsets.insert(6, out.len());
        out.extend_from_slice(b"6 0 obj\n<< /Length 4 >>\nstream\n0000\nendstream\nendobj\n");
    }
    object(
        &mut out,
        &mut offsets,
        7,
        b"<< /Type /OutputIntent /S /GTS_PDFX /DestOutputProfile 8 0 R >>",
    );
    object(
        &mut out,
        &mut offsets,
        8,
        b"<< /N 3 /Alternate /DeviceRGB /Length 3 >>\nstream\nICC\nendstream",
    );
    let xmp = b"<?xmp? <x:xmpmeta xmlns:x='adobe:ns:meta/'><rdf:RDF xmlns:rdf='http://www.w3.org/1999/02/22-rdf-syntax-ns#'><rdf:Description rdf:about='' xmlns:pdfaid='http://www.aiim.org/pdfa/ns/id/'><pdfaid:part>2</pdfaid:part><pdfaid:conformance>b</pdfaid:conformance></rdf:Description></rdf:RDF></x:xmpmeta>";
    offsets.insert(9, out.len());
    out.extend_from_slice(b"9 0 obj\n");
    out.extend_from_slice(
        format!(
            "<< /Type /Metadata /Subtype /XML /Length {} >>\nstream\n",
            xmp.len()
        )
        .as_bytes(),
    );
    out.extend_from_slice(xmp);
    out.extend_from_slice(b"\nendstream\nendobj\n");
    let count = 10;
    let xref = out.len();
    out.extend_from_slice(format!("xref\n0 {count}\n").as_bytes());
    out.extend_from_slice(b"0000000000 65535 f \n");
    for number in 1..count {
        match offsets.get(&number) {
            Some(offset) => out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes()),
            None => out.extend_from_slice(b"0000000000 00000 f \n"),
        }
    }
    out.extend_from_slice(format!("trailer\n<< /Size {count} /Root 1 0 R /ID [<00112233445566778899AABBCCDDEEFF><00112233445566778899AABBCCDDEEFF>] >>\n").as_bytes());
    out.extend_from_slice(format!("startxref\n{xref}\n%%EOF\n").as_bytes());
    out
}

#[test]
fn an_encrypted_file_trips_the_encryption_clause() {
    // §6.1.2: PDF/A forbids an encrypted document. The committed fixture is
    // encrypted with the user password "user"; the profile still opens it to
    // read its structure and reports the clause.
    let bytes = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/fixtures/encrypted-r4-rc4.pdf"
    ))
    .expect("read the encrypted fixture");
    let (path, _guard) = temp_file("pdfa-encrypted.pdf", &bytes);
    let output = run(&[
        "check",
        &case(&path),
        "--profile",
        "pdfa-2b",
        "--password",
        "user",
    ]);
    assert!(
        stdout(&output).contains("pdfa-encrypted") && stdout(&output).contains("6.1.2"),
        "an encrypted file trips the encryption clause: {}",
        stdout(&output)
    );
}

#[test]
fn a_postscript_xobject_trips_its_clause() {
    // §6.2.9: a PostScript XObject (/Subtype /PS) runs arbitrary PostScript on
    // the viewer, which PDF/A forbids.
    let pdf = ps_xobject_pdf(b"PS");
    let (path, _guard) = temp_file("pdfa-ps-xobject.pdf", &pdf);
    let output = run(&["check", &case(&path), "--profile", "pdfa-2b"]);
    assert!(
        stdout(&output).contains("pdfa-postscript-xobject") && stdout(&output).contains("6.2.9"),
        "a PostScript XObject trips its clause: {}",
        stdout(&output)
    );
}

#[test]
fn a_form_xobject_does_not_trip_the_clause() {
    // The control: a /Subtype /Form XObject is the normal, allowed kind.
    let pdf = ps_xobject_pdf(b"Form");
    let (path, _guard) = temp_file("pdfa-form-xobject.pdf", &pdf);
    let output = run(&["check", &case(&path), "--profile", "pdfa-2b"]);
    assert!(
        !stdout(&output).contains("pdfa-postscript-xobject"),
        "a Form XObject does not trip the clause: {}",
        stdout(&output)
    );
}

/// A one-page PDF/A-2b document whose page `/Resources` `/XObject` carries a
/// stream named `/PS1`. `subtype` is `/PS` (forbidden) or `/Form` (allowed).
fn ps_xobject_pdf(subtype: &[u8]) -> Vec<u8> {
    use std::collections::BTreeMap;
    let mut out = Vec::new();
    out.extend_from_slice(b"%PDF-1.7\n");
    let mut offsets: BTreeMap<u32, usize> = BTreeMap::new();
    let object =
        |out: &mut Vec<u8>, offsets: &mut BTreeMap<u32, usize>, number: u32, body: &[u8]| {
            offsets.insert(number, out.len());
            out.extend_from_slice(format!("{number} 0 obj\n").as_bytes());
            out.extend_from_slice(body);
            out.extend_from_slice(b"\nendobj\n");
        };
    // 1 catalog, 2 pages, 3 page (with /XObject << /PS1 4 0 R >>), 4 xobject
    // stream, 5 output intent, 6 dest profile, 7 metadata.
    object(
        &mut out,
        &mut offsets,
        1,
        b"<< /Type /Catalog /Pages 2 0 R /OutputIntents [5 0 R] /Metadata 7 0 R >>",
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
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Resources << /XObject << /PS1 4 0 R >> >> >>",
    );
    offsets.insert(4, out.len());
    out.extend_from_slice(b"4 0 obj\n<< /Subtype /");
    out.extend_from_slice(subtype);
    out.extend_from_slice(b" /FormType 1 /Length 0 >>\nstream\n\nendstream\nendobj\n");
    object(
        &mut out,
        &mut offsets,
        5,
        b"<< /Type /OutputIntent /S /GTS_PDFX /DestOutputProfile 6 0 R >>",
    );
    object(
        &mut out,
        &mut offsets,
        6,
        b"<< /N 3 /Alternate /DeviceRGB /Length 3 >>\nstream\nICC\nendstream",
    );
    let xmp = b"<?xmp? <x:xmpmeta xmlns:x='adobe:ns:meta/'><rdf:RDF xmlns:rdf='http://www.w3.org/1999/02/22-rdf-syntax-ns#'><rdf:Description rdf:about='' xmlns:pdfaid='http://www.aiim.org/pdfa/ns/id/'><pdfaid:part>2</pdfaid:part><pdfaid:conformance>b</pdfaid:conformance></rdf:Description></rdf:RDF></x:xmpmeta>";
    offsets.insert(7, out.len());
    out.extend_from_slice(b"7 0 obj\n");
    out.extend_from_slice(
        format!(
            "<< /Type /Metadata /Subtype /XML /Length {} >>\nstream\n",
            xmp.len()
        )
        .as_bytes(),
    );
    out.extend_from_slice(xmp);
    out.extend_from_slice(b"\nendstream\nendobj\n");
    let count = 8;
    let xref = out.len();
    out.extend_from_slice(format!("xref\n0 {count}\n").as_bytes());
    out.extend_from_slice(b"0000000000 65535 f \n");
    for number in 1..count {
        match offsets.get(&number) {
            Some(offset) => out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes()),
            None => out.extend_from_slice(b"0000000000 00000 f \n"),
        }
    }
    out.extend_from_slice(format!("trailer\n<< /Size {count} /Root 1 0 R /ID [<00112233445566778899AABBCCDDEEFF><00112233445566778899AABBCCDDEEFF>] >>\n").as_bytes());
    out.extend_from_slice(format!("startxref\n{xref}\n%%EOF\n").as_bytes());
    out
}

#[test]
fn an_unknown_profile_is_a_usage_error() {
    let pdf = pdfa2b(b"%PDF-1.7", true, true);
    let (path, _guard) = temp_file("pdfa-unknown.pdf", &pdf);
    let output = run(&["check", &case(&path), "--profile", "pdfa-9z"]);
    // A wrong command line is exit 1, the same code `check --strict` uses for a
    // bad argument.
    assert_exit(&output, 1);
    let message = stderr(&output);
    assert!(
        message.contains("unknown profile")
            && message.contains("pdfa-1b")
            && message.contains("pdfa-3b"),
        "an unknown profile is a usage error naming every profile: {message}"
    );
}

// ---------------------------------------------------------------------------
// PDF/A-4 (ISO 19005-4): the clauses behind `check --profile pdfa-4`. PDF/A-4 is
// the first part built on PDF 2.0, so the header is `%PDF-2.n`, the trailer
// rules sit under §6.1.3, and the catalog may carry a `/Version` key. Each case
// is a file built in the test and never committed, with a control that does not
// trip the clause it targets.
// ---------------------------------------------------------------------------

/// A one-page PDF/A-4 document: header 2.0, a catalog with `/Metadata`, then the
/// page tree. `header` lets a case degrade the version; `info` adds a trailer
/// `/Info` dictionary; `catalog_version` adds a catalog `/Version` key;
/// `after_eof` appends bytes past the last `%%EOF`. The rest is conforming.
fn pdfa4(
    header: &[u8],
    info: Option<&[u8]>,
    catalog_version: Option<&[u8]>,
    after_eof: bool,
) -> Vec<u8> {
    pdfa4_with(header, info, catalog_version, after_eof, true)
}

/// The same as [`pdfa4`], but `binary_comment` controls whether the §6.1.2-2
/// binary comment is written, so a case can omit it while the xref offsets stay
/// correct (they are measured from the start of the whole file).
fn pdfa4_with(
    header: &[u8],
    info: Option<&[u8]>,
    catalog_version: Option<&[u8]>,
    after_eof: bool,
    binary_comment: bool,
) -> Vec<u8> {
    use std::collections::BTreeMap;
    let mut out = Vec::new();
    out.extend_from_slice(header);
    out.extend_from_slice(b"\n");
    // §6.1.2-2: the binary comment — a % followed by four bytes above 127.
    if binary_comment {
        out.extend_from_slice(b"%\xe2\xe3\xcf\xd3\n");
    }
    let mut offsets: BTreeMap<u32, usize> = BTreeMap::new();
    let object =
        |out: &mut Vec<u8>, offsets: &mut BTreeMap<u32, usize>, number: u32, body: &[u8]| {
            offsets.insert(number, out.len());
            out.extend_from_slice(format!("{number} 0 obj\n").as_bytes());
            out.extend_from_slice(body);
            out.extend_from_slice(b"\nendobj\n");
        };
    // 1 catalog, 2 pages, 3 page, 4 content, 5 metadata stream, and optionally
    // 6 the /Info dictionary.
    let mut catalog = b"<< /Type /Catalog /Pages 2 0 R /Metadata 5 0 R".to_vec();
    if let Some(version) = catalog_version {
        catalog.extend_from_slice(b" /Version ");
        catalog.extend_from_slice(version);
    }
    catalog.extend_from_slice(b" >>");
    object(&mut out, &mut offsets, 1, &catalog);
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
    offsets.insert(4, out.len());
    out.extend_from_slice(b"4 0 obj\n<< /Length 3 >>\nstream\nq Q\nendstream\nendobj\n");
    // The XMP packet declares `pdfaid:part` 4, so a conforming file identifies
    // itself as PDF/A-4.
    let xmp = b"<?xmp? <x:xmpmeta xmlns:x='adobe:ns:meta/'><rdf:RDF xmlns:rdf='http://www.w3.org/1999/02/22-rdf-syntax-ns#'><rdf:Description rdf:about='' xmlns:pdfaid='http://www.aiim.org/pdfa/ns/id/'><pdfaid:part>4</pdfaid:part><pdfaid:rev>2020</pdfaid:rev></rdf:Description></rdf:RDF></x:xmpmeta>";
    offsets.insert(5, out.len());
    out.extend_from_slice(b"5 0 obj\n");
    out.extend_from_slice(
        format!(
            "<< /Type /Metadata /Subtype /XML /Length {} >>\nstream\n",
            xmp.len()
        )
        .as_bytes(),
    );
    out.extend_from_slice(xmp);
    out.extend_from_slice(b"\nendstream\nendobj\n");
    // The optional /Info dictionary, object 6, named from the trailer.
    let mut trailer =
        "<< /Size 7 /Root 1 0 R /ID [<00112233445566778899AABBCCDDEEFF><00112233445566778899AABBCCDDEEFF>]".to_string();
    if let Some(info) = info {
        object(&mut out, &mut offsets, 6, info);
        trailer.push_str(" /Info 6 0 R");
    }
    trailer.push_str(" >>");
    let xref = out.len();
    out.extend_from_slice(b"xref\n0 7\n");
    out.extend_from_slice(b"0000000000 65535 f \n");
    for number in 1..7 {
        match offsets.get(&number) {
            Some(offset) => out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes()),
            None => out.extend_from_slice(b"0000000000 00000 f \n"),
        }
    }
    out.extend_from_slice(format!("trailer\n{trailer}\n").as_bytes());
    out.extend_from_slice(format!("startxref\n{xref}\n%%EOF\n").as_bytes());
    if after_eof {
        out.extend_from_slice(b"trailing data\n");
    }
    out
}

#[test]
fn a_conforming_pdfa4_file_has_no_profile_findings() {
    // The control: a 2.0 header, a non-empty /ID, and an XMP packet declaring
    // `pdfaid:part` 4 trip no PDF/A-4 clause.
    let pdf = pdfa4(b"%PDF-2.0", None, None, false);
    let (path, _guard) = temp_file("pdfa4-conforming.pdf", &pdf);
    let output = run(&["check", &case(&path), "--profile", "pdfa-4"]);
    assert_exit(&output, 0);
    assert!(
        stdout(&output).contains("no structural findings"),
        "a conforming PDF/A-4 file trips no clause: {}",
        stdout(&output)
    );
}

#[test]
fn a_pdf1_header_trips_the_version_clause() {
    // §6.1.2-1: PDF/A-4 requires `%PDF-2.n`; a 1.7 header is not PDF/A-4.
    let pdf = pdfa4(b"%PDF-1.7", None, None, false);
    let (path, _guard) = temp_file("pdfa4-v1.pdf", &pdf);
    let output = run(&["check", &case(&path), "--profile", "pdfa-4"]);
    assert!(
        stdout(&output).contains("pdfa4-version") && stdout(&output).contains("6.1.2"),
        "a 1.7 header trips §6.1.2: {}",
        stdout(&output)
    );
}

#[test]
fn a_pdfa4_missing_binary_comment_trips_the_version_clause() {
    // §6.1.2-2: the header EOL shall be followed by a % and four bytes above
    // 127. A file without the binary comment is not PDF/A-4.
    let pdf = pdfa4_with(b"%PDF-2.0", None, None, false, false);
    let (path, _guard) = temp_file("pdfa4-no-binary.pdf", &pdf);
    let output = run(&["check", &case(&path), "--profile", "pdfa-4"]);
    assert!(
        stdout(&output).contains("pdfa4-version") && stdout(&output).contains("6.1.2"),
        "a missing binary comment trips §6.1.2: {}",
        stdout(&output)
    );
}

#[test]
fn data_after_eof_trips_its_clause() {
    // §6.1.3-3: no data shall follow the last %%EOF marker.
    let pdf = pdfa4(b"%PDF-2.0", None, None, true);
    let (path, _guard) = temp_file("pdfa4-after-eof.pdf", &pdf);
    let output = run(&["check", &case(&path), "--profile", "pdfa-4"]);
    assert!(
        stdout(&output).contains("pdfa4-after-eof") && stdout(&output).contains("6.1.3"),
        "data after %%EOF trips §6.1.3: {}",
        stdout(&output)
    );
}

#[test]
fn a_trailer_info_without_piece_info_trips_its_clause() {
    // §6.1.3-4: the trailer /Info key is allowed only when the catalog carries
    // /PieceInfo. A trailer /Info without it is a finding.
    let pdf = pdfa4(
        b"%PDF-2.0",
        Some(b"<< /ModDate (D:20200101000000) >>"),
        None,
        false,
    );
    let (path, _guard) = temp_file("pdfa4-info.pdf", &pdf);
    let output = run(&["check", &case(&path), "--profile", "pdfa-4"]);
    assert!(
        stdout(&output).contains("pdfa4-info") && stdout(&output).contains("6.1.3"),
        "a trailer /Info without /PieceInfo trips §6.1.3: {}",
        stdout(&output)
    );
}

#[test]
fn an_info_dictionary_with_more_than_moddate_trips_its_clause() {
    // §6.1.3-5: an information dictionary shall only contain /ModDate. An /Author
    // key alongside it is a finding. The catalog carries /PieceInfo so §6.1.3-4
    // is satisfied and only §6.1.3-5 trips.
    let pdf = pdfa4_with_piece_info(b"<< /ModDate (D:20200101000000) /Author (someone) >>");
    let (path, _guard) = temp_file("pdfa4-info-author.pdf", &pdf);
    let output = run(&["check", &case(&path), "--profile", "pdfa-4"]);
    let out = stdout(&output);
    assert!(
        out.contains("pdfa4-info") && out.contains("/Author"),
        "an /Info dictionary with /Author trips §6.1.3: {out}"
    );
    // §6.1.3-4 is satisfied (the catalog has /PieceInfo), so the missing-piece-
    // info finding is absent.
    assert!(
        !out.contains("no /PieceInfo"),
        "the piece-info clause is satisfied: {out}"
    );
}

/// A conforming PDF/A-4 file whose catalog carries `/PieceInfo` (so a trailer
/// `/Info` is allowed) and whose `/Info` dictionary is `info`.
fn pdfa4_with_piece_info(info: &[u8]) -> Vec<u8> {
    use std::collections::BTreeMap;
    let mut out = Vec::new();
    out.extend_from_slice(b"%PDF-2.0\n%\xe2\xe3\xcf\xd3\n");
    let mut offsets: BTreeMap<u32, usize> = BTreeMap::new();
    let object =
        |out: &mut Vec<u8>, offsets: &mut BTreeMap<u32, usize>, number: u32, body: &[u8]| {
            offsets.insert(number, out.len());
            out.extend_from_slice(format!("{number} 0 obj\n").as_bytes());
            out.extend_from_slice(body);
            out.extend_from_slice(b"\nendobj\n");
        };
    // 1 catalog (with /PieceInfo), 2 pages, 3 page, 4 content, 5 metadata,
    // 6 piece info, 7 info dictionary.
    object(
        &mut out,
        &mut offsets,
        1,
        b"<< /Type /Catalog /Pages 2 0 R /Metadata 5 0 R /PieceInfo 6 0 R >>",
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
    offsets.insert(4, out.len());
    out.extend_from_slice(b"4 0 obj\n<< /Length 8 >>\nstream\n1 0 0 rg\nendstream\nendobj\n");
    let xmp = b"<?xmp? <x:xmpmeta xmlns:x='adobe:ns:meta/'><rdf:RDF xmlns:rdf='http://www.w3.org/1999/02/22-rdf-syntax-ns#'><rdf:Description rdf:about='' xmlns:pdfaid='http://www.aiim.org/pdfa/ns/id/'><pdfaid:part>4</pdfaid:part><pdfaid:rev>2020</pdfaid:rev></rdf:Description></rdf:RDF></x:xmpmeta>";
    offsets.insert(5, out.len());
    out.extend_from_slice(b"5 0 obj\n");
    out.extend_from_slice(
        format!(
            "<< /Type /Metadata /Subtype /XML /Length {} >>\nstream\n",
            xmp.len()
        )
        .as_bytes(),
    );
    out.extend_from_slice(xmp);
    out.extend_from_slice(b"\nendstream\nendobj\n");
    object(&mut out, &mut offsets, 6, b"<< /Type /PieceInfo >>");
    object(&mut out, &mut offsets, 7, info);
    let xref = out.len();
    out.extend_from_slice(b"xref\n0 8\n");
    out.extend_from_slice(b"0000000000 65535 f \n");
    for number in 1..8 {
        match offsets.get(&number) {
            Some(offset) => out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes()),
            None => out.extend_from_slice(b"0000000000 00000 f \n"),
        }
    }
    out.extend_from_slice(b"trailer\n<< /Size 8 /Root 1 0 R /Info 7 0 R /ID [<00112233445566778899AABBCCDDEEFF><00112233445566778899AABBCCDDEEFF>] >>\n");
    out.extend_from_slice(format!("startxref\n{xref}\n%%EOF\n").as_bytes());
    out
}

#[test]
fn a_catalog_version_that_is_not_2_n_trips_its_clause() {
    // §6.1.12-1: if the catalog carries /Version, it shall match `2.n` with n a
    // single digit. `/Version (1.7)` is a finding.
    let pdf = pdfa4(b"%PDF-2.0", None, Some(b"(1.7)"), false);
    let (path, _guard) = temp_file("pdfa4-catalog-version.pdf", &pdf);
    let output = run(&["check", &case(&path), "--profile", "pdfa-4"]);
    assert!(
        stdout(&output).contains("pdfa4-catalog-version") && stdout(&output).contains("6.1.12"),
        "a /Version of 1.7 trips §6.1.12: {}",
        stdout(&output)
    );
}

#[test]
fn a_catalog_version_of_2_n_does_not_trip() {
    // The control: `/Version (2.0)` matches `2.n`, so §6.1.12 is satisfied.
    let pdf = pdfa4(b"%PDF-2.0", None, Some(b"(2.0)"), false);
    let (path, _guard) = temp_file("pdfa4-catalog-version-ok.pdf", &pdf);
    let output = run(&["check", &case(&path), "--profile", "pdfa-4"]);
    assert_exit(&output, 0);
    assert!(
        stdout(&output).contains("no structural findings"),
        "a /Version of 2.0 does not trip §6.1.12: {}",
        stdout(&output)
    );
}

#[test]
fn an_xmp_packet_declaring_part_2_trips_the_identification_clause() {
    // §6.2: the XMP packet shall declare `pdfaid:part` 4. A packet declaring
    // part 2 does not identify the file as PDF/A-4.
    let pdf = pdfa4_part2_xmp();
    let (path, _guard) = temp_file("pdfa4-part2-xmp.pdf", &pdf);
    let output = run(&["check", &case(&path), "--profile", "pdfa-4"]);
    assert!(
        stdout(&output).contains("pdfa4-metadata") && stdout(&output).contains("6.2"),
        "a part-2 XMP packet trips §6.2: {}",
        stdout(&output)
    );
}

// ---------------------------------------------------------------------------
// PDF/A-1b and PDF/A-3b (ISO 19005-1, ISO 19005-3): the profile tables built
// on the shared object-model clauses. PDF/A-1 accepts a 1.0–1.4 header and
// identifies as part 1; PDF/A-3 uses the PDF/A-2 header range and identifies
// as part 3.
// ---------------------------------------------------------------------------

fn pdfa_with_part(header: &[u8], part: &[u8]) -> Vec<u8> {
    let pdf = pdfa2b(header, true, true);
    let replacement = [b"<pdfaid:part>".as_slice(), part, b"</pdfaid:part>"].concat();
    replace_once(&pdf, b"<pdfaid:part>2</pdfaid:part>", &replacement)
}

#[test]
fn a_conforming_pdfa1b_file_has_no_profile_findings() {
    let pdf = pdfa_with_part(b"%PDF-1.4", b"1");
    let (path, _guard) = temp_file("a1b-clean.pdf", &pdf);
    let output = run(&["check", &case(&path), "--profile", "pdfa-1b"]);
    assert_exit(&output, 0);
    assert!(
        stdout(&output).contains("no structural findings"),
        "a conforming PDF/A-1b file has no profile findings: {}",
        stdout(&output)
    );
}

#[test]
fn a_pdfa1b_file_accepts_a_1_0_header_but_rejects_1_5_and_7() {
    for (header, valid) in [
        (b"%PDF-1.0".as_slice(), true),
        (b"%PDF-1.4".as_slice(), true),
        (b"%PDF-1.5".as_slice(), false),
        (b"%PDF-1.7".as_slice(), false),
    ] {
        let pdf = pdfa_with_part(header, b"1");
        let (path, _guard) = temp_file("pdfa1b-version.pdf", &pdf);
        let output = run(&["check", &case(&path), "--profile", "pdfa-1b"]);
        let found = stdout(&output).contains("pdfa-version");
        assert_eq!(
            found,
            !valid,
            "PDF/A-1b version check for {}: {}",
            String::from_utf8_lossy(header),
            stdout(&output)
        );
    }
}

#[test]
fn a_pdfa1b_packet_must_declare_part_1() {
    let pdf = pdfa_with_part(b"%PDF-1.4", b"2");
    let (path, _guard) = temp_file("pdfa1b-wrong-part.pdf", &pdf);
    let output = run(&["check", &case(&path), "--profile", "pdfa-1b"]);
    assert!(
        stdout(&output).contains("pdfa-metadata")
            && stdout(&output).contains("does not declare `pdfaid:part` 1"),
        "a PDF/A-1b file declaring part 2 trips the identification clause: {}",
        stdout(&output)
    );
}

#[test]
fn a_conforming_pdfa3b_file_has_no_profile_findings() {
    let pdf = pdfa_with_part(b"%PDF-1.7", b"3");
    let (path, _guard) = temp_file("a3b-clean.pdf", &pdf);
    let output = run(&["check", &case(&path), "--profile", "pdfa-3b"]);
    assert_exit(&output, 0);
    assert!(
        stdout(&output).contains("no structural findings"),
        "a conforming PDF/A-3b file has no profile findings: {}",
        stdout(&output)
    );
}

#[test]
fn a_pdfa3b_packet_must_declare_part_3() {
    let pdf = pdfa_with_part(b"%PDF-1.7", b"2");
    let (path, _guard) = temp_file("pdfa3b-wrong-part.pdf", &pdf);
    let output = run(&["check", &case(&path), "--profile", "pdfa-3b"]);
    assert!(
        stdout(&output).contains("pdfa-metadata")
            && stdout(&output).contains("does not declare `pdfaid:part` 3"),
        "a PDF/A-3b file declaring part 2 trips the identification clause: {}",
        stdout(&output)
    );
}

/// A conforming PDF/A-4 file whose XMP packet declares `pdfaid:part` 2 instead
/// of 4, so the identification clause trips.
fn pdfa4_part2_xmp() -> Vec<u8> {
    let mut pdf = pdfa4(b"%PDF-2.0", None, None, false);
    pdf = replace_once(
        &pdf,
        b"<pdfaid:part>4</pdfaid:part>",
        b"<pdfaid:part>2</pdfaid:part>",
    );
    pdf
}
