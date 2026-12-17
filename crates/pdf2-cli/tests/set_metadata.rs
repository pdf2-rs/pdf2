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

const XMP: &str = "<x:xmpmeta xmlns:x='adobe:ns:meta/'><rdf:RDF xmlns:rdf='http://www.w3.org/1999/02/22-rdf-syntax-ns#'><rdf:Description xmlns:dc='http://purl.org/dc/elements/1.1/' xmlns:pdf='http://ns.adobe.com/pdf/1.3/'><dc:title><rdf:Alt><rdf:li xml:lang='x-default'>CLI title</rdf:li></rdf:Alt></dc:title><pdf:Producer>pdf2-cli</pdf:Producer></rdf:Description></rdf:RDF></x:xmpmeta>";

struct Temp(PathBuf);

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn temp_path(suffix: &str) -> Temp {
    let mut path = std::env::temp_dir();
    path.push(format!(
        "pdf2-cli-set-metadata-{}-{}-{suffix}",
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
    Temp(path)
}

#[test]
fn set_metadata_embeds_the_xmp_packet() {
    let xmp = temp_path("xmp");
    std::fs::write(&xmp.0, XMP).expect("write xmp");
    let out = temp_path("pdf");
    let output = binary()
        .args([
            "set-metadata",
            fixture("text.pdf").to_str().expect("utf-8"),
            xmp.0.to_str().expect("utf-8"),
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
    assert_eq!(fields.title.as_deref(), Some("CLI title"));
    assert_eq!(fields.producer.as_deref(), Some("pdf2-cli"));
    assert_eq!(
        document.metadata().expect("raw").as_deref(),
        Some(XMP.as_bytes())
    );
}
