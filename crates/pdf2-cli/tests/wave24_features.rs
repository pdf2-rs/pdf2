use std::path::PathBuf;
use std::process::{Command, Output};

use pdf2::{Action, ActionDetail, Document};

fn binary() -> Command {
    Command::new(env!("CARGO_BIN_EXE_pdf2"))
}

fn temp_file(name: &str, bytes: &[u8]) -> PathBuf {
    let mut path = std::env::temp_dir();
    path.push(format!("pdf2-wave24-{}-{name}", std::process::id()));
    std::fs::write(&path, bytes).expect("write fixture");
    path
}

fn fresh(name: &str) -> PathBuf {
    let mut path = std::env::temp_dir();
    path.push(format!("pdf2-wave24-{}-{name}", std::process::id()));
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

fn plain() -> Vec<u8> {
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /AcroForm 4 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [5 0 R] >>",
        "<< /Fields [5 0 R] >>",
        "<< /Type /Annot /Subtype /Widget /FT /Tx /T (Name) /Rect [10 10 120 40] /P 3 0 R >>",
    ])
}

fn two_pages() -> Vec<u8> {
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] >>",
    ])
}

fn run(args: &[&str]) -> Output {
    binary().args(args).output().expect("runs")
}

#[test]
fn field_action_commands_round_trip() {
    let file = temp_file("field.pdf", &plain());
    let spec = temp_file(
        "field-action.json",
        br#"{"action":"submitform","target":"https://example.com/form","fields":["Name"],"flags":3}"#,
    );
    let out = fresh("field-out.pdf");
    let output = run(&[
        "set-field-action",
        file.to_str().expect("path"),
        "Name",
        "--spec",
        spec.to_str().expect("path"),
        "--out",
        out.to_str().expect("path"),
        "--json",
    ]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let document = Document::open(std::fs::read(&out).expect("read")).expect("opens");
    assert_eq!(
        document.form_field_action("Name").expect("action"),
        Some(ActionDetail::SubmitForm {
            file: "https://example.com/form".to_owned(),
            fields: vec!["Name".to_owned()],
            flags: 3,
        })
    );

    let cleared = fresh("field-cleared.pdf");
    let output = run(&[
        "clear-field-action",
        out.to_str().expect("path"),
        "Name",
        "--out",
        cleared.to_str().expect("path"),
    ]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let document = Document::open(std::fs::read(&cleared).expect("read")).expect("opens");
    assert_eq!(document.form_field_action("Name").expect("cleared"), None);

    let refused = fresh("field-refused.pdf");
    let bad = temp_file(
        "field-bad.json",
        br#"{"action":"submitform","target":"https://example.com","flags":4096}"#,
    );
    let output = run(&[
        "set-field-action",
        file.to_str().expect("path"),
        "Name",
        "--spec",
        bad.to_str().expect("path"),
        "--out",
        refused.to_str().expect("path"),
    ]);
    assert_eq!(output.status.code(), Some(2));
    assert!(!refused.exists());
}

#[test]
fn link_action_commands_round_trip() {
    let file = temp_file("links.pdf", &two_pages());
    let spec = temp_file(
        "link-action.json",
        br#"{"action":"submitform","file":"https://example.com/submit","fields":["Name"],"flags":1}"#,
    );
    let out = fresh("links-out.pdf");
    let output = run(&[
        "add-link-action",
        file.to_str().expect("path"),
        "--page",
        "1",
        "--rect",
        "10",
        "10",
        "80",
        "30",
        "--spec",
        spec.to_str().expect("path"),
        "--out",
        out.to_str().expect("path"),
        "--json",
    ]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let listed = run(&["links", out.to_str().expect("path"), "--json"]);
    assert!(listed.status.success());
    let text = String::from_utf8(listed.stdout).expect("utf8");
    assert!(text.contains("\"action\":\"submitform\""), "{text}");
    assert!(text.contains("\"flags\":1"), "{text}");

    let replacement = temp_file(
        "link-replace.json",
        br#"{"action":"resetform","fields":["Name"],"flags":1}"#,
    );
    let updated = fresh("links-updated.pdf");
    let output = run(&[
        "set-link-action",
        out.to_str().expect("path"),
        "--page",
        "1",
        "--index",
        "1",
        "--spec",
        replacement.to_str().expect("path"),
        "--out",
        updated.to_str().expect("path"),
    ]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let document = Document::open(std::fs::read(&updated).expect("read")).expect("opens");
    let page = document.page(0).expect("page");
    assert_eq!(
        document.link_actions_detail_on(&page).expect("links")[0].action,
        ActionDetail::ResetForm {
            fields: vec!["Name".to_owned()],
            flags: 1,
        }
    );

    let cleared = fresh("links-cleared.pdf");
    let output = run(&[
        "clear-link-action",
        updated.to_str().expect("path"),
        "--page",
        "1",
        "--index",
        "1",
        "--out",
        cleared.to_str().expect("path"),
    ]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let document = Document::open(std::fs::read(&cleared).expect("read")).expect("opens");
    let page = document.page(0).expect("page");
    let links = document.link_actions_detail_on(&page).expect("links");
    assert_eq!(links[0].action, ActionDetail::Action(Action::Other("none")));
}

#[test]
fn outline_commands_carry_actions() {
    let file = temp_file("outlines.pdf", &two_pages());
    let outlines = temp_file(
        "outlines.json",
        br#"[{"title":"Data","action":{"action":"importdata","file":"values.fdf"}},{"title":"Web","action":{"action":"uri","target":"https://example.com"}}]"#,
    );
    let out = fresh("outlines-out.pdf");
    let output = run(&[
        "set-outlines",
        file.to_str().expect("path"),
        "--outlines",
        outlines.to_str().expect("path"),
        "--out",
        out.to_str().expect("path"),
    ]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let listed = run(&["outlines", out.to_str().expect("path"), "--json"]);
    assert!(listed.status.success());
    let text = String::from_utf8(listed.stdout).expect("utf8");
    assert!(text.contains("\"action\":\"importdata\""), "{text}");
    assert!(text.contains("\"file\":\"values.fdf\""), "{text}");
    assert!(text.contains("\"action\":\"uri\""), "{text}");

    let both = temp_file(
        "outlines-both.json",
        br#"[{"title":"Both","page":1,"action":{"action":"named","name":"NextPage"}}]"#,
    );
    let refused = fresh("outlines-refused.pdf");
    let output = run(&[
        "set-outlines",
        file.to_str().expect("path"),
        "--outlines",
        both.to_str().expect("path"),
        "--out",
        refused.to_str().expect("path"),
    ]);
    assert_eq!(output.status.code(), Some(2));
    assert!(!refused.exists());
}

#[test]
fn set_ocg_state_action_command_round_trips_and_refuses_unknown_groups() {
    let ocg = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /OCProperties << /OCGs [4 0 R 5 0 R] /D << /BaseState /ON >> >> >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] >>",
        "<< /Type /OCG /Name (Marks) >>",
        "<< /Type /OCG /Name (Notes) >>",
    ]);
    let file = temp_file("ocg.pdf", &ocg);
    let spec = temp_file(
        "ocg-action.json",
        br#"{"action":"setocgstate","changes":[{"state":"on","group":"4 0"},{"state":"toggle","group":"5 0"}],"preserveRadioButtons":false}"#,
    );
    let out = fresh("ocg-out.pdf");
    let output = run(&[
        "add-link-action",
        file.to_str().expect("path"),
        "--page",
        "1",
        "--rect",
        "10",
        "10",
        "60",
        "30",
        "--spec",
        spec.to_str().expect("path"),
        "--out",
        out.to_str().expect("path"),
    ]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let document = Document::open(std::fs::read(&out).expect("read")).expect("opens");
    let page = document.page(0).expect("page");
    let links = document.link_actions_detail_on(&page).expect("links");
    assert_eq!(
        links[0].action,
        ActionDetail::SetOcgState {
            changes: vec![
                pdf2::OcgStateChange::On(pdf2::ObjectId::new(4, 0)),
                pdf2::OcgStateChange::Toggle(pdf2::ObjectId::new(5, 0)),
            ],
            preserve_radio_buttons: false,
        }
    );

    let bad = temp_file(
        "ocg-bad.json",
        br#"{"action":"setocgstate","changes":[{"state":"on","group":"99 0"}]}"#,
    );
    let refused = fresh("ocg-refused.pdf");
    let output = run(&[
        "add-link-action",
        file.to_str().expect("path"),
        "--page",
        "1",
        "--rect",
        "10",
        "10",
        "60",
        "30",
        "--spec",
        bad.to_str().expect("path"),
        "--out",
        refused.to_str().expect("path"),
    ]);
    assert_eq!(output.status.code(), Some(2));
    assert!(!refused.exists());
}
