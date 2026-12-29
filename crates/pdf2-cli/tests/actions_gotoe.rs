//! CLI JSON and authoring round trips for `/GoToE` and `/GoToDp` actions.

use std::path::PathBuf;
use std::process::{Command, Output};

use pdf2::{ActionDetail, Document, GoToERelationship};

fn binary() -> Command {
    Command::new(env!("CARGO_BIN_EXE_pdf2"))
}

fn temp_file(name: &str, bytes: &[u8]) -> PathBuf {
    let mut path = std::env::temp_dir();
    path.push(format!("pdf2-gotoe-{}-{name}", std::process::id()));
    std::fs::write(&path, bytes).expect("write fixture");
    path
}

fn fresh(name: &str) -> PathBuf {
    let mut path = std::env::temp_dir();
    path.push(format!("pdf2-gotoe-{}-{name}", std::process::id()));
    let _ = std::fs::remove_file(&path);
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

fn run(args: &[&str]) -> Output {
    binary().args(args).output().expect("runs")
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn writable_base() -> Vec<u8> {
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /AcroForm 4 0 R /DPartRoot << /DPartRootNode 6 0 R >> >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [5 0 R] >>",
        "<< /Fields [5 0 R] >>",
        "<< /Type /Annot /Subtype /Widget /FT /Tx /T (Name) /Rect [10 10 100 30] /P 3 0 R >>",
        "<< /Type /DPart /DParts [7 0 R] >>",
        "<< /Type /DPart /Parent 6 0 R >>",
    ])
}

#[test]
fn links_open_action_and_additional_actions_report_gotoe_and_gotodp() {
    let file = temp_file(
        "read.pdf",
        &pdf(&[
            "<< /Type /Catalog /Pages 2 0 R /OpenAction << /S /GoToE /F (start.pdf) /D 0 /NewWindow true /T << /R /C /N (child) >> >> /DPartRoot << /DPartRootNode 6 0 R >> /AA << /WC << /S /GoToDp /Dp 6 0 R >> >> >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R 5 0 R] /AA << /O << /S /GoToE /F (page.pdf) /D [1 /Fit] /T << /R /C /N (pagechild) >> >> >> >>",
            "<< /Type /Annot /Subtype /Link /Rect [0 0 10 10] /A << /S /GoToE /F (embedded.pdf) /D [2 /FitH 0] /NewWindow true /T << /R /C /N (Embedded) /T << /R /P >> >> >> >>",
            "<< /Type /Annot /Subtype /Link /Rect [10 0 20 10] /A << /S /GoToDp /Dp 6 0 R >> >>",
            "<< /Type /DPart >>",
        ]),
    );
    let output = run(&["links", file.to_str().expect("path"), "--json"]);
    assert!(output.status.success(), "{}", stdout(&output));
    let json = stdout(&output);
    assert!(
        json.contains(
            "\"action\":\"gotoe\",\"target\":\"embedded.pdf\",\"file\":\"embedded.pdf\",\"page\":3,\"kind\":\"fitHorizontally\",\"name\":null,\"newWindow\":true,\"targetChain\":{\"relationship\":\"child\",\"name\":\"Embedded\",\"page\":null,\"pageName\":null,\"annotation\":null,\"annotationName\":null,\"target\":{\"relationship\":\"parent\",\"name\":null,\"page\":null,\"pageName\":null,\"annotation\":null,\"annotationName\":null,\"target\":null}}"
        ),
        "{json}"
    );
    assert!(
        json.contains("\"action\":\"gotodp\",\"target\":\"6 0\",\"part\":\"6 0\""),
        "{json}"
    );

    let output = run(&["links", file.to_str().expect("path")]);
    assert!(output.status.success());
    let text = stdout(&output);
    assert!(
        text.contains(
            "gotoe embedded.pdf page 3 (fitHorizontally) new-window target child Embedded -> parent"
        ),
        "{text}"
    );
    assert!(text.contains("gotodp 6 0"), "{text}");

    let output = run(&["open-action", file.to_str().expect("path"), "--json"]);
    assert!(output.status.success(), "{}", stdout(&output));
    let json = stdout(&output);
    assert!(
        json.contains(
            "\"openAction\":{\"action\":\"gotoe\",\"target\":\"start.pdf\",\"file\":\"start.pdf\",\"page\":1,\"kind\":\"unknown\",\"name\":null,\"newWindow\":true,\"targetChain\":{\"relationship\":\"child\""
        ),
        "{json}"
    );

    let output = run(&["additional-actions", file.to_str().expect("path"), "--json"]);
    assert!(output.status.success(), "{}", stdout(&output));
    let json = stdout(&output);
    assert!(
        json.contains("\"willClose\":{\"action\":\"gotodp\",\"target\":\"6 0\",\"part\":\"6 0\"}"),
        "{json}"
    );

    let output = run(&[
        "additional-actions",
        file.to_str().expect("path"),
        "--page",
        "1",
        "--json",
    ]);
    assert!(output.status.success(), "{}", stdout(&output));
    let json = stdout(&output);
    assert!(json.contains("\"open\":{\"action\":\"gotoe\""), "{json}");
    let _ = std::fs::remove_file(file);
}

#[test]
fn gotoe_and_gotodp_authoring_round_trips_through_cli_json() {
    let base = temp_file("base.pdf", &writable_base());
    let gotoe = temp_file(
        "gotoe.json",
        br#"{"action":"gotoe","file":"emb.pdf","page":2,"kind":"fit","newWindow":true,"targetChain":{"relationship":"child","name":"Embedded","target":{"relationship":"parent"}}}"#,
    );
    let gotodp = temp_file("gotodp.json", br#"{"action":"gotodp","part":"6 0"}"#);

    let link_out = fresh("link.pdf");
    let output = run(&[
        "add-link-action",
        base.to_str().expect("path"),
        "--page",
        "1",
        "--rect",
        "10",
        "10",
        "60",
        "30",
        "--spec",
        gotoe.to_str().expect("path"),
        "--out",
        link_out.to_str().expect("path"),
    ]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let document = Document::open(std::fs::read(&link_out).expect("read")).expect("opens");
    let page = document.page(0).expect("page");
    let action = &document.link_actions_detail_on(&page).expect("links")[0].action;
    let ActionDetail::GoToE { file, target, .. } = action else {
        panic!("expected GoToE, got {action:?}");
    };
    assert_eq!(file, "emb.pdf");
    let target = target.as_ref().expect("target");
    assert_eq!(target.relationship, GoToERelationship::Child);
    assert_eq!(target.name.as_deref(), Some("Embedded"));
    assert_eq!(
        target.target.as_ref().expect("nested").relationship,
        GoToERelationship::Parent
    );

    let field_out = fresh("field.pdf");
    let output = run(&[
        "set-field-action",
        base.to_str().expect("path"),
        "Name",
        "--spec",
        gotodp.to_str().expect("path"),
        "--out",
        field_out.to_str().expect("path"),
    ]);
    assert!(output.status.success());
    let document = Document::open(std::fs::read(&field_out).expect("read")).expect("opens");
    assert_eq!(
        document.form_field_action("Name").expect("field"),
        Some(ActionDetail::GoToDp {
            part: pdf2::ObjectId::new(6, 0),
        })
    );

    let outlines_file = temp_file(
        "outlines.json",
        br#"[{"title":"Embedded","action":{"action":"gotoe","file":"o.pdf","name":"Start","targetChain":{"relationship":"child","name":"Embedded"}}}]"#,
    );
    let outline_out = fresh("outline.pdf");
    let output = run(&[
        "set-outlines",
        base.to_str().expect("path"),
        "--outlines",
        outlines_file.to_str().expect("path"),
        "--out",
        outline_out.to_str().expect("path"),
    ]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let listed = run(&["outlines", outline_out.to_str().expect("path"), "--json"]);
    assert!(listed.status.success());
    let json = stdout(&listed);
    assert!(json.contains("\"action\":\"gotoe\""), "{json}");
    assert!(
        json.contains("\"targetChain\":{\"relationship\":\"child\",\"name\":\"Embedded\""),
        "{json}"
    );

    let aa_file = temp_file(
        "aa.json",
        br#"{"willClose":{"action":"gotodp","part":"7 0"},"didSave":{"action":"gotoe","file":"a.pdf","page":1}}"#,
    );
    let aa_out = fresh("aa.pdf");
    let output = run(&[
        "set-additional-actions",
        base.to_str().expect("path"),
        "--actions",
        aa_file.to_str().expect("path"),
        "--out",
        aa_out.to_str().expect("path"),
    ]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let listed = run(&[
        "additional-actions",
        aa_out.to_str().expect("path"),
        "--json",
    ]);
    assert!(listed.status.success());
    let json = stdout(&listed);
    assert!(
        json.contains("\"willClose\":{\"action\":\"gotodp\",\"target\":\"7 0\",\"part\":\"7 0\"}"),
        "{json}"
    );
    assert!(
        json.contains("\"didSave\":{\"action\":\"gotoe\",\"target\":\"a.pdf\""),
        "{json}"
    );

    let field_aa_file = temp_file(
        "field-aa.json",
        br#"{"validate":{"action":"gotodp","part":"6 0"}}"#,
    );
    let field_aa_out = fresh("field-aa.pdf");
    let output = run(&[
        "set-field-actions",
        base.to_str().expect("path"),
        "Name",
        "--actions",
        field_aa_file.to_str().expect("path"),
        "--out",
        field_aa_out.to_str().expect("path"),
    ]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let document = Document::open(std::fs::read(&field_aa_out).expect("read")).expect("opens");
    assert_eq!(
        document
            .field_additional_actions_detail("Name")
            .expect("field AA")
            .expect("present")
            .validate,
        Some(ActionDetail::GoToDp {
            part: pdf2::ObjectId::new(6, 0),
        })
    );
}

#[test]
fn cli_refuses_missing_entries_unknown_parts_and_deep_chains_atomically() {
    let base = temp_file("refuse.pdf", &writable_base());
    let invalid = [
        (
            "missing-destination.json",
            r#"{"action":"gotoe","file":"x.pdf"}"#.to_owned(),
        ),
        (
            "parent-with-name.json",
            r#"{"action":"gotoe","file":"x.pdf","page":1,"targetChain":{"relationship":"parent","name":"bad"}}"#.to_owned(),
        ),
        (
            "unknown-part.json",
            r#"{"action":"gotodp","part":"99 0"}"#.to_owned(),
        ),
        ("deep.json", {
            let mut chain = r#"{"relationship":"parent"}"#.to_owned();
            for _ in 0..65 {
                chain = format!(r#"{{"relationship":"parent","target":{chain}}}"#);
            }
            format!(r#"{{"action":"gotoe","file":"x.pdf","page":1,"targetChain":{chain}}}"#)
        }),
    ];
    for (name, spec) in invalid {
        let spec_file = temp_file(name, spec.as_bytes());
        let out = fresh(&format!("{name}.pdf"));
        let output = run(&[
            "add-link-action",
            base.to_str().expect("path"),
            "--page",
            "1",
            "--rect",
            "10",
            "10",
            "60",
            "30",
            "--spec",
            spec_file.to_str().expect("path"),
            "--out",
            out.to_str().expect("path"),
        ]);
        assert_eq!(
            output.status.code(),
            Some(2),
            "{name}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(!out.exists(), "{name} wrote output");
        let _ = std::fs::remove_file(spec_file);
    }
    let _ = std::fs::remove_file(base);
}
