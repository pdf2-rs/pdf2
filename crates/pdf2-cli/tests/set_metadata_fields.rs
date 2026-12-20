use std::path::PathBuf;
use std::process::Command;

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

fn temp_path(suffix: &str) -> Temp {
    let mut path = std::env::temp_dir();
    path.push(format!(
        "pdf2-cli-set-metadata-fields-{}-{suffix}",
        std::process::id()
    ));
    Temp(path)
}

#[test]
fn set_metadata_fields_writes_and_round_trips_escaped_fields() {
    let out = temp_path("roundtrip.pdf");
    let output = binary()
        .args([
            "set-metadata-fields",
            fixture("text.pdf").to_str().expect("utf-8"),
            "--title",
            "A & B <title>",
            "--creator",
            "Ada",
            "--description",
            "Desc \"quoted\"",
            "--producer",
            "pdf2-cli",
            "--create-date",
            "2026-12-15T10:00:00Z",
            "--modify-date",
            "2026-12-16T11:30:00Z",
            "--out",
            out.0.to_str().expect("utf-8"),
            "--json",
        ])
        .output()
        .expect("spawn pdf2");
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("\"title\":\"A & B <title>\""), "{stdout}");
    let saved = std::fs::read(&out.0).expect("read output");
    let document = pdf2::Document::open(&saved[..]).expect("reopen");
    let fields = document
        .metadata_fields()
        .expect("fields")
        .expect("xmp present");
    assert_eq!(fields.title.as_deref(), Some("A & B <title>"));
    assert_eq!(fields.creator.as_deref(), Some("Ada"));
    assert_eq!(fields.description.as_deref(), Some("Desc \"quoted\""));
    assert_eq!(fields.producer.as_deref(), Some("pdf2-cli"));
    assert_eq!(
        fields.creation_date.as_deref(),
        Some("2026-12-15T10:00:00Z")
    );
    assert_eq!(
        fields.modification_date.as_deref(),
        Some("2026-12-16T11:30:00Z")
    );
}

#[test]
fn set_metadata_fields_merges_an_existing_packet_and_keeps_pdfa_identification() {
    let seeded = temp_path("seeded.pdf");
    let xmp = temp_path("seed.xmp");
    std::fs::write(
        &xmp.0,
        "<x:xmpmeta xmlns:x='adobe:ns:meta/'><rdf:RDF xmlns:rdf='http://www.w3.org/1999/02/22-rdf-syntax-ns#'><rdf:Description rdf:about='' xmlns:xml='x' xmlns:pdfaid='http://www.aiim.org/pdfa/ns/id/' pdfaid:part='2' pdfaid:conformance='b' xmlns:pdf='http://ns.adobe.com/pdf/1.3/'><pdf:Producer>old</pdf:Producer></rdf:Description></rdf:RDF></x:xmpmeta>",
    )
    .expect("write xmp");
    let output = binary()
        .args([
            "set-metadata",
            fixture("text.pdf").to_str().expect("utf-8"),
            xmp.0.to_str().expect("utf-8"),
            "--out",
            seeded.0.to_str().expect("utf-8"),
        ])
        .output()
        .expect("spawn pdf2");
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let out = temp_path("merged.pdf");
    let output = binary()
        .args([
            "set-metadata-fields",
            seeded.0.to_str().expect("utf-8"),
            "--title",
            "Updated",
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
    let fields = document
        .metadata_fields()
        .expect("fields")
        .expect("xmp present");
    assert_eq!(fields.title.as_deref(), Some("Updated"));
    assert_eq!(fields.producer.as_deref(), Some("old"));
    let raw = String::from_utf8(document.metadata().expect("raw").expect("packet")).expect("utf8");
    assert!(raw.contains("<pdfaid:part>2</pdfaid:part>"), "{raw}");
    assert!(
        raw.contains("<pdfaid:conformance>b</pdfaid:conformance>"),
        "{raw}"
    );
}
