//! Tests for the PDF/A structural/metadata/embedded-file clauses added beside
//! the profile object-model checks: stream dictionaries and filters,
//! optional-content configuration, metadata stream/XMP headers, PDF/A-4 XMP
//! identification, and embedded-file metadata.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn binary() -> Command {
    Command::new(env!("CARGO_BIN_EXE_pdf2"))
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures")
        .join(name)
}

fn check(path: &Path, profile: &str, json: bool) -> Output {
    let mut command = binary();
    command.args([
        "check",
        path.to_str().expect("utf-8 path"),
        "--profile",
        profile,
    ]);
    if json {
        command.arg("--json");
    }
    command.output().expect("spawn pdf2")
}

#[test]
fn damaged_pdfa2b_structure_fixture_reports_stream_oc_and_metadata_findings() {
    let path = fixture("pdfa2b-damaged-structure.pdf");
    let output = check(&path, "pdfa-2b", false);
    assert_eq!(output.status.code(), Some(1), "{}", stdout(&output));
    let text = stdout(&output);
    for needle in [
        "pdfa-stream (6.1.7.1)",
        "pdfa-stream (6.1.7.2)",
        "pdfa-optional-content (6.9)",
        "pdfa-metadata-stream (6.6.2.1)",
    ] {
        assert!(text.contains(needle), "missing {needle} in: {text}");
    }
    assert!(text.contains("LZWDecode") && text.contains("Crypt"));
    assert!(text.contains("`bytes`") && text.contains("`encoding`"));

    let json = stdout(&check(&path, "pdfa-2b", true));
    for needle in [
        "\"check\":\"pdfa-stream\",\"clause\":\"6.1.7.1\"",
        "\"check\":\"pdfa-stream\",\"clause\":\"6.1.7.2\"",
        "\"check\":\"pdfa-optional-content\",\"clause\":\"6.9\"",
        "\"check\":\"pdfa-metadata-stream\",\"clause\":\"6.6.2.1\"",
    ] {
        assert!(json.contains(needle), "missing {needle} in JSON: {json}");
    }
}

#[test]
fn pdfa1b_structure_fixture_uses_pdfa1_stream_oc_and_metadata_clauses() {
    let path = fixture("pdfa2b-damaged-structure.pdf");
    let text = stdout(&check(&path, "pdfa-1b", false));
    for needle in [
        "pdfa-stream (6.1.7)",
        "pdfa-stream (6.1.10)",
        "pdfa-optional-content (6.1.13)",
        "pdfa-metadata-stream (6.7.2)",
        "pdfa-metadata-stream (6.7.5)",
    ] {
        assert!(text.contains(needle), "missing {needle} in: {text}");
    }
    let json = stdout(&check(&path, "pdfa-1b", true));
    for needle in [
        "\"check\":\"pdfa-stream\",\"clause\":\"6.1.7\"",
        "\"check\":\"pdfa-stream\",\"clause\":\"6.1.10\"",
        "\"check\":\"pdfa-optional-content\",\"clause\":\"6.1.13\"",
        "\"check\":\"pdfa-metadata-stream\",\"clause\":\"6.7.2\"",
        "\"check\":\"pdfa-metadata-stream\",\"clause\":\"6.7.5\"",
    ] {
        assert!(json.contains(needle), "missing {needle} in JSON: {json}");
    }
}

#[test]
fn pdfa4_damaged_xmp_fixture_reports_rev_and_conformance_clauses() {
    let path = fixture("pdfa4-damaged-xmp.pdf");
    let output = check(&path, "pdfa-4", false);
    assert_eq!(output.status.code(), Some(1), "{}", stdout(&output));
    let text = stdout(&output);
    assert!(text.contains("pdfa-xmp (6.7.3)"), "{text}");
    assert!(
        text.contains("pdfaid:rev") && text.contains("2020"),
        "{text}"
    );
    assert!(text.contains("pdfaid:conformance"), "{text}");
    assert!(!text.contains("pdfa-metadata-stream"), "{text}");
    let json = stdout(&check(&path, "pdfa-4", true));
    assert!(
        json.contains("\"check\":\"pdfa-xmp\",\"clause\":\"6.7.3\""),
        "{json}"
    );
}

#[test]
fn pdfa3b_and_pdfa4_damaged_embedded_fixture_reports_filespec_and_mime_clauses() {
    let path = fixture("pdfa3b-damaged-embedded.pdf");
    let output = check(&path, "pdfa-3b", false);
    assert_eq!(output.status.code(), Some(1), "{}", stdout(&output));
    let text = stdout(&output);
    assert!(text.contains("pdfa-embedded-file (6.8)"), "{text}");
    assert!(text.contains("/F or /UF"), "{text}");
    assert!(text.contains("/AFRelationship"), "{text}");
    assert!(text.contains("MIME /Subtype"), "{text}");
    let json = stdout(&check(&path, "pdfa-3b", true));
    assert!(
        json.contains("\"check\":\"pdfa-embedded-file\",\"clause\":\"6.8\""),
        "{json}"
    );

    let pdfa4 = stdout(&check(&path, "pdfa-4", false));
    assert!(pdfa4.contains("pdfa-embedded-file (6.9)"), "{pdfa4}");
    let json = stdout(&check(&path, "pdfa-4", true));
    assert!(
        json.contains("\"check\":\"pdfa-embedded-file\",\"clause\":\"6.9\""),
        "{json}"
    );
}

#[test]
fn another_damaged_fixture_does_not_trip_the_new_checks() {
    let path = fixture("pdfa2b-damaged-graphics.pdf");
    let text = stdout(&check(&path, "pdfa-2b", false));
    for check in [
        "pdfa-stream",
        "pdfa-optional-content",
        "pdfa-metadata-stream",
        "pdfa-embedded-file",
        "pdfa-xmp",
    ] {
        assert!(!text.contains(check), "unexpected {check} in: {text}");
    }
}

fn stream(dict: &str, data: &[u8]) -> Vec<u8> {
    let mut out = format!("<< {dict} /Length {} >>\nstream\n", data.len()).into_bytes();
    out.extend_from_slice(data);
    out.extend_from_slice(b"\nendstream");
    out
}

fn pdf(header: &[u8], objects: &[Vec<u8>]) -> Vec<u8> {
    let mut out = header.to_vec();
    out.extend_from_slice(b"\n%\xe2\xe3\xcf\xd3\n");
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n", index + 1).as_bytes());
        out.extend_from_slice(body);
        out.extend_from_slice(b"\nendobj\n");
    }
    let count = objects.len() + 1;
    let xref = out.len();
    out.extend_from_slice(format!("xref\n0 {count}\n0000000000 65535 f \n").as_bytes());
    for offset in offsets {
        out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(
        format!(
            "trailer\n<< /Size {count} /Root 1 0 R /ID [<00112233445566778899AABBCCDDEEFF><00112233445566778899AABBCCDDEEFF>] >>\nstartxref\n{xref}\n%%EOF\n"
        )
        .as_bytes(),
    );
    out
}

fn xmp(part: &str) -> Vec<u8> {
    let packet = format!(
        "<?xpacket begin='' id='W5M0MpCehiHzreSzNTczkc9d'?><x:xmpmeta xmlns:x='adobe:ns:meta/'><rdf:RDF xmlns:rdf='http://www.w3.org/1999/02/22-rdf-syntax-ns#'><rdf:Description rdf:about='' xmlns:pdfaid='http://www.aiim.org/pdfa/ns/id/'><pdfaid:part>{part}</pdfaid:part><pdfaid:conformance>b</pdfaid:conformance></rdf:Description></rdf:RDF></x:xmpmeta><?xpacket end='w'?>"
    );
    stream("/Type /Metadata /Subtype /XML", packet.as_bytes())
}

fn temp_file(name: &str, bytes: &[u8]) -> PathBuf {
    let mut path = std::env::temp_dir();
    path.push(format!("pdf2-pdfa-structure-{}-{name}", std::process::id()));
    std::fs::write(&path, bytes).expect("write fixture");
    path
}

#[test]
fn clean_pdfa3b_embedded_file_and_cyclic_name_tree_do_not_hang_or_trip() {
    let profile = stream("/N 3 /Alternate /DeviceRGB", b"ICC");
    let base = |filespec: &[u8], embedded: Vec<u8>, tree: &[u8]| {
        pdf(
            b"%PDF-1.7",
            &[
                b"<< /Type /Catalog /Pages 2 0 R /OutputIntents [5 0 R] /Metadata 7 0 R /Names << /EmbeddedFiles 10 0 R >> /AF [8 0 R] >>".to_vec(),
                b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
                b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Resources << >> >>".to_vec(),
                stream("", b""),
                b"<< /Type /OutputIntent /S /GTS_PDFA1 /DestOutputProfile 6 0 R >>".to_vec(),
                profile.clone(),
                xmp("3"),
                filespec.to_vec(),
                embedded,
                tree.to_vec(),
            ],
        )
    };
    let filespec =
        b"<< /Type /Filespec /F (ok.txt) /UF (ok.txt) /AFRelationship /Data /EF << /F 9 0 R >> >>";
    let embedded = stream("/Type /EmbeddedFile /Subtype /text#2Fplain", b"x");
    let clean = base(filespec, embedded, b"<< /Names [(ok.txt) 8 0 R] >>");
    let path = temp_file("clean.pdf", &clean);
    let output = check(&path, "pdfa-3b", false);
    let _ = std::fs::remove_file(&path);
    assert_eq!(output.status.code(), Some(0), "{}", stdout(&output));

    // The same tree node points at itself through /Kids and also holds a
    // conforming filespec value; the bounded visited-node walk must terminate
    // without recursing forever and leave the clean document without findings.
    let cyclic = base(
        filespec,
        stream("/Type /EmbeddedFile /Subtype /text#2Fplain", b"x"),
        b"<< /Names [(ok.txt) 8 0 R] /Kids [10 0 R] >>",
    );
    let path = temp_file("cycle.pdf", &cyclic);
    let output = check(&path, "pdfa-3b", false);
    let _ = std::fs::remove_file(&path);
    assert_eq!(output.status.code(), Some(0), "{}", stdout(&output));
}
