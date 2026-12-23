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
    path.push(format!("pdf2-wave9-{}-{name}", std::process::id()));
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

#[test]
fn set_field_metadata_round_trips_reads_and_refuses_unknown_field() {
    let file = temp_file(
        "form.pdf",
        &pdf(&[
            "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R] >> >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R] >>",
            "<< /Type /Annot /Subtype /Widget /FT /Tx /T (Name) /Rect [10 10 80 30] >>",
        ]),
    );
    let out = temp_file("form-out.pdf", b"");
    let output = binary()
        .args([
            "set-field-metadata",
            file.to_str().expect("path"),
            "Name",
            "--tooltip",
            "Your name",
            "--mapping-name",
            "name_map",
            "--rich-text",
            "rich",
            "--default-style",
            "Helvetica 11",
            "--out",
            out.to_str().expect("path"),
        ])
        .output()
        .expect("spawn");
    assert!(output.status.success(), "{}", stdout(&output));
    let document = pdf2::Document::open(std::fs::read(&out).expect("read")).expect("opens");
    let metadata = &document.form_field_metadata().expect("metadata")[0];
    assert_eq!(metadata.tooltip.as_deref(), Some("Your name"));
    assert_eq!(metadata.mapping_name.as_deref(), Some("name_map"));
    assert_eq!(metadata.rich_text_value.as_deref(), Some("rich"));
    assert_eq!(metadata.default_style.as_deref(), Some("Helvetica 11"));

    let cleared = temp_file("form-cleared.pdf", b"");
    let output = binary()
        .args([
            "set-field-metadata",
            out.to_str().expect("path"),
            "Name",
            "--clear-tooltip",
            "--out",
            cleared.to_str().expect("path"),
        ])
        .output()
        .expect("spawn");
    assert!(output.status.success(), "{}", stdout(&output));
    let document = pdf2::Document::open(std::fs::read(&cleared).expect("read")).expect("opens");
    assert_eq!(
        document.form_field_metadata().expect("metadata")[0].tooltip,
        None
    );

    let bad = temp_file("form-bad.pdf", b"");
    let output = binary()
        .args([
            "set-field-metadata",
            file.to_str().expect("path"),
            "Missing",
            "--tooltip",
            "x",
            "--out",
            bad.to_str().expect("path"),
        ])
        .output()
        .expect("spawn");
    assert!(!output.status.success());
}

#[test]
fn transition_effect_and_page_group_round_trip() {
    let file = temp_file(
        "page.pdf",
        &pdf(&[
            "<< /Type /Catalog /Pages 2 0 R /Collection << /View /D >> >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Trans << /S /Split /D 2 >> >>",
        ]),
    );
    let out = temp_file("page-out.pdf", b"");
    let output = binary()
        .args([
            "set-transition-effect",
            file.to_str().expect("path"),
            "--page",
            "1",
            "--dimension",
            "V",
            "--motion",
            "O",
            "--direction",
            "90",
            "--out",
            out.to_str().expect("path"),
        ])
        .output()
        .expect("spawn");
    assert!(output.status.success(), "{}", stdout(&output));
    let out2 = temp_file("page-out2.pdf", b"");
    let output = binary()
        .args([
            "set-page-group",
            out.to_str().expect("path"),
            "--page",
            "1",
            "--color-space",
            "DeviceRGB",
            "--isolated",
            "--out",
            out2.to_str().expect("path"),
        ])
        .output()
        .expect("spawn");
    assert!(output.status.success(), "{}", stdout(&output));
    let document = pdf2::Document::open(std::fs::read(&out2).expect("read")).expect("opens");
    let transition = document
        .page_transition(0)
        .expect("reads")
        .expect("present");
    assert_eq!(transition.dimension.as_deref(), Some("V"));
    assert_eq!(transition.motion.as_deref(), Some("O"));
    assert_eq!(transition.direction.as_deref(), Some("90"));
    assert_eq!(
        document.page_group(0).expect("reads"),
        Some(pdf2::PageGroup {
            color_space: Some("DeviceRGB".into()),
            isolated: true,
            knockout: false,
        })
    );

    let output = binary()
        .args([
            "page-group",
            out2.to_str().expect("path"),
            "--page",
            "1",
            "--json",
        ])
        .output()
        .expect("spawn");
    assert!(output.status.success());
    let json = stdout(&output);
    assert!(json.contains("\"colorSpace\":\"DeviceRGB\""), "{json}");
    assert!(json.contains("\"isolated\":true"), "{json}");

    let cleared = temp_file("page-cleared.pdf", b"");
    let output = binary()
        .args([
            "clear-page-group",
            out2.to_str().expect("path"),
            "--page",
            "1",
            "--out",
            cleared.to_str().expect("path"),
        ])
        .output()
        .expect("spawn");
    assert!(output.status.success(), "{}", stdout(&output));
    let document = pdf2::Document::open(std::fs::read(&cleared).expect("read")).expect("opens");
    assert_eq!(document.page_group(0).expect("reads"), None);

    let refusal = temp_file("page-refused.pdf", b"");
    let output = binary()
        .args([
            "set-transition-effect",
            file.to_str().expect("path"),
            "--page",
            "1",
            "--dimension",
            "X",
            "--out",
            refusal.to_str().expect("path"),
        ])
        .output()
        .expect("spawn");
    assert!(!output.status.success());
}

#[test]
fn additional_actions_and_collection_read_commands() {
    let file = temp_file(
        "read.pdf",
        &pdf(&[
            "<< /Type /Catalog /Pages 2 0 R /Collection << /View /T /Sort << /S /name >> /Schema << /name << /Subtype /S /Order 0 /ReadOnly true >> >> >> /AA << /WC << /S /URI /URI (https://example.org/) >> >> >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /AA << /O << /S /Named /N /NextPage >> >> >>",
        ]),
    );
    let output = binary()
        .args(["additional-actions", file.to_str().expect("path"), "--json"])
        .output()
        .expect("spawn");
    assert!(output.status.success(), "{}", stdout(&output));
    let json = stdout(&output);
    assert!(
        json.contains("\"willClose\":{\"action\":\"uri\",\"target\":\"https://example.org/\"}"),
        "{json}"
    );
    let output = binary()
        .args([
            "additional-actions",
            file.to_str().expect("path"),
            "--page",
            "1",
            "--json",
        ])
        .output()
        .expect("spawn");
    assert!(output.status.success());
    let json = stdout(&output);
    assert!(
        json.contains(
            "\"open\":{\"action\":\"named\",\"target\":\"NextPage\",\"name\":\"NextPage\"}"
        ),
        "{json}"
    );

    let output = binary()
        .args(["collection", file.to_str().expect("path"), "--json"])
        .output()
        .expect("spawn");
    assert!(output.status.success(), "{}", stdout(&output));
    let json = stdout(&output);
    assert!(json.contains("\"view\":\"T\""), "{json}");
    assert!(json.contains("\"key\":\"name\""), "{json}");
    assert!(json.contains("\"readOnly\":true"), "{json}");
}

#[test]
fn additional_actions_json_keeps_remote_and_thread_details() {
    let file = temp_file(
        "aa-details.pdf",
        &pdf(&[
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /AA << /O << /S /GoToR /F (remote.pdf) /D [2 /FitH 0] /NewWindow true >> /C << /S /Thread /F (article.pdf) /D << /Type /Thread /I (thread-7) >> >> >> >>",
        ]),
    );
    let output = binary()
        .args([
            "additional-actions",
            file.to_str().expect("path"),
            "--page",
            "1",
            "--json",
        ])
        .output()
        .expect("spawn");
    assert!(output.status.success(), "{}", stdout(&output));
    let json = stdout(&output);
    assert!(
        json.contains(
            "\"action\":\"gotor\",\"target\":\"remote.pdf\",\"file\":\"remote.pdf\",\"page\":3,\"kind\":\"fitHorizontally\",\"name\":null,\"newWindow\":true"
        ),
        "{json}"
    );
    assert!(
        json.contains(
            "\"action\":\"thread\",\"target\":\"article.pdf\",\"file\":\"article.pdf\",\"thread\":\"thread-7\""
        ),
        "{json}"
    );
}
