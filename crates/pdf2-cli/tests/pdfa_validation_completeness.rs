//! Tests for the PDF/A validation completeness clause groups: device colour
//! spaces, halftones, font dictionaries, PDF/A-3 embedded-file association and
//! optional-content Order completeness. Each group has a generated clean
//! control and a damaged fixture; the CLI is checked in text and JSON modes.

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

fn assert_clean(path: &Path, profile: &str, check_name: &str) {
    let output = check(path, profile, false);
    let text = stdout(&output);
    assert_eq!(output.status.code(), Some(0), "{text}");
    assert!(text.contains("no structural findings"), "{text}");
    assert!(!text.contains(check_name), "{text}");
    let json = stdout(&check(path, profile, true));
    assert!(json.contains("\"ok\":true"), "{json}");
    assert!(!json.contains(check_name), "{json}");
}

#[test]
fn device_colour_clean_fixture_has_no_findings() {
    assert_clean(
        &fixture("pdfa2b-clean-colour.pdf"),
        "pdfa-2b",
        "pdfa-device-colour",
    );
}

#[test]
fn device_colour_damaged_fixture_reports_the_clause_for_each_part() {
    let path = fixture("pdfa2b-damaged-colour.pdf");
    let output = check(&path, "pdfa-2b", false);
    assert_eq!(output.status.code(), Some(1), "{}", stdout(&output));
    let text = stdout(&output);
    assert!(text.contains("pdfa-device-colour (6.2.4.3)"), "{text}");
    assert!(text.contains("DeviceRGB"), "{text}");
    let json = stdout(&check(&path, "pdfa-2b", true));
    assert!(
        json.contains("\"check\":\"pdfa-device-colour\",\"clause\":\"6.2.4.3\""),
        "{json}"
    );
    let pdfa1 = stdout(&check(&path, "pdfa-1b", false));
    assert!(pdfa1.contains("pdfa-device-colour (6.2.3.3)"), "{pdfa1}");
    let pdfa4 = stdout(&check(&path, "pdfa-4", false));
    assert!(pdfa4.contains("pdfa-device-colour (6.2.4.3)"), "{pdfa4}");
}

fn stream(dict: &str, data: &[u8]) -> Vec<u8> {
    let mut out = format!("<< {dict} /Length {} >>\nstream\n", data.len()).into_bytes();
    out.extend_from_slice(data);
    out.extend_from_slice(b"\nendstream");
    out
}

fn build(header: &[u8], objects: &[Vec<u8>]) -> Vec<u8> {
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

fn xmp(part: &str, rev: bool) -> Vec<u8> {
    let mut packet = format!(
        "<?xpacket begin='' id='W5M0MpCehiHzreSzNTczkc9d'?><x:xmpmeta xmlns:x='adobe:ns:meta/'><rdf:RDF xmlns:rdf='http://www.w3.org/1999/02/22-rdf-syntax-ns#'><rdf:Description rdf:about='' xmlns:pdfaid='http://www.aiim.org/pdfa/ns/id/'><pdfaid:part>{part}</pdfaid:part>"
    );
    if rev {
        packet.push_str("<pdfaid:rev>2020</pdfaid:rev>");
    } else {
        packet.push_str("<pdfaid:conformance>b</pdfaid:conformance>");
    }
    packet.push_str("</rdf:Description></rdf:RDF></x:xmpmeta><?xpacket end='w'?>");
    stream("/Type /Metadata /Subtype /XML", packet.as_bytes())
}

fn temp_file(name: &str, bytes: &[u8]) -> (PathBuf, Temp) {
    let mut path = std::env::temp_dir();
    path.push(format!(
        "pdf2-pdfa-validation-{}-{name}",
        std::process::id()
    ));
    std::fs::write(&path, bytes).expect("write fixture");
    let guard = Temp(path.clone());
    (path, guard)
}

struct Temp(PathBuf);

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

#[test]
fn default_colour_space_and_pdfa4_blend_space_avoid_false_positives() {
    // PDF/A-2b: a CMYK output intent, but page resources set DefaultRGB, so
    // DeviceRGB is permitted.
    let profile = stream("/N 4 /Alternate /DeviceCMYK", b"ICC");
    let pdf = build(
        b"%PDF-1.7",
        &[
            b"<< /Type /Catalog /Pages 2 0 R /OutputIntents [5 0 R] /Metadata 7 0 R >>".to_vec(),
            b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 4 0 R /Resources << /ColorSpace << /DefaultRGB [/ICCBased 6 0 R] >> >> >>".to_vec(),
            stream("", b"1 0 0 rg"),
            b"<< /Type /OutputIntent /S /GTS_PDFA1 /DestOutputProfile 6 0 R >>".to_vec(),
            profile.clone(),
            xmp("2", false),
        ],
    );
    let (path, _guard) = temp_file("default-rgb.pdf", &pdf);
    let output = check(&path, "pdfa-2b", false);
    let text = stdout(&output);
    assert_eq!(output.status.code(), Some(0), "{text}");
    assert!(!text.contains("pdfa-device-colour"), "{text}");

    // PDF/A-4: a CMYK output intent, but the page transparency group blends in
    // CalRGB, so DeviceRGB inside the page is permitted.
    let pdf = build(
        b"%PDF-2.0",
        &[
            b"<< /Type /Catalog /Pages 2 0 R /OutputIntents [5 0 R] /Metadata 7 0 R >>".to_vec(),
            b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 4 0 R /Group << /S /Transparency /CS /CalRGB >> >>".to_vec(),
            stream("", b"1 0 0 rg"),
            b"<< /Type /OutputIntent /S /GTS_PDFA1 /DestOutputProfile 6 0 R >>".to_vec(),
            profile,
            xmp("4", true),
        ],
    );
    let (path, _guard) = temp_file("blend-rgb.pdf", &pdf);
    let output = check(&path, "pdfa-4", false);
    let text = stdout(&output);
    assert_eq!(output.status.code(), Some(0), "{text}");
    assert!(!text.contains("pdfa-device-colour"), "{text}");
}

#[test]
fn halftone_clean_and_damaged_fixtures_report_the_clause() {
    assert_clean(
        &fixture("pdfa2b-clean-halftone.pdf"),
        "pdfa-2b",
        "pdfa-halftone",
    );
    let path = fixture("pdfa2b-damaged-halftone.pdf");
    let output = check(&path, "pdfa-2b", false);
    assert_eq!(output.status.code(), Some(1), "{}", stdout(&output));
    let text = stdout(&output);
    for needle in [
        "pdfa-halftone (6.2.5)",
        "/HalftoneType 16",
        "/HalftoneName",
        "/TransferFunction",
    ] {
        assert!(text.contains(needle), "missing {needle} in: {text}");
    }
    let json = stdout(&check(&path, "pdfa-2b", true));
    assert!(
        json.contains("\"check\":\"pdfa-halftone\",\"clause\":\"6.2.5\""),
        "{json}"
    );
    let pdfa1 = stdout(&check(&path, "pdfa-1b", false));
    assert!(!pdfa1.contains("pdfa-halftone"), "{pdfa1}");
    let pdfa4 = stdout(&check(&path, "pdfa-4", false));
    assert!(pdfa4.contains("pdfa-halftone (6.2.5)"), "{pdfa4}");
}

#[test]
fn font_dict_clean_and_damaged_fixtures_report_each_structure_clause() {
    assert_clean(
        &fixture("pdfa2b-clean-font-dict.pdf"),
        "pdfa-2b",
        "pdfa-font-dict",
    );
    let path = fixture("pdfa2b-damaged-font-dict.pdf");
    let output = check(&path, "pdfa-2b", false);
    assert_eq!(output.status.code(), Some(1), "{}", stdout(&output));
    let text = stdout(&output);
    for needle in [
        "pdfa-font-dict (6.2.11.2)",
        "has /Type missing",
        "invalid or missing /Subtype",
        "no non-empty /BaseFont",
        "unsupported /Subtype /BogusCFF",
    ] {
        assert!(text.contains(needle), "missing {needle} in: {text}");
    }
    let json = stdout(&check(&path, "pdfa-2b", true));
    assert!(
        json.contains("\"check\":\"pdfa-font-dict\",\"clause\":\"6.2.11.2\""),
        "{json}"
    );
    let pdfa1 = stdout(&check(&path, "pdfa-1b", false));
    assert!(pdfa1.contains("pdfa-font-dict (6.3.2)"), "{pdfa1}");
    let pdfa4 = stdout(&check(&path, "pdfa-4", false));
    assert!(pdfa4.contains("pdfa-font-dict (6.2.10.2)"), "{pdfa4}");
}

#[test]
fn embedded_association_clean_and_damaged_pdfa3_fixtures() {
    assert_clean(
        &fixture("pdfa3b-clean-embedded-association.pdf"),
        "pdfa-3b",
        "pdfa-embedded-association",
    );
    let path = fixture("pdfa3b-damaged-embedded-association.pdf");
    let output = check(&path, "pdfa-3b", false);
    assert_eq!(output.status.code(), Some(1), "{}", stdout(&output));
    let text = stdout(&output);
    assert!(text.contains("pdfa-embedded-association (6.8)"), "{text}");
    assert!(
        text.contains("file specification object 8 carries /EF"),
        "{text}"
    );
    let json = stdout(&check(&path, "pdfa-3b", true));
    assert!(
        json.contains("\"check\":\"pdfa-embedded-association\",\"clause\":\"6.8\""),
        "{json}"
    );
    let pdfa2 = stdout(&check(&path, "pdfa-2b", false));
    assert!(!pdfa2.contains("pdfa-embedded-association"), "{pdfa2}");
    let pdfa4 = stdout(&check(&path, "pdfa-4", false));
    assert!(!pdfa4.contains("pdfa-embedded-association"), "{pdfa4}");
}

#[test]
fn optional_content_order_clean_and_damaged_fixtures() {
    assert_clean(
        &fixture("pdfa2b-clean-oc-order.pdf"),
        "pdfa-2b",
        "pdfa-oc-order",
    );
    let path = fixture("pdfa2b-damaged-oc-order.pdf");
    let output = check(&path, "pdfa-2b", false);
    assert_eq!(output.status.code(), Some(1), "{}", stdout(&output));
    let text = stdout(&output);
    assert!(text.contains("pdfa-oc-order (6.9)"), "{text}");
    assert!(text.contains("omits") && text.contains('9'), "{text}");
    let json = stdout(&check(&path, "pdfa-2b", true));
    assert!(
        json.contains("\"check\":\"pdfa-oc-order\",\"clause\":\"6.9\""),
        "{json}"
    );
    let pdfa1 = stdout(&check(&path, "pdfa-1b", false));
    assert!(!pdfa1.contains("pdfa-oc-order"), "{pdfa1}");
    let pdfa4 = stdout(&check(&path, "pdfa-4", false));
    assert!(pdfa4.contains("pdfa-oc-order (6.10)"), "{pdfa4}");
}
