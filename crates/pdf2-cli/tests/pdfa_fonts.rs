//! Regression tests for PDF/A font-embedding reporting: Type 3 fonts are
//! self-contained and exempt, Type 0 composite fonts carry their descriptor on
//! the descendant CIDFont, and each part reports its own embedding clause.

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

fn temp_file(name: &str, bytes: &[u8]) -> PathBuf {
    let mut path = std::env::temp_dir();
    path.push(format!("pdf2-pdfa-fonts-{}-{name}", std::process::id()));
    std::fs::write(&path, bytes).expect("write fixture");
    path
}

#[test]
fn clean_pdfa2b_type3_and_embedded_type0_fonts_have_no_font_finding() {
    for name in ["pdfa2b-type3-font.pdf", "pdfa2b-type0-embedded.pdf"] {
        let path = fixture(name);
        let output = check(&path, "pdfa-2b", false);
        let text = stdout(&output);
        assert_eq!(output.status.code(), Some(0), "{name}: {text}");
        assert!(!text.contains("pdfa-font"), "{name}: {text}");
        let json = stdout(&check(&path, "pdfa-2b", true));
        assert!(
            json.contains("\"ok\":true") && !json.contains("pdfa-font"),
            "{name}: {json}"
        );
    }
}

#[test]
fn pdfa4_accepts_embedded_type0_and_type3_fonts() {
    // The PDF/A-2b fixtures have a 1.7 header and part-2 XMP, so PDF/A-4
    // reports those other findings; the font check itself must stay silent.
    for name in ["pdfa2b-type3-font.pdf", "pdfa2b-type0-embedded.pdf"] {
        let path = fixture(name);
        let text = stdout(&check(&path, "pdfa-4", false));
        assert!(!text.contains("pdfa-font"), "{name}: {text}");
    }
}

#[test]
fn pdfa4_unembedded_type0_descendant_reports_clause_6_2_10_4_1() {
    let path = fixture("pdfa4-type0-unembedded.pdf");
    let output = check(&path, "pdfa-4", false);
    assert_eq!(output.status.code(), Some(1), "{}", stdout(&output));
    let text = stdout(&output);
    assert!(text.contains("pdfa-font (6.2.10.4.1)"), "{text}");
    assert!(text.contains("composite font"), "{text}");
    let json = stdout(&check(&path, "pdfa-4", true));
    assert!(
        json.contains("\"check\":\"pdfa-font\",\"clause\":\"6.2.10.4.1\""),
        "{json}"
    );
}

#[test]
fn pdfa1b_unembedded_simple_font_reports_clause_6_3_4() {
    let pdf = pdfa1b_unembedded_font();
    let path = temp_file("a1b-unembedded.pdf", &pdf);
    let output = check(&path, "pdfa-1b", false);
    assert_eq!(output.status.code(), Some(1), "{}", stdout(&output));
    let text = stdout(&output);
    assert!(text.contains("pdfa-font (6.3.4)"), "{text}");
    let json = stdout(&check(&path, "pdfa-1b", true));
    let _ = std::fs::remove_file(&path);
    assert!(
        json.contains("\"check\":\"pdfa-font\",\"clause\":\"6.3.4\""),
        "{json}"
    );
}

/// A minimal PDF/A-1b file with one TrueType font whose descriptor has no
/// `/FontFile*` program.
fn pdfa1b_unembedded_font() -> Vec<u8> {
    let packet = b"<?xpacket begin='' id='W5M0MpCehiHzreSzNTczkc9d'?><x:xmpmeta xmlns:x='adobe:ns:meta/'><rdf:RDF xmlns:rdf='http://www.w3.org/1999/02/22-rdf-syntax-ns#'><rdf:Description rdf:about='' xmlns:pdfaid='http://www.aiim.org/pdfa/ns/id/'><pdfaid:part>1</pdfaid:part><pdfaid:conformance>b</pdfaid:conformance></rdf:Description></rdf:RDF></x:xmpmeta><?xpacket end='w'?>";
    let mut metadata = b"<< /Type /Metadata /Subtype /XML /Length ".to_vec();
    metadata.extend_from_slice(packet.len().to_string().as_bytes());
    metadata.extend_from_slice(b" >>\nstream\n");
    metadata.extend_from_slice(packet);
    metadata.extend_from_slice(b"\nendstream");
    let objects: [Vec<u8>; 8] = [
        b"<< /Type /Catalog /Pages 2 0 R /OutputIntents [5 0 R] /Metadata 7 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Resources << /Font << /F1 8 0 R >> >> >>".to_vec(),
        b"<< /Type /Font /Subtype /TrueType /BaseFont /F1 >>".to_vec(),
        b"<< /Type /OutputIntent /S /GTS_PDFA1 /DestOutputProfile 6 0 R >>".to_vec(),
        b"<< /N 3 /Length 3 >>\nstream\nICC\nendstream".to_vec(),
        metadata,
        b"<< /Type /Font /Subtype /TrueType /BaseFont /F1 >>".to_vec(),
    ];
    let mut out = b"%PDF-1.4\n%\xe2\xe3\xcf\xd3\n".to_vec();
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
