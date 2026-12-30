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
    path.push(format!("pdf2-wave10-{}-{name}", std::process::id()));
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
fn viewer_boundaries_read_and_set_from_json() {
    let file = temp_file(
        "viewer.pdf",
        &pdf(&[
            "<< /Type /Catalog /Pages 2 0 R /ViewerPreferences << /HideToolbar true /ViewArea /MediaBox /PrintClip /ArtBox >> >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] >>",
        ]),
    );
    let output = binary()
        .args(["viewer", file.to_str().expect("path"), "--json"])
        .output()
        .expect("runs");
    assert!(output.status.success(), "{}", stdout(&output));
    let text = stdout(&output);
    assert!(text.contains("\"viewArea\":\"MediaBox\""), "{text}");
    assert!(text.contains("\"printClip\":\"ArtBox\""), "{text}");

    let prefs = temp_file(
        "prefs.json",
        br#"{"viewArea":"BleedBox","printArea":"TrimBox","printPageRange":[[0,0]]}"#,
    );
    let out = temp_file("viewer-out.pdf", b"");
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
        .expect("runs");
    assert!(output.status.success(), "{}", stdout(&output));
    let doc = pdf2::Document::open(std::fs::read(&out).expect("read")).expect("opens");
    let boundaries = doc
        .viewer_boundary_preferences()
        .expect("reads")
        .expect("present");
    assert_eq!(boundaries.view_area.as_deref(), Some("BleedBox"));
    assert_eq!(boundaries.print_area.as_deref(), Some("TrimBox"));
    assert_eq!(boundaries.view_clip, None);

    let bad = temp_file("bad-prefs.json", br#"{"viewArea":"NoSuchBox"}"#);
    let missing = temp_file("never-written.pdf", b"unchanged");
    let status = binary()
        .args([
            "set-viewer-preferences",
            file.to_str().expect("path"),
            "--preferences",
            bad.to_str().expect("path"),
            "--out",
            missing.to_str().expect("path"),
        ])
        .output()
        .expect("runs")
        .status;
    assert!(!status.success(), "unknown boundary must be refused");
    assert_eq!(
        std::fs::read(&missing).expect("read"),
        b"unchanged",
        "a refused update must not touch --out"
    );
}

#[test]
fn add_annotation_writes_identity_visual_and_border_properties() {
    let file = temp_file(
        "annot.pdf",
        &pdf(&[
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] >>",
        ]),
    );
    let out = temp_file("annot-out.pdf", b"");
    let output = binary()
        .args([
            "add-annotation",
            file.to_str().expect("path"),
            "--page",
            "1",
            "--kind",
            "square",
            "--rect",
            "10",
            "10",
            "80",
            "80",
            "--unique-name",
            "note-7",
            "--modified",
            "D:20261222120000Z",
            "--created",
            "D:20261221110000Z",
            "--blend-mode",
            "Multiply",
            "--interior-color",
            "0.1",
            "0.2",
            "0.3",
            "--border-style",
            "D",
            "--border-width",
            "2",
            "--out",
            out.to_str().expect("path"),
        ])
        .output()
        .expect("runs");
    assert!(output.status.success(), "{}", stdout(&output));
    let doc = pdf2::Document::open(std::fs::read(&out).expect("read")).expect("opens");
    assert_eq!(
        doc.page_annotation_blend_modes(0).expect("reads"),
        vec![Some("Multiply".into())]
    );
    let interior = doc.page_annotation_interior_colours(0).expect("reads");
    assert_eq!(interior.len(), 1);
    assert!((interior[0][0] - 0.1).abs() < 1e-9);
    let border = doc
        .page_annotation_border_styles(0)
        .expect("reads")
        .into_iter()
        .next()
        .expect("one annotation")
        .expect("border");
    assert_eq!(border.width, 2.0);
    assert_eq!(border.style, "D");
    assert_eq!(
        doc.page_annotation_unique_names(0).expect("reads"),
        vec![Some("note-7".into())]
    );
    assert_eq!(
        doc.page_annotation_dates(0).expect("reads"),
        vec![Some(
            pdf2::PdfDate::parse("D:20261222120000Z").expect("date")
        )]
    );
    assert_eq!(
        doc.page_annotation_creation_dates(0).expect("reads"),
        vec![Some(
            pdf2::PdfDate::parse("D:20261221110000Z").expect("date")
        )]
    );

    let bad_out = temp_file("annot-bad.pdf", b"unchanged");
    let bad = binary()
        .args([
            "add-annotation",
            file.to_str().expect("path"),
            "--page",
            "1",
            "--kind",
            "square",
            "--rect",
            "10",
            "10",
            "80",
            "80",
            "--blend-mode",
            "Vivid",
            "--out",
            bad_out.to_str().expect("path"),
        ])
        .output()
        .expect("runs");
    assert!(!bad.status.success(), "unknown blend mode must be refused");
    assert_eq!(
        std::fs::read(&bad_out).expect("read"),
        b"unchanged",
        "a refused annotation edit must not touch --out"
    );
}

#[test]
fn add_annotation_accepts_underline_border_style_and_refuses_unknown() {
    let file = temp_file(
        "annot-u.pdf",
        &pdf(&[
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] >>",
        ]),
    );
    let out = temp_file("annot-u-out.pdf", b"");
    let output = binary()
        .args([
            "add-annotation",
            file.to_str().expect("path"),
            "--page",
            "1",
            "--kind",
            "square",
            "--rect",
            "10",
            "10",
            "80",
            "80",
            "--border-style",
            "U",
            "--out",
            out.to_str().expect("path"),
        ])
        .output()
        .expect("runs");
    assert!(output.status.success(), "{}", stdout(&output));
    let doc = pdf2::Document::open(std::fs::read(&out).expect("read")).expect("opens");
    let border = doc
        .page_annotation_border_styles(0)
        .expect("reads")
        .into_iter()
        .next()
        .expect("one annotation")
        .expect("border");
    assert_eq!(border.style, "U");

    let bad_out = temp_file("annot-u-bad.pdf", b"unchanged");
    let bad = binary()
        .args([
            "add-annotation",
            file.to_str().expect("path"),
            "--page",
            "1",
            "--kind",
            "square",
            "--rect",
            "10",
            "10",
            "80",
            "80",
            "--border-style",
            "Z",
            "--out",
            bad_out.to_str().expect("path"),
        ])
        .output()
        .expect("runs");
    assert!(
        !bad.status.success(),
        "unknown border style must be refused"
    );
    let stderr = String::from_utf8_lossy(&bad.stderr);
    assert!(
        stderr.contains("`--border-style` must be S, D, B, I or U"),
        "{stderr}"
    );
    assert_eq!(
        std::fs::read(&bad_out).expect("read"),
        b"unchanged",
        "a refused border style must not touch --out"
    );

    let help = binary().arg("--help").output().expect("runs");
    assert!(help.status.success());
    assert!(
        stdout(&help).contains("--border-style <S|D|B|I|U>"),
        "usage must list underline"
    );
}
