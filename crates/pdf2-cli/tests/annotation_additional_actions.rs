use std::path::PathBuf;
use std::process::{Command, Output};

use pdf2::{
    Action, ActionDetail, AnnotationAdditionalActions, Destination, DestinationKind, Document,
    ObjectId,
};

fn binary() -> Command {
    Command::new(env!("CARGO_BIN_EXE_pdf2"))
}

fn temp_file(name: &str, bytes: &[u8]) -> PathBuf {
    let mut path = std::env::temp_dir();
    path.push(format!("pdf2-annaa-{}-{name}", std::process::id()));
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

fn fixture() -> Vec<u8> {
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R 5 0 R] >>",
        "<< /Type /Annot /Subtype /Highlight /Rect [10 10 50 30] /Contents (keep) >>",
        "<< /Type /Annot /Subtype /Widget /Rect [60 10 160 30] /T (Field) /FT /Tx >>",
    ])
}

fn run(args: &[&str]) -> Output {
    binary().args(args).output().expect("runs")
}

fn actions() -> AnnotationAdditionalActions {
    AnnotationAdditionalActions {
        enter: Some(Action::Uri("https://example.com/enter".into()).into()),
        exit: Some(
            Action::GoTo(Destination {
                page: Some(0),
                page_ref: Some(ObjectId::new(3, 0)),
                kind: DestinationKind::Fit,
            })
            .into(),
        ),
        mouse_down: Some(
            Action::Hide {
                fields: vec!["Field".into()],
                hidden: false,
            }
            .into(),
        ),
        mouse_up: None,
        focus: Some(Action::Uri("https://example.com/focus".into()).into()),
        blur: Some(
            Action::Hide {
                fields: vec!["Field".into()],
                hidden: true,
            }
            .into(),
        ),
    }
}

#[test]
fn annotation_properties_set_read_clear_and_refuse_additional_actions() {
    let file = temp_file("annotations.pdf", &fixture());
    let spec = temp_file(
        "actions.json",
        br#"{"additionalActions":{"enter":{"action":"uri","target":"https://example.com/enter"},"exit":{"action":"goto","page":1},"mouseDown":{"action":"hide","fields":["Field"],"hidden":false},"focus":{"action":"uri","target":"https://example.com/focus"},"blur":{"action":"hide","fields":["Field"],"hidden":true}}}"#,
    );
    let out = temp_file("actions-out.pdf", b"");
    let output = run(&[
        "set-annotation-properties",
        file.to_str().expect("path"),
        "--page",
        "1",
        "--annotation",
        "2",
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
    let doc = Document::open(std::fs::read(&out).expect("read")).expect("opens");
    assert_eq!(
        doc.page_annotation_additional_actions(0).expect("reads"),
        vec![None, Some(actions())]
    );
    assert_eq!(
        doc.page_annotation_details(0).expect("details")[0]
            .contents
            .as_deref(),
        Some("keep")
    );

    let clear = temp_file("clear.json", br#"{"additionalActions":null}"#);
    let cleared = temp_file("cleared.pdf", b"");
    let output = run(&[
        "set-annotation-properties",
        out.to_str().expect("path"),
        "--page",
        "1",
        "--annotation",
        "2",
        "--spec",
        clear.to_str().expect("path"),
        "--out",
        cleared.to_str().expect("path"),
    ]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let doc = Document::open(std::fs::read(&cleared).expect("read")).expect("opens");
    assert_eq!(
        doc.page_annotation_additional_actions(0).expect("reads"),
        vec![None, None]
    );

    for (name, body) in [
        (
            "focus-non-widget.json",
            br#"{"additionalActions":{"focus":{"action":"uri","target":"https://example.com"}}}"#
                .as_slice(),
        ),
        (
            "bad-destination.json",
            br#"{"additionalActions":{"exit":{"action":"goto","page":99}}}"#.as_slice(),
        ),
        (
            "unsupported.json",
            br#"{"additionalActions":{"enter":{"action":"javascript","target":"x"}}}"#.as_slice(),
        ),
    ] {
        let bad = temp_file(name, body);
        let refused = temp_file("refused.pdf", b"unchanged");
        let output = run(&[
            "set-annotation-properties",
            file.to_str().expect("path"),
            "--page",
            "1",
            "--annotation",
            if name == "focus-non-widget.json" {
                "1"
            } else {
                "2"
            },
            "--spec",
            bad.to_str().expect("path"),
            "--out",
            refused.to_str().expect("path"),
        ]);
        assert!(!output.status.success(), "{name} must be refused");
        assert_eq!(
            std::fs::read(&refused).expect("read"),
            b"unchanged",
            "{name} must leave --out untouched"
        );
    }
}

#[test]
fn annotation_additional_actions_action_detail_round_trips_through_cli() {
    let file = temp_file("detail.pdf", &fixture());
    let spec = temp_file(
        "detail.json",
        br#"{"additionalActions":{"enter":{"action":"submitform","file":"https://example.com/submit","fields":["Field"],"flags":1}}}"#,
    );
    let out = temp_file("detail-out.pdf", b"");
    let output = run(&[
        "set-annotation-properties",
        file.to_str().expect("path"),
        "--page",
        "1",
        "--annotation",
        "2",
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
    let doc = Document::open(std::fs::read(&out).expect("read")).expect("opens");
    assert_eq!(
        doc.page_annotation_additional_actions(0).expect("reads")[1]
            .as_ref()
            .and_then(|actions| actions.enter.clone()),
        Some(ActionDetail::SubmitForm {
            file: "https://example.com/submit".into(),
            fields: vec!["Field".into()],
            flags: 1,
        })
    );
}
