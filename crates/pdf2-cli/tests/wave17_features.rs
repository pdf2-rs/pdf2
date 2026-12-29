use std::path::PathBuf;
use std::process::{Command, Output};

use pdf2::{
    Document, ObjectId, OptionalContentBaseState, OptionalContentCreatorInfo, OptionalContentUsage,
    OptionalContentUsageState,
};

fn binary() -> Command {
    Command::new(env!("CARGO_BIN_EXE_pdf2"))
}

fn temp_file(name: &str, bytes: &[u8]) -> PathBuf {
    let mut path = std::env::temp_dir();
    path.push(format!("pdf2-wave17-{}-{name}", std::process::id()));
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
        "<< /Type /Catalog /Pages 2 0 R /OCProperties 6 0 R >>",
        "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] >>",
        "<< /Type /OCG /Name (Existing) >>",
        "<< /OCGs [5 0 R] /D << /BaseState /ON /ON [5 0 R] >> >>",
    ])
}

fn run(args: &[&str]) -> Output {
    binary().args(args).output().expect("runs")
}

#[test]
fn document_organization_command_edits_parts_threads_groups_and_configs() {
    let file = temp_file("doc.pdf", &fixture());
    let first = temp_file(
        "first.json",
        br#"{
            "documentParts": [{"children":[{"children":[]},{}]}],
            "threads": [{"title":"Story","author":"Writer","beads":[{"page":1,"rect":[10,10,100,100]},{"page":2,"rect":[20,20,80,80]}]}],
            "optionalContentGroups": {"add":[{"name":"Layer A","intent":["Design"],"visible":false}]}
        }"#,
    );
    let out = temp_file("out1.pdf", b"");
    let output = run(&[
        "edit-document-organization",
        file.to_str().expect("path"),
        "--spec",
        first.to_str().expect("path"),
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
    assert_eq!(doc.document_parts().expect("parts").len(), 4);
    let threads = doc.article_threads().expect("threads");
    assert_eq!(threads.len(), 1);
    assert_eq!(threads[0].title.as_deref(), Some("Story"));
    assert_eq!(threads[0].beads.len(), 2);
    let groups = doc.optional_content_groups().expect("groups");
    assert_eq!(groups.len(), 2);
    let added = groups[1].id;
    assert_eq!(added.generation, 0);
    assert_eq!(groups[1].name.as_deref(), Some("Layer A"));
    assert!(!groups[1].visible_by_default);

    let second = temp_file(
        "second.json",
        format!(
            r#"{{"optionalContentGroups":{{"update":[{{"id":"{} {}","name":"Layer A2","intent":["View"],"visible":true}}]}},"optionalContentConfigurations":{{"configurations":[{{"name":"Light","baseState":"ON","on":["5 0"],"off":["{} {}"]}},{{"name":"Dark","baseState":"OFF","on":["{} {}"],"off":["5 0"]}}],"selected":"Light"}}}}"#,
            added.number, added.generation, added.number, added.generation, added.number, added.generation
        )
        .as_bytes(),
    );
    let out2 = temp_file("out2.pdf", b"");
    let output = run(&[
        "edit-document-organization",
        out.to_str().expect("path"),
        "--spec",
        second.to_str().expect("path"),
        "--out",
        out2.to_str().expect("path"),
    ]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let doc = Document::open(std::fs::read(&out2).expect("read")).expect("opens");
    let configs = doc
        .optional_content_configurations()
        .expect("configurations");
    assert_eq!(configs.len(), 2);
    assert_eq!(configs[0].name, "Light");
    assert_eq!(configs[0].base_state, OptionalContentBaseState::On);
    assert_eq!(configs[1].base_state, OptionalContentBaseState::Off);
    assert_eq!(
        doc.optional_content_selected_configuration()
            .expect("selected"),
        Some("Light".into())
    );
    let groups = doc.optional_content_groups().expect("groups");
    assert_eq!(groups[1].name.as_deref(), Some("Layer A2"));
    assert!(!groups[1].visible_by_default);

    let clear = temp_file(
        "clear.json",
        br#"{"documentParts":null,"threads":null,"optionalContentConfigurations":null}"#,
    );
    let out3 = temp_file("out3.pdf", b"");
    let output = run(&[
        "edit-document-organization",
        out2.to_str().expect("path"),
        "--spec",
        clear.to_str().expect("path"),
        "--out",
        out3.to_str().expect("path"),
    ]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let doc = Document::open(std::fs::read(&out3).expect("read")).expect("opens");
    assert!(doc.document_parts().expect("parts").is_empty());
    assert!(doc.article_threads().expect("threads").is_empty());
    assert!(
        doc.optional_content_configurations()
            .expect("configs")
            .is_empty()
    );
}

#[test]
fn document_organization_command_refuses_bad_specs_without_output() {
    let file = temp_file("bad-doc.pdf", &fixture());
    let bad = temp_file(
        "bad.json",
        br#"{"optionalContentGroups":{"add":[{"name":""}]}}"#,
    );
    let out = temp_file("bad-out.pdf", b"");
    let output = run(&[
        "edit-document-organization",
        file.to_str().expect("path"),
        "--spec",
        bad.to_str().expect("path"),
        "--out",
        out.to_str().expect("path"),
    ]);
    assert!(!output.status.success());
    assert!(!out.exists() || std::fs::read(&out).expect("read").is_empty());

    let unknown = temp_file("unknown.json", br#"{"bogus":1}"#);
    let output = run(&[
        "edit-document-organization",
        file.to_str().expect("path"),
        "--spec",
        unknown.to_str().expect("path"),
        "--out",
        out.to_str().expect("path"),
    ]);
    assert!(!output.status.success());
}
#[test]
fn layers_and_set_usage_round_trip_and_clear_usage() {
    let file = temp_file("usage-doc.pdf", &fixture());
    let output = run(&["layers", file.to_str().expect("path"), "--json"]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("\"layers\""), "{stdout}");
    assert!(stdout.contains("\"id\":\"5 0\""), "{stdout}");
    assert!(stdout.contains("\"name\":\"Existing\""), "{stdout}");
    assert!(stdout.contains("\"usage\":null"), "{stdout}");

    let spec = temp_file(
        "usage.json",
        br#"{
            "viewState": "OFF",
            "printState": "ON",
            "exportState": "OFF",
            "creatorInfo": {"creator": "Author App", "producer": "PDF Maker", "creationDate": "D:20261229120000Z"},
            "language": "en-US",
            "pageElement": "Figure 1"
        }"#,
    );
    let out = temp_file("usage-out.pdf", b"");
    let output = run(&[
        "set-optional-content-group-usage",
        file.to_str().expect("path"),
        "--id",
        "5 0",
        "--usage",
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
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("\"usage\":true"), "{stdout}");
    let doc = Document::open(std::fs::read(&out).expect("read")).expect("opens");
    let expected = OptionalContentUsage {
        view_state: OptionalContentUsageState::Off,
        print_state: OptionalContentUsageState::On,
        export_state: OptionalContentUsageState::Off,
        creator_info: Some(OptionalContentCreatorInfo {
            creator: "Author App".into(),
            producer: Some("PDF Maker".into()),
            creation_date: Some("D:20261229120000Z".into()),
        }),
        language: Some("en-US".into()),
        page_element: Some("Figure 1".into()),
    };
    assert_eq!(
        doc.optional_content_group_usage(ObjectId::new(5, 0))
            .expect("read usage"),
        Some(expected)
    );
    let groups = doc.optional_content_groups().expect("groups");
    assert_eq!(groups[0].name.as_deref(), Some("Existing"));
    assert!(!groups[0].visible_by_default, "View OFF hides the group");
    let dict = doc
        .get_object(ObjectId::new(5, 0))
        .expect("group")
        .as_dict()
        .cloned()
        .expect("dict");
    assert_eq!(
        dict.get(b"Type").and_then(pdf2::Object::as_name),
        Some(&b"OCG"[..])
    );

    let output = run(&["layers", out.to_str().expect("path"), "--json"]);
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("\"viewState\":\"OFF\""), "{stdout}");
    assert!(stdout.contains("\"creator\":\"Author App\""), "{stdout}");
    assert!(stdout.contains("\"language\":\"en-US\""), "{stdout}");
    assert!(stdout.contains("\"pageElement\":\"Figure 1\""), "{stdout}");
    assert!(stdout.contains("\"visibleByDefault\":false"), "{stdout}");

    let output = run(&["layers", out.to_str().expect("path")]);
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("layer 5 0: Existing"), "{stdout}");
    assert!(
        stdout.contains("usage: view=OFF print=ON export=OFF"),
        "{stdout}"
    );
    assert!(
        stdout.contains(
            "creatorInfo: creator=Author App producer=PDF Maker creationDate=D:20261229120000Z"
        ),
        "{stdout}"
    );
    assert!(stdout.contains("language: en-US"), "{stdout}");
    assert!(stdout.contains("pageElement: Figure 1"), "{stdout}");

    let cleared = temp_file("usage-cleared.pdf", b"");
    let output = run(&[
        "set-optional-content-group-usage",
        out.to_str().expect("path"),
        "--id",
        "5 0",
        "--clear",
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
        doc.optional_content_group_usage(ObjectId::new(5, 0))
            .expect("read cleared"),
        None
    );
    let groups = doc.optional_content_groups().expect("groups");
    assert_eq!(groups[0].name.as_deref(), Some("Existing"));
    assert!(groups[0].visible_by_default);
}

#[test]
fn set_usage_refuses_unknown_groups_states_and_oversized_text() {
    let file = temp_file("usage-bad.pdf", &fixture());
    let out = temp_file("usage-bad-out.pdf", b"");
    let usage = temp_file("usage-bad.json", br#"{"viewState":"ON"}"#);
    let bad_state = temp_file("usage-state.json", br#"{"viewState":"MAYBE"}"#);
    let oversized = temp_file(
        "usage-long.json",
        format!("{{\"language\":\"{}\"}}", "a".repeat(4097)).as_bytes(),
    );
    for (id, spec) in [("99 0", &usage), ("5 0", &bad_state), ("5 0", &oversized)] {
        let output = run(&[
            "set-optional-content-group-usage",
            file.to_str().expect("path"),
            "--id",
            id,
            "--usage",
            spec.to_str().expect("path"),
            "--out",
            out.to_str().expect("path"),
        ]);
        assert!(!output.status.success(), "id {id} spec {}", spec.display());
        assert!(!out.exists() || std::fs::read(&out).expect("read").is_empty());
    }
    let output = run(&[
        "set-optional-content-group-usage",
        file.to_str().expect("path"),
        "--id",
        "5 0",
        "--usage",
        usage.to_str().expect("path"),
        "--clear",
        "--out",
        out.to_str().expect("path"),
    ]);
    assert!(!output.status.success());
    let output = run(&["--help"]);
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("pdf2 layers <file>"), "{stdout}");
    assert!(
        stdout.contains("set-optional-content-group-usage"),
        "{stdout}"
    );
}

#[test]
fn document_organization_command_edits_configuration_layouts() {
    let file = temp_file(
        "layout-doc.pdf",
        &pdf(&[
            "<< /Type /Catalog /Pages 2 0 R /OCProperties 7 0 R >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] >>",
            "<< /Type /OCG /Name (Existing) >>",
            "<< /Type /OCG /Name (Second) >>",
            "<< /Type /OCG /Name (Third) >>",
            "<< /OCGs [4 0 R 5 0 R 6 0 R] /D << /BaseState /ON /ON [4 0 R] >> /Configs [] >>",
        ]),
    );
    let before = Document::open(std::fs::read(&file).expect("read")).expect("opens");
    let before_content = before.optional_content().expect("content");
    let spec = temp_file(
        "layout.json",
        br#"{
            "optionalContentConfigurations": {
                "configurations": [{
                    "name": "Light",
                    "baseState": "OFF",
                    "on": ["4 0"],
                    "off": ["5 0"],
                    "order": [["4 0", ["6 0"]], "5 0"],
                    "rbgroups": [["4 0", "6 0"]],
                    "locked": ["5 0"],
                    "listMode": "VisiblePages"
                }]
            }
        }"#,
    );
    let out = temp_file("layout-out.pdf", b"");
    let output = run(&[
        "edit-document-organization",
        file.to_str().expect("path"),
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
    let doc = Document::open(std::fs::read(&out).expect("read")).expect("opens output");
    let id4 = pdf2::ObjectId::new(4, 0);
    let id5 = pdf2::ObjectId::new(5, 0);
    let id6 = pdf2::ObjectId::new(6, 0);
    assert_eq!(
        doc.optional_content_configuration_layout("Light")
            .expect("layout"),
        pdf2::OptionalContentLayout {
            order: vec![
                pdf2::OcOrderEntry::Array(vec![
                    pdf2::OcOrderEntry::Group(id4),
                    pdf2::OcOrderEntry::Array(vec![pdf2::OcOrderEntry::Group(id6)]),
                ]),
                pdf2::OcOrderEntry::Group(id5),
            ],
            rbgroups: vec![vec![id4, id6]],
            locked: vec![id5],
            list_mode: pdf2::OptionalContentListMode::VisiblePages,
        }
    );
    let configs = doc.optional_content_configurations().expect("configs");
    assert_eq!(configs.len(), 1);
    assert_eq!(configs[0].name, "Light");
    assert_eq!(configs[0].base_state, OptionalContentBaseState::Off);
    assert_eq!(
        doc.optional_content_selected_configuration()
            .expect("selected"),
        None
    );
    assert_eq!(
        doc.optional_content().expect("content"),
        before_content,
        "/D visibility unchanged"
    );
}

#[test]
fn document_organization_command_refuses_bad_configuration_layouts() {
    let file = temp_file("layout-bad-doc.pdf", &fixture());
    let cases = [
        r#"{"optionalContentConfigurations":{"configurations":[{"name":"Bad","on":["5 0"],"listMode":"Odd"}]}}"#,
        r#"{"optionalContentConfigurations":{"configurations":[{"name":"Bad","on":["5 0"],"locked":["5 0","5 0"]}]}}"#,
        r#"{"optionalContentConfigurations":{"configurations":[{"name":"Bad","on":["5 0"],"order":["99 0"]}]}}"#,
        r#"{"optionalContentConfigurations":{"configurations":[{"name":"Bad","on":["5 0"],"rbgroups":[["5 0"],["5 0"]]}]}}"#,
    ];
    for (index, body) in cases.iter().enumerate() {
        let spec = temp_file(&format!("layout-bad-{index}.json"), body.as_bytes());
        let out = temp_file(&format!("layout-bad-out-{index}.pdf"), b"");
        let output = run(&[
            "edit-document-organization",
            file.to_str().expect("path"),
            "--spec",
            spec.to_str().expect("path"),
            "--out",
            out.to_str().expect("path"),
        ]);
        assert!(!output.status.success(), "case {index} should fail");
        assert!(!out.exists() || std::fs::read(&out).expect("read").is_empty());
    }
}
