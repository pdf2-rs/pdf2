use std::path::PathBuf;
use std::process::{Command, Output};

fn binary() -> Command {
    Command::new(env!("CARGO_BIN_EXE_pdf2"))
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn temp_file(name: &str, bytes: &[u8]) -> PathBuf {
    let mut path = std::env::temp_dir();
    path.push(format!("pdf2-extra-{}-{name}", std::process::id()));
    std::fs::write(&path, bytes).expect("write fixture");
    path
}

fn pdf(objects: &[&str]) -> Vec<u8> {
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n{body}\nendobj\n", index + 1).as_bytes());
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

fn sample() -> Vec<u8> {
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>",
    ])
}

#[test]
fn viewer_reports_print_fields_and_set_parses_them() {
    let file = temp_file(
        "viewer.pdf",
        &pdf(&[
            "<< /Type /Catalog /Pages 2 0 R /ViewerPreferences << /PrintPageRange [0 1 3 3] /NumCopies 2 /Enforce [/HideToolbar /NumCopies] >> >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>",
        ]),
    );
    let output = binary()
        .args(["viewer", file.to_str().expect("path"), "--json"])
        .output()
        .expect("spawn");
    assert!(output.status.success(), "{}", stdout(&output));
    let json = stdout(&output);
    assert!(json.contains("\"printPageRange\":[[0,1],[3,3]]"), "{json}");
    assert!(json.contains("\"numCopies\":2"), "{json}");
    assert!(
        json.contains("\"enforce\":[\"HideToolbar\",\"NumCopies\"]"),
        "{json}"
    );

    let prefs = temp_file(
        "prefs.json",
        br#"{"hideToolbar":true,"printPageRange":[[0,0]],"numCopies":4,"enforce":["HideToolbar"]}"#,
    );
    let out = temp_file("prefs-out.pdf", b"");
    let output = binary()
        .args([
            "set-viewer-preferences",
            file.to_str().expect("path"),
            "--preferences",
            prefs.to_str().expect("path"),
            "--out",
            out.to_str().expect("path"),
        ])
        .output()
        .expect("spawn");
    assert!(output.status.success(), "{}", stdout(&output));
    let output = binary()
        .args(["viewer", out.to_str().expect("path"), "--json"])
        .output()
        .expect("spawn");
    assert!(output.status.success());
    let json = stdout(&output);
    assert!(json.contains("\"printPageRange\":[[0,0]]"), "{json}");
    assert!(json.contains("\"numCopies\":4"), "{json}");
}

#[test]
fn mark_info_commands_read_set_and_clear() {
    let file = temp_file("mark.pdf", &sample());
    let out = temp_file("mark-out.pdf", b"");
    let output = binary()
        .args([
            "set-mark-info",
            file.to_str().expect("path"),
            "--marked",
            "true",
            "--suspects",
            "true",
            "--out",
            out.to_str().expect("path"),
        ])
        .output()
        .expect("spawn");
    assert!(output.status.success(), "{}", stdout(&output));
    let output = binary()
        .args(["mark-info", out.to_str().expect("path"), "--json"])
        .output()
        .expect("spawn");
    assert!(output.status.success());
    let json = stdout(&output);
    assert!(
        json.contains("\"marked\":true") && json.contains("\"suspects\":true"),
        "{json}"
    );

    let cleared = temp_file("mark-cleared.pdf", b"");
    let output = binary()
        .args([
            "clear-mark-info",
            out.to_str().expect("path"),
            "--out",
            cleared.to_str().expect("path"),
        ])
        .output()
        .expect("spawn");
    assert!(output.status.success(), "{}", stdout(&output));
    let output = binary()
        .args(["mark-info", cleared.to_str().expect("path")])
        .output()
        .expect("spawn");
    assert!(output.status.success());
    assert!(stdout(&output).contains("none"));
}

#[test]
fn page_metadata_set_read_clear_round_trip() {
    let file = temp_file("meta.pdf", &sample());
    let xmp = temp_file("page.xmp", b"<?xpacket begin=\"\"?><page-xmp/>");
    let out = temp_file("meta-out.pdf", b"");
    let output = binary()
        .args([
            "set-page-metadata",
            file.to_str().expect("path"),
            "--page",
            "1",
            xmp.to_str().expect("path"),
            "--out",
            out.to_str().expect("path"),
        ])
        .output()
        .expect("spawn");
    assert!(output.status.success(), "{}", stdout(&output));
    let extracted = temp_file("meta-out.xmp", b"");
    let output = binary()
        .args([
            "page-metadata",
            out.to_str().expect("path"),
            "--page",
            "1",
            "--out",
            extracted.to_str().expect("path"),
        ])
        .output()
        .expect("spawn");
    assert!(output.status.success(), "{}", stdout(&output));
    assert_eq!(
        std::fs::read(&extracted).expect("read"),
        b"<?xpacket begin=\"\"?><page-xmp/>"
    );
    let output = binary()
        .args([
            "page-metadata",
            out.to_str().expect("path"),
            "--page",
            "2",
            "--json",
        ])
        .output()
        .expect("spawn");
    assert!(output.status.success());
    assert!(stdout(&output).contains("\"hasPageMetadata\":false"));

    let cleared = temp_file("meta-cleared.pdf", b"");
    let output = binary()
        .args([
            "clear-page-metadata",
            out.to_str().expect("path"),
            "--page",
            "1",
            "--out",
            cleared.to_str().expect("path"),
        ])
        .output()
        .expect("spawn");
    assert!(output.status.success(), "{}", stdout(&output));
    let output = binary()
        .args([
            "page-metadata",
            cleared.to_str().expect("path"),
            "--page",
            "1",
        ])
        .output()
        .expect("spawn");
    assert!(output.status.success());
    assert!(stdout(&output).contains("none"));
}

#[test]
fn page_label_ranges_reports_structured_rules() {
    let file = temp_file(
        "labels.pdf",
        &pdf(&[
            "<< /Type /Catalog /Pages 2 0 R /PageLabels << /Nums [0 << /S /D /P (p-) /St 2 >>] >> >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>",
        ]),
    );
    let output = binary()
        .args(["page-label-ranges", file.to_str().expect("path"), "--json"])
        .output()
        .expect("spawn");
    assert!(output.status.success(), "{}", stdout(&output));
    let json = stdout(&output);
    assert!(
        json.contains("\"start\":0")
            && json.contains("\"style\":\"D\"")
            && json.contains("\"prefix\":\"p-\"")
            && json.contains("\"first\":2"),
        "{json}"
    );
}

#[test]
fn page_metadata_fields_prints_structured_fields() {
    let file = temp_file("meta-fields.pdf", &sample());
    let xmp = temp_file(
        "page-fields.xmp",
        concat!(
            "<x:xmpmeta xmlns:x='adobe:ns:meta/'><rdf:RDF xmlns:rdf='http://www.w3.org/1999/02/22-rdf-syntax-ns#'>",
            "<rdf:Description xmlns:dc='http://purl.org/dc/elements/1.1/' xmlns:pdf='http://ns.adobe.com/pdf/1.3/'>",
            "<dc:title><rdf:Alt><rdf:li xml:lang='x-default'>CLI Page Title</rdf:li></rdf:Alt></dc:title>",
            "<dc:creator><rdf:Seq><rdf:li>Ada</rdf:li></rdf:Seq></dc:creator>",
            "<pdf:Producer>pdf2</pdf:Producer>",
            "<dc:subject><rdf:Bag><rdf:li>tag</rdf:li></rdf:Bag></dc:subject>",
            "</rdf:Description></rdf:RDF></x:xmpmeta>"
        )
        .as_bytes(),
    );
    let out = temp_file("meta-fields-out.pdf", b"");
    let output = binary()
        .args([
            "set-page-metadata",
            file.to_str().expect("path"),
            "--page",
            "1",
            xmp.to_str().expect("path"),
            "--out",
            out.to_str().expect("path"),
        ])
        .output()
        .expect("spawn");
    assert!(output.status.success(), "{}", stdout(&output));

    let output = binary()
        .args([
            "page-metadata",
            out.to_str().expect("path"),
            "--page",
            "1",
            "--fields",
            "--json",
        ])
        .output()
        .expect("spawn");
    assert!(output.status.success(), "{}", stdout(&output));
    let json = stdout(&output);
    assert!(json.contains("\"fields\":{"), "{json}");
    assert!(json.contains("\"title\":\"CLI Page Title\""), "{json}");
    assert!(json.contains("\"creator\":\"Ada\""), "{json}");
    assert!(json.contains("\"producer\":\"pdf2\""), "{json}");
    assert!(json.contains("\"keywords\":[\"tag\"]"), "{json}");

    let output = binary()
        .args([
            "page-metadata",
            out.to_str().expect("path"),
            "--page",
            "2",
            "--fields",
            "--json",
        ])
        .output()
        .expect("spawn");
    assert!(output.status.success(), "{}", stdout(&output));
    assert!(stdout(&output).contains("\"fields\":null"));

    let output = binary()
        .args([
            "page-metadata",
            out.to_str().expect("path"),
            "--page",
            "1",
            "--fields",
        ])
        .output()
        .expect("spawn");
    assert!(output.status.success(), "{}", stdout(&output));
    assert!(stdout(&output).contains("title: CLI Page Title"));

    let output = binary()
        .args([
            "page-metadata",
            out.to_str().expect("path"),
            "--page",
            "1",
            "--fields",
            "--out",
            out.to_str().expect("path"),
        ])
        .output()
        .expect("spawn");
    assert!(!output.status.success());
}
