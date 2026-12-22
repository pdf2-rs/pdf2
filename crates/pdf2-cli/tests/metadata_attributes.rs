//! Regression test for XMP attribute parsing: `xdc:title` must not satisfy
//! `dc:title`, whitespace around `=` is legal XML, and attribute-looking text
//! inside an element body must not be read as an attribute.

use std::process::Command;

fn binary() -> Command {
    Command::new(env!("CARGO_BIN_EXE_pdf2"))
}

fn metadata_pdf() -> Vec<u8> {
    let packet = b"<?xpacket begin='' id='W5M0MpCehiHzreSzNTczkc9d'?>\
<x:xmpmeta xmlns:x='adobe:ns:meta/'><rdf:RDF xmlns:rdf='http://www.w3.org/1999/02/22-rdf-syntax-ns#'>\
<rdf:Description rdf:about='' xmlns:dc='http://purl.org/dc/elements/1.1/' \
xmlns:xdc='urn:test' xmlns:xmp='http://ns.adobe.com/xap/1.0/' \
xdc:title='Wrong' dc:title = 'Right' xmp:CreateDate = '2020-01-01T00:00:00Z'>\
<dc:creator>pdfaid:part='9'</dc:creator></rdf:Description></rdf:RDF></x:xmpmeta><?xpacket end='w'?>";
    let mut metadata = b"<< /Type /Metadata /Subtype /XML /Length ".to_vec();
    metadata.extend_from_slice(packet.len().to_string().as_bytes());
    metadata.extend_from_slice(b" >>\nstream\n");
    metadata.extend_from_slice(packet);
    metadata.extend_from_slice(b"\nendstream");
    let objects: [Vec<u8>; 4] = [
        b"<< /Type /Catalog /Pages 2 0 R /Metadata 4 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>".to_vec(),
        metadata,
    ];
    let mut out = b"%PDF-2.0\n".to_vec();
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
        format!("trailer\n<< /Size {count} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n").as_bytes(),
    );
    out
}

#[test]
fn metadata_attributes_require_exact_names_and_allow_whitespace() {
    let mut path = std::env::temp_dir();
    path.push(format!(
        "pdf2-cli-metadata-attrs-{}.pdf",
        std::process::id()
    ));
    std::fs::write(&path, metadata_pdf()).expect("write fixture");
    let output = binary()
        .args(["info", path.to_str().expect("utf-8 path"), "--json"])
        .output()
        .expect("spawn pdf2");
    let _ = std::fs::remove_file(&path);
    assert!(output.status.success());
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.contains("\"title\":\"Right\""), "{text}");
    assert!(
        text.contains("\"creationDate\":\"2020-01-01T00:00:00Z\""),
        "{text}"
    );
    assert!(!text.contains("Wrong"), "{text}");
}
