//! Tests for the PDF/A clauses added beside the shared profile checks:
//! PDF/A-4 font embedding, output-intent profile `/N` and payload sanity,
//! PDF/A-1b `/Info`–XMP synchronization and the PDF/A-1b embedded-file ban.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn binary() -> Command {
    Command::new(env!("CARGO_BIN_EXE_pdf2"))
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

struct Temp(PathBuf);

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn temp_file(name: &str, bytes: &[u8]) -> (PathBuf, Temp) {
    let mut path = std::env::temp_dir();
    path.push(format!("pdf2-pdfa-clause-{}-{name}", std::process::id()));
    std::fs::write(&path, bytes).expect("write fixture");
    let guard = Temp(path.clone());
    (path, guard)
}

fn case(path: &Path) -> String {
    path.to_str().expect("utf-8 path").to_owned()
}

fn stream(dict: &str, data: &[u8]) -> Vec<u8> {
    let mut out = format!("<< {dict} /Length {} >>\nstream\n", data.len()).into_bytes();
    out.extend_from_slice(data);
    out.extend_from_slice(b"\nendstream");
    out
}

fn xmp(part: &str, body: &str) -> Vec<u8> {
    let packet = format!(
        "<?xmp?><x:xmpmeta xmlns:x='adobe:ns:meta/'><rdf:RDF xmlns:rdf='http://www.w3.org/1999/02/22-rdf-syntax-ns#'><rdf:Description rdf:about='' xmlns:pdfaid='http://www.aiim.org/pdfa/ns/id/' xmlns:dc='http://purl.org/dc/elements/1.1/' xmlns:xmp='http://ns.adobe.com/xap/1.0/' xmlns:pdf='http://ns.adobe.com/pdf/1.3/'><pdfaid:part>{part}</pdfaid:part><pdfaid:conformance>b</pdfaid:conformance>{body}</rdf:Description></rdf:RDF></x:xmpmeta>"
    );
    stream("/Type /Metadata /Subtype /XML", packet.as_bytes())
}

fn build(header: &[u8], objects: &[Vec<u8>], trailer_extra: &str) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(header);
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
    out.extend_from_slice(format!("xref\n0 {count}\n").as_bytes());
    out.extend_from_slice(b"0000000000 65535 f \n");
    for offset in offsets {
        out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(
        format!(
            "trailer\n<< /Size {count} /Root 1 0 R /ID [<00112233445566778899AABBCCDDEEFF><00112233445566778899AABBCCDDEEFF>] {trailer_extra} >>\nstartxref\n{xref}\n%%EOF\n"
        )
        .as_bytes(),
    );
    out
}

const PROFILE: &[u8] = b"<< /N 3 /Alternate /DeviceRGB /Length 3 >>\nstream\nICC\nendstream";

fn pdfa4_with_font(embedded: bool) -> Vec<u8> {
    let descriptor: Vec<u8> = if embedded {
        b"<< /Type /FontDescriptor /FontName /F1 /FontFile2 7 0 R >>".to_vec()
    } else {
        b"<< /Type /FontDescriptor /FontName /F1 >>".to_vec()
    };
    let mut objects = vec![
        b"<< /Type /Catalog /Pages 2 0 R /Metadata 5 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Resources << /Font << /F1 4 0 R >> >> >>".to_vec(),
        b"<< /Type /Font /Subtype /TrueType /BaseFont /F1 /FirstChar 65 /LastChar 65 /Widths [500] /FontDescriptor 6 0 R >>".to_vec(),
        xmp("4", ""),
        descriptor,
    ];
    if embedded {
        objects.push(stream("", b"0000"));
    }
    build(b"%PDF-2.0", &objects, "")
}

#[test]
fn pdfa4_unembedded_font_trips_the_font_embedding_clause() {
    let pdf = pdfa4_with_font(false);
    let (path, _guard) = temp_file("a4-unembedded.pdf", &pdf);
    let output = binary()
        .args(["check", &case(&path), "--profile", "pdfa-4"])
        .output()
        .expect("spawn");
    let text = stdout(&output);
    assert!(
        text.contains("pdfa-font") && text.contains("6.2.10.4.1"),
        "unembedded PDF/A-4 font trips 6.2.10.4.1: {text}"
    );
}

#[test]
fn pdfa4_embedded_font_does_not_trip_the_font_clause() {
    let pdf = pdfa4_with_font(true);
    let (path, _guard) = temp_file("a4-embedded.pdf", &pdf);
    let output = binary()
        .args(["check", &case(&path), "--profile", "pdfa-4"])
        .output()
        .expect("spawn");
    let text = stdout(&output);
    assert!(
        !text.contains("pdfa-font"),
        "embedded PDF/A-4 font does not trip 6.2.10.4.1: {text}"
    );
}

fn pdfa2b_with_profile(profile: Vec<u8>) -> Vec<u8> {
    let objects = vec![
        b"<< /Type /Catalog /Pages 2 0 R /OutputIntents [4 0 R] /Metadata 6 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>".to_vec(),
        b"<< /Type /OutputIntent /S /GTS_PDFX /DestOutputProfile 5 0 R >>".to_vec(),
        profile,
        xmp("2", ""),
    ];
    build(b"%PDF-1.7", &objects, "")
}

#[test]
fn output_intent_profile_n_and_bytes_are_checked() {
    let control = pdfa2b_with_profile(PROFILE.to_vec());
    let (path, _guard) = temp_file("oi-control.pdf", &control);
    let output = binary()
        .args(["check", &case(&path), "--profile", "pdfa-2b"])
        .output()
        .expect("spawn");
    let text = stdout(&output);
    assert!(
        !text.contains("pdfa-output-intent-profile"),
        "a valid /N 3 non-empty profile passes: {text}"
    );

    let empty = pdfa2b_with_profile(
        b"<< /N 3 /Alternate /DeviceRGB /Length 0 >>\nstream\n\nendstream".to_vec(),
    );
    let (path, _guard) = temp_file("oi-empty.pdf", &empty);
    let output = binary()
        .args(["check", &case(&path), "--profile", "pdfa-2b"])
        .output()
        .expect("spawn");
    let text = stdout(&output);
    assert!(
        text.contains("pdfa-output-intent-profile") && text.contains("6.2.3"),
        "an empty profile stream trips the clause: {text}"
    );

    let wrong_n = pdfa2b_with_profile(
        b"<< /N 2 /Alternate /DeviceRGB /Length 3 >>\nstream\nICC\nendstream".to_vec(),
    );
    let (path, _guard) = temp_file("oi-wrong-n.pdf", &wrong_n);
    let output = binary()
        .args(["check", &case(&path), "--profile", "pdfa-2b"])
        .output()
        .expect("spawn");
    let text = stdout(&output);
    assert!(
        text.contains("pdfa-output-intent-profile") && text.contains("/N"),
        "a wrong /N trips the clause: {text}"
    );

    let missing = pdfa2b_with_profile(b"null".to_vec());
    let (path, _guard) = temp_file("oi-missing.pdf", &missing);
    let output = binary()
        .args(["check", &case(&path), "--profile", "pdfa-2b"])
        .output()
        .expect("spawn");
    let text = stdout(&output);
    assert!(
        text.contains("pdfa-output-intent-profile"),
        "a /DestOutputProfile that is not a stream trips the clause: {text}"
    );
}

fn pdfa1b_with_info(info: Option<&[u8]>, xmp_body: &str) -> Vec<u8> {
    let mut objects = vec![
        b"<< /Type /Catalog /Pages 2 0 R /OutputIntents [4 0 R] /Metadata 6 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>".to_vec(),
        b"<< /Type /OutputIntent /S /GTS_PDFA1 /DestOutputProfile 5 0 R >>".to_vec(),
        PROFILE.to_vec(),
        xmp("1", xmp_body),
    ];
    if let Some(info) = info {
        objects.push(info.to_vec());
        build(b"%PDF-1.4", &objects, "/Info 7 0 R")
    } else {
        build(b"%PDF-1.4", &objects, "")
    }
}

#[test]
fn pdfa1b_info_and_xmp_mismatch_trips_the_sync_clause() {
    let xmp_body =
        "<dc:title><rdf:Alt><rdf:li xml:lang='x-default'>XMP title</rdf:li></rdf:Alt></dc:title>";
    let pdf = pdfa1b_with_info(Some(b"<< /Title (Info title) >>"), xmp_body);
    let (path, _guard) = temp_file("a1b-info-mismatch.pdf", &pdf);
    let output = binary()
        .args(["check", &case(&path), "--profile", "pdfa-1b"])
        .output()
        .expect("spawn");
    let text = stdout(&output);
    assert!(
        text.contains("pdfa-info-sync") && text.contains("6.7.3"),
        "differing Info and XMP titles trip 6.7.3: {text}"
    );
}

#[test]
fn pdfa1b_matching_info_and_xmp_and_absent_info_do_not_trip() {
    let xmp_body = "<dc:title><rdf:Alt><rdf:li xml:lang='x-default'>Same</rdf:li></rdf:Alt></dc:title><dc:creator><rdf:Seq><rdf:li>Ada</rdf:li></rdf:Seq></dc:creator><pdf:Keywords>keys</pdf:Keywords><xmp:CreatorTool>Tool</xmp:CreatorTool><xmp:CreateDate>2020-01-01T00:00:00Z</xmp:CreateDate>";
    let pdf = pdfa1b_with_info(
        Some(b"<< /Title (Same) /Author (Ada) /Keywords (keys) /Creator (Tool) /CreationDate (D:20200101000000Z) >>"),
        xmp_body,
    );
    let (path, _guard) = temp_file("a1b-info-match.pdf", &pdf);
    let output = binary()
        .args(["check", &case(&path), "--profile", "pdfa-1b"])
        .output()
        .expect("spawn");
    let text = stdout(&output);
    assert!(
        !text.contains("pdfa-info-sync"),
        "equivalent Info and XMP fields do not trip: {text}"
    );

    let absent = pdfa1b_with_info(
        None,
        "<dc:title><rdf:Alt><rdf:li>Anything</rdf:li></rdf:Alt></dc:title>",
    );
    let (path, _guard) = temp_file("a1b-no-info.pdf", &absent);
    let output = binary()
        .args(["check", &case(&path), "--profile", "pdfa-1b"])
        .output()
        .expect("spawn");
    let text = stdout(&output);
    assert!(
        !text.contains("pdfa-info-sync"),
        "absent /Info does not trip the sync clause: {text}"
    );
}

fn pdfa_with_embedded_file(part: &str) -> Vec<u8> {
    let objects = vec![
        b"<< /Type /Catalog /Pages 2 0 R /Names << /EmbeddedFiles << /Names [(a) 4 0 R] >> >> /OutputIntents [5 0 R] /Metadata 7 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>".to_vec(),
        b"<< /Type /Filespec /F (a) /UF (a) /AFRelationship /Data /EF << /F 8 0 R >> >>".to_vec(),
        b"<< /Type /OutputIntent /S /GTS_PDFA1 /DestOutputProfile 6 0 R >>".to_vec(),
        PROFILE.to_vec(),
        xmp(part, ""),
        b"<< /Type /EmbeddedFile /Subtype /text#2Fplain /Length 1 >>\nstream\nx\nendstream".to_vec(),
    ];
    let header: &[u8] = if part == "1" {
        b"%PDF-1.4"
    } else {
        b"%PDF-1.7"
    };
    build(header, &objects, "")
}

#[test]
fn pdfa1b_forbids_embedded_files_while_pdfa3b_allows_them() {
    let pdf = pdfa_with_embedded_file("1");
    let (path, _guard) = temp_file("a1b-embedded.pdf", &pdf);
    let output = binary()
        .args(["check", &case(&path), "--profile", "pdfa-1b"])
        .output()
        .expect("spawn");
    let text = stdout(&output);
    assert!(
        text.contains("pdfa-embedded-files") && text.contains("6.1.11"),
        "PDF/A-1b forbids embedded files: {text} stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let pdf = pdfa_with_embedded_file("3");
    let (path, _guard) = temp_file("a3b-embedded.pdf", &pdf);
    let output = binary()
        .args(["check", &case(&path), "--profile", "pdfa-3b"])
        .output()
        .expect("spawn");
    let text = stdout(&output);
    assert!(
        !text.contains("pdfa-embedded-files"),
        "PDF/A-3b allows embedded files: {text}"
    );
}

/// A one-page PDF/A-4 file whose catalog carries `/Version version` when
/// `version` is given; everything else is conforming.
fn pdfa4_with_catalog_version(version: Option<&[u8]>) -> Vec<u8> {
    let mut catalog = b"<< /Type /Catalog /Pages 2 0 R /Metadata 4 0 R".to_vec();
    if let Some(version) = version {
        catalog.extend_from_slice(b" /Version ");
        catalog.extend_from_slice(version);
    }
    catalog.extend_from_slice(b" >>");
    let packet = b"<x:xmpmeta xmlns:x='adobe:ns:meta/'><rdf:RDF xmlns:rdf='http://www.w3.org/1999/02/22-rdf-syntax-ns#'><rdf:Description rdf:about='' xmlns:pdfaid='http://www.aiim.org/pdfa/ns/id/'><pdfaid:part>4</pdfaid:part><pdfaid:rev>2020</pdfaid:rev></rdf:Description></rdf:RDF></x:xmpmeta>";
    let objects = vec![
        catalog,
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>".to_vec(),
        stream("/Type /Metadata /Subtype /XML", packet),
    ];
    build(b"%PDF-2.0", &objects, "")
}

#[test]
fn pdfa4_catalog_version_reads_the_name_object() {
    // §6.1.12-1: the catalog `/Version` is a PDF name (`/2.0`). A `/1.7`
    // override selects PDF 1.7 semantics, so it must trip the clause; the
    // validator read only the string form before.
    for (version, trips) in [
        (&b"/1.7"[..], true),
        (&b"/2.0"[..], false),
        (&b"/2.1"[..], false),
        (&b"/2.x"[..], true),
        (&b"(2.0)"[..], false),
        (&b"(1.7)"[..], true),
    ] {
        let pdf = pdfa4_with_catalog_version(Some(version));
        let (path, _guard) = temp_file("a4-catalog-version.pdf", &pdf);
        let output = binary()
            .args(["check", &case(&path), "--profile", "pdfa-4"])
            .output()
            .expect("spawn");
        let text = stdout(&output);
        assert_eq!(
            text.contains("pdfa4-catalog-version"),
            trips,
            "/Version {} trips={trips}: {text}",
            String::from_utf8_lossy(version)
        );
    }
}

#[test]
fn pdfa1b_info_and_xmp_dates_compare_instants_across_timezones() {
    // §6.7.3: /Info CreationDate and xmp:CreateDate name the same instant.
    // `2020-01-01T00:00:00+01:00` and `2019-12-31T23:00:00Z` are the same
    // moment, but their local fields differ; comparing local fields first
    // reported a false pdfa-info-sync finding.
    let matching = "<xmp:CreateDate>2019-12-31T23:00:00Z</xmp:CreateDate>";
    let pdf = pdfa1b_with_info(
        Some(b"<< /CreationDate (D:20200101000000+01'00') >>"),
        matching,
    );
    let (path, _guard) = temp_file("a1b-date-zones-match.pdf", &pdf);
    let output = binary()
        .args(["check", &case(&path), "--profile", "pdfa-1b"])
        .output()
        .expect("spawn");
    let text = stdout(&output);
    assert!(
        !text.contains("pdfa-info-sync"),
        "same instant in different zones must not trip the sync clause: {text}"
    );

    // The same local fields in different zones are different instants.
    let mismatching = "<xmp:CreateDate>2020-01-01T00:00:00Z</xmp:CreateDate>";
    let pdf = pdfa1b_with_info(
        Some(b"<< /CreationDate (D:20200101000000+01'00') >>"),
        mismatching,
    );
    let (path, _guard) = temp_file("a1b-date-zones-differ.pdf", &pdf);
    let output = binary()
        .args(["check", &case(&path), "--profile", "pdfa-1b"])
        .output()
        .expect("spawn");
    let text = stdout(&output);
    assert!(
        text.contains("pdfa-info-sync"),
        "different instants with matching local fields must trip the sync clause: {text}"
    );
}
