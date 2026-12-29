use std::path::PathBuf;
use std::process::{Command, Output};

use pdf2::{
    Action, Destination, DestinationKind, Document, ObjectId, OptionalContentBaseState,
    WidgetAppearance,
};

fn binary() -> Command {
    Command::new(env!("CARGO_BIN_EXE_pdf2"))
}

fn temp_file(name: &str, bytes: &[u8]) -> PathBuf {
    let mut path = std::env::temp_dir();
    path.push(format!("pdf2-wave12-{}-{name}", std::process::id()));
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
        "<< /Type /Catalog /Pages 2 0 R /AcroForm 7 0 R /OCProperties 8 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [5 0 R 6 0 R] >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] >>",
        "<< /Type /Annot /Subtype /Widget /FT /Tx /T (A) /Rect [0 0 50 20] >>",
        "<< /Type /Annot /Subtype /Widget /FT /Tx /T (B) /Rect [0 40 50 60] >>",
        "<< /Fields [5 0 R 6 0 R] >>",
        "<< /OCGs [9 0 R 10 0 R] /D << /BaseState /ON /ON [9 0 R] /OFF [10 0 R] >> >>",
        "<< /Type /OCG /Name (Layer A) >>",
        "<< /Type /OCG /Name (Layer B) >>",
    ])
}

fn run(args: &[&str]) -> Output {
    binary().args(args).output().expect("runs")
}

#[test]
fn field_actions_cli_sets_reads_clears_and_refuses() {
    let file = temp_file("form-actions.pdf", &fixture());
    let actions = temp_file(
        "field-actions.json",
        br#"{"keystroke":{"action":"uri","target":"https://example.com/k"},"format":{"action":"named","name":"Print"},"calculate":{"action":"goto","page":1,"kind":"fit"}}"#,
    );
    let out = temp_file("field-actions-out.pdf", b"");
    let output = run(&[
        "set-field-actions",
        file.to_str().expect("path"),
        "A",
        "--actions",
        actions.to_str().expect("path"),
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
    let read = doc
        .field_additional_actions("A")
        .expect("reads")
        .expect("present");
    assert_eq!(
        read.keystroke,
        Some(Action::Uri("https://example.com/k".into()))
    );
    assert_eq!(read.format, Some(Action::Named("Print".into())));
    assert_eq!(
        read.calculate,
        Some(Action::GoTo(Destination {
            page: Some(0),
            page_ref: Some(ObjectId::new(3, 0)),
            kind: DestinationKind::Fit,
        }))
    );

    let cleared = temp_file("field-actions-clear.pdf", b"");
    let output = run(&[
        "clear-field-actions",
        file.to_str().expect("path"),
        "A",
        "--out",
        cleared.to_str().expect("path"),
    ]);
    assert!(output.status.success());
    let doc = Document::open(std::fs::read(&cleared).expect("read")).expect("opens");
    assert_eq!(doc.field_additional_actions("A").expect("reads"), None);

    let bad = temp_file(
        "field-actions-bad.json",
        br#"{"validate":{"action":"other","target":"x"}}"#,
    );
    let refused = temp_file("field-actions-refused.pdf", b"");
    let output = run(&[
        "set-field-actions",
        file.to_str().expect("path"),
        "A",
        "--actions",
        bad.to_str().expect("path"),
        "--out",
        refused.to_str().expect("path"),
    ]);
    assert!(!output.status.success());
    assert!(!refused.exists() || std::fs::read(&refused).expect("read").is_empty());
}

#[test]
fn calculation_order_cli_sets_reads_clears_and_refuses() {
    let file = temp_file("form-order.pdf", &fixture());
    let fields = temp_file("order.json", br#"["B","A"]"#);
    let out = temp_file("order-out.pdf", b"");
    let output = run(&[
        "set-form-calculation-order",
        file.to_str().expect("path"),
        "--fields",
        fields.to_str().expect("path"),
        "--out",
        out.to_str().expect("path"),
    ]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let doc = Document::open(std::fs::read(&out).expect("read")).expect("opens");
    assert_eq!(doc.form_calculation_order().expect("reads"), vec!["B", "A"]);

    let cleared = temp_file("order-clear.pdf", b"");
    let output = run(&[
        "clear-form-calculation-order",
        file.to_str().expect("path"),
        "--out",
        cleared.to_str().expect("path"),
    ]);
    assert!(output.status.success());
    let doc = Document::open(std::fs::read(&cleared).expect("read")).expect("opens");
    assert!(doc.form_calculation_order().expect("reads").is_empty());

    let bad = temp_file("order-bad.json", br#"["A","A"]"#);
    let refused = temp_file("order-refused.pdf", b"");
    let output = run(&[
        "set-form-calculation-order",
        file.to_str().expect("path"),
        "--fields",
        bad.to_str().expect("path"),
        "--out",
        refused.to_str().expect("path"),
    ]);
    assert!(!output.status.success());
    assert!(!refused.exists() || std::fs::read(&refused).expect("read").is_empty());
}

#[test]
fn field_appearance_cli_sets_reads_clears_and_refuses() {
    let file = temp_file("form-appearance.pdf", &fixture());
    let appearance = temp_file(
        "appearance.json",
        br#"{"background":[0.2,0.4,0.6],"border":[1,0,0],"rotation":270,"caption":"Go"}"#,
    );
    let out = temp_file("appearance-out.pdf", b"");
    let output = run(&[
        "set-field-appearance",
        file.to_str().expect("path"),
        "A",
        "--widget",
        "1",
        "--appearance",
        appearance.to_str().expect("path"),
        "--out",
        out.to_str().expect("path"),
    ]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let doc = Document::open(std::fs::read(&out).expect("read")).expect("opens");
    let read = doc.form_field_appearances().expect("reads");
    assert_eq!(
        read[0].widgets[0],
        WidgetAppearance {
            background: Some([0.2, 0.4, 0.6]),
            border: Some([1.0, 0.0, 0.0]),
            rotation: 270,
            caption: Some("Go".into()),
        }
    );
    assert_eq!(read[1].widgets[0], WidgetAppearance::default());

    let cleared = temp_file("appearance-clear.pdf", b"");
    let output = run(&[
        "clear-field-appearance",
        file.to_str().expect("path"),
        "A",
        "--widget",
        "1",
        "--out",
        cleared.to_str().expect("path"),
    ]);
    assert!(output.status.success());
    let doc = Document::open(std::fs::read(&cleared).expect("read")).expect("opens");
    assert_eq!(
        doc.form_field_appearances().expect("reads")[0].widgets[0],
        WidgetAppearance::default()
    );

    let bad = temp_file("appearance-bad.json", br#"{"rotation":45}"#);
    let refused = temp_file("appearance-refused.pdf", b"");
    let output = run(&[
        "set-field-appearance",
        file.to_str().expect("path"),
        "A",
        "--widget",
        "1",
        "--appearance",
        bad.to_str().expect("path"),
        "--out",
        refused.to_str().expect("path"),
    ]);
    assert!(!output.status.success());
    assert!(!refused.exists() || std::fs::read(&refused).expect("read").is_empty());
}

#[test]
fn optional_content_default_cli_sets_and_refuses() {
    let file = temp_file("form-layers.pdf", &fixture());
    let config = temp_file(
        "layers.json",
        br#"{"baseState":"OFF","on":["Layer B"],"off":["Layer A"]}"#,
    );
    let out = temp_file("layers-out.pdf", b"");
    let output = run(&[
        "set-optional-content-default",
        file.to_str().expect("path"),
        "--configuration",
        config.to_str().expect("path"),
        "--out",
        out.to_str().expect("path"),
    ]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let doc = Document::open(std::fs::read(&out).expect("read")).expect("opens");
    let content = doc.optional_content().expect("reads").expect("present");
    assert_eq!(content.base_state, OptionalContentBaseState::Off);
    assert!(!content.groups[0].visible_by_default);
    assert!(content.groups[1].visible_by_default);

    let layout_spec = temp_file(
        "layers-layout.json",
        br#"{"baseState":"ON","order":[["Layer B"],"Layer A"],"rbgroups":[["Layer A","Layer B"]],"locked":["Layer A"],"listMode":"VisiblePages"}"#,
    );
    let layout_out = temp_file("layers-layout-out.pdf", b"");
    let output = run(&[
        "set-optional-content-default",
        file.to_str().expect("path"),
        "--configuration",
        layout_spec.to_str().expect("path"),
        "--out",
        layout_out.to_str().expect("path"),
    ]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let doc = Document::open(std::fs::read(&layout_out).expect("read")).expect("opens");
    let layout = doc.optional_content_default_layout().expect("reads layout");
    let id_a = pdf2::ObjectId::new(9, 0);
    let id_b = pdf2::ObjectId::new(10, 0);
    assert_eq!(
        layout,
        pdf2::OptionalContentLayout {
            order: vec![
                pdf2::OcOrderEntry::Array(vec![pdf2::OcOrderEntry::Group(id_b)]),
                pdf2::OcOrderEntry::Group(id_a),
            ],
            rbgroups: vec![vec![id_a, id_b]],
            locked: vec![id_a],
            list_mode: pdf2::OptionalContentListMode::VisiblePages,
        }
    );
    let plain = temp_file(
        "layers-plain.json",
        br#"{"baseState":"ON","on":["Layer A"]}"#,
    );
    let preserved = temp_file("layers-preserved.pdf", b"");
    let output = run(&[
        "set-optional-content-default",
        layout_out.to_str().expect("path"),
        "--configuration",
        plain.to_str().expect("path"),
        "--out",
        preserved.to_str().expect("path"),
    ]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let doc = Document::open(std::fs::read(&preserved).expect("read")).expect("opens");
    assert_eq!(
        doc.optional_content_default_layout().expect("layout"),
        layout
    );
    let unknown_mode = temp_file(
        "layers-mode-bad.json",
        br#"{"on":["Layer A"],"listMode":"Odd"}"#,
    );
    let refused_mode = temp_file("layers-mode-refused.pdf", b"");
    let output = run(&[
        "set-optional-content-default",
        file.to_str().expect("path"),
        "--configuration",
        unknown_mode.to_str().expect("path"),
        "--out",
        refused_mode.to_str().expect("path"),
    ]);
    assert!(!output.status.success());
    assert!(!refused_mode.exists() || std::fs::read(&refused_mode).expect("read").is_empty());

    let bad = temp_file(
        "layers-bad.json",
        br#"{"on":["Layer A"],"off":["Layer A"]}"#,
    );
    let refused = temp_file("layers-refused.pdf", b"");
    let output = run(&[
        "set-optional-content-default",
        file.to_str().expect("path"),
        "--configuration",
        bad.to_str().expect("path"),
        "--out",
        refused.to_str().expect("path"),
    ]);
    assert!(!output.status.success());
    assert!(!refused.exists() || std::fs::read(&refused).expect("read").is_empty());
}
