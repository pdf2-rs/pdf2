use std::path::PathBuf;
use std::process::Command;

fn binary() -> Command {
    Command::new(env!("CARGO_BIN_EXE_pdf2"))
}

fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir();
    dir.join(format!("pdf2-cli-wave20-{}-{}", std::process::id(), name))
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

fn plain_pdf(name: &str) -> PathBuf {
    let path = temp(name);
    let content = b"%PDF-2.0\n".to_vec();
    let _ = content;
    let bytes = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>",
    ]);
    std::fs::write(&path, bytes).expect("write fixture");
    path
}

fn form_pdf(name: &str) -> PathBuf {
    let path = temp(name);
    let bytes = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /AcroForm 3 0 R >>",
        "<< /Type /Pages /Kids [4 0 R] /Count 1 >>",
        "<< /Fields [5 0 R] >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>",
        "<< /FT /Tx /T (Name) /V (Changed) /DV (Default) >>",
    ]);
    std::fs::write(&path, bytes).expect("write form");
    path
}

fn ok(command: &mut Command) -> String {
    let output = command.output().expect("spawn pdf2");
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout).into_owned()
}

#[test]
fn annotation_kinds_and_form_reset_and_document_pieces_work() {
    let input = plain_pdf("main.pdf");
    let out = temp("annotated.pdf");
    for kind in ["squiggly", "caret", "redact"] {
        let mut command = binary();
        command.args([
            "add-annotation",
            input.to_str().expect("utf8"),
            "--page",
            "1",
            "--kind",
            kind,
            "--rect",
            "10",
            "10",
            "40",
            "40",
            "--out",
            out.to_str().expect("utf8"),
        ]);
        if kind == "redact" {
            command.args(["--contents", "GONE"]);
        }
        let text = ok(&mut command);
        assert!(text.to_lowercase().contains(kind), "{text}");
        std::fs::copy(&out, &input).expect("copy back");
    }
    let text = ok(binary().args(["annotations", input.to_str().expect("utf8"), "--json"]));
    for subtype in ["Squiggly", "Caret", "Redact"] {
        assert!(text.contains(subtype), "{text}");
    }

    let form = form_pdf("form.pdf");
    let reset = temp("form-reset.pdf");
    ok(binary().args([
        "reset-form-field",
        form.to_str().expect("utf8"),
        "Name",
        "--out",
        reset.to_str().expect("utf8"),
    ]));
    let field = ok(binary().args([
        "form-field",
        reset.to_str().expect("utf8"),
        "Name",
        "--json",
    ]));
    assert!(field.contains("\"value\":\"Default\""), "{field}");

    let piece_out = temp("piece.pdf");
    ok(binary().args([
        "set-document-piece",
        input.to_str().expect("utf8"),
        "Acme",
        "--last-modified",
        "D:20261224120000Z",
        "--private",
        "data",
        "--out",
        piece_out.to_str().expect("utf8"),
    ]));
    let pieces = ok(binary().args([
        "document-pieces",
        piece_out.to_str().expect("utf8"),
        "--json",
    ]));
    assert!(pieces.contains("\"application\":\"Acme\""), "{pieces}");
    assert!(pieces.contains("\"privateType\":\"string\""), "{pieces}");
    let cleared = temp("piece-cleared.pdf");
    ok(binary().args([
        "clear-document-piece",
        piece_out.to_str().expect("utf8"),
        "Acme",
        "--out",
        cleared.to_str().expect("utf8"),
    ]));
    let pieces = ok(binary().args(["document-pieces", cleared.to_str().expect("utf8"), "--json"]));
    assert!(pieces.contains("\"pieces\":[]"), "{pieces}");
}

#[test]
fn rename_attachment_and_metadata_keywords_work() {
    let input = plain_pdf("attach.pdf");
    let payload = temp("payload.bin");
    std::fs::write(&payload, b"payload").expect("payload");
    let attached = temp("attached.pdf");
    ok(binary().args([
        "attach",
        input.to_str().expect("utf8"),
        "old.txt",
        payload.to_str().expect("utf8"),
        "--out",
        attached.to_str().expect("utf8"),
    ]));
    let renamed = temp("renamed.pdf");
    ok(binary().args([
        "rename-attachment",
        attached.to_str().expect("utf8"),
        "old.txt",
        "new.txt",
        "--out",
        renamed.to_str().expect("utf8"),
    ]));
    let listed = ok(binary().args(["attachments", renamed.to_str().expect("utf8"), "--json"]));
    assert!(listed.contains("\"name\":\"new.txt\""), "{listed}");
    assert!(!listed.contains("old.txt"), "{listed}");

    let fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/text.pdf");
    let metadata = temp("metadata.pdf");
    ok(binary().args([
        "set-metadata-fields",
        fixture.to_str().expect("utf8"),
        "--keyword",
        "alpha",
        "--keyword",
        "beta & gamma",
        "--language",
        "en-GB",
        "--out",
        metadata.to_str().expect("utf8"),
    ]));
    let fields = ok(binary().args([
        "metadata-fields",
        metadata.to_str().expect("utf8"),
        "--json",
    ]));
    assert!(
        fields.contains("\"keywords\":[\"alpha\",\"beta & gamma\"]"),
        "{fields}"
    );
    assert!(fields.contains("\"language\":\"en-GB\""), "{fields}");
}
