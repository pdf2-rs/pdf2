use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

fn binary() -> Command {
    Command::new(env!("CARGO_BIN_EXE_pdf2"))
}

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures")
        .join(name)
}

struct Temp(PathBuf);

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn temp(suffix: &str) -> Temp {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let mut path = std::env::temp_dir();
    path.push(format!(
        "pdf2-cli-annotation-{}-{}-{suffix}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    Temp(path)
}

fn run(args: &[String]) -> std::process::Output {
    binary().args(args).output().expect("spawn pdf2")
}

fn success(output: &std::process::Output) {
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

fn pdf(objects: &[String]) -> Vec<u8> {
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

fn write_input(suffix: &str, bytes: &[u8]) -> Temp {
    let input = temp(suffix);
    std::fs::write(&input.0, bytes).expect("write input");
    input
}

fn blank_input() -> Temp {
    write_input(
        "blank.pdf",
        &pdf(&[
            "<< /Type /Catalog /Pages 2 0 R >>".into(),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] >>".into(),
        ]),
    )
}

fn annotated_two_pages() -> Temp {
    write_input(
        "annotated.pdf",
        &pdf(&[
            "<< /Type /Catalog /Pages 2 0 R >>".into(),
            "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>".into(),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Annots [5 0 R] >>".into(),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Annots [6 0 R] >>".into(),
            "<< /Type /Annot /Subtype /Square /Rect [10 10 20 20] >>".into(),
            "<< /Type /Annot /Subtype /Square /Rect [30 30 40 40] >>".into(),
        ]),
    )
}

fn path(temp: &Temp) -> String {
    temp.0.to_str().expect("utf-8 path").to_owned()
}

fn fixture_path(name: &str) -> String {
    fixture(name).to_str().expect("utf-8 path").to_owned()
}

#[test]
fn add_link_writes_uri_and_goto_destinations() {
    let input = fixture_path("calibration.pdf");
    let uri_out = temp("uri.pdf");
    let output = run(&[
        "add-link".into(),
        input.clone(),
        "--page".into(),
        "1".into(),
        "--rect".into(),
        "10".into(),
        "20".into(),
        "100".into(),
        "60".into(),
        "--uri".into(),
        "https://example.test/".into(),
        "--out".into(),
        path(&uri_out),
        "--json".into(),
    ]);
    success(&output);
    assert!(String::from_utf8_lossy(&output.stdout).contains("\"subtype\":\"Link\""));
    let saved = std::fs::read(&uri_out.0).expect("read output");
    let document = pdf2::Document::open(&saved[..]).expect("reopen");
    let page = document.page(0).expect("page 1");
    let links = document.links_on(&page).expect("links");
    assert_eq!(links.len(), 1);
    assert_eq!(links[0].rect, pdf2::Rect::new(10.0, 20.0, 100.0, 60.0));
    assert!(matches!(
        &links[0].action,
        pdf2::LinkAction::Uri(uri) if uri == "https://example.test/"
    ));

    let fit_out = temp("fit.pdf");
    let output = run(&[
        "add-link".into(),
        input.clone(),
        "--page".into(),
        "1".into(),
        "--rect".into(),
        "10".into(),
        "20".into(),
        "100".into(),
        "60".into(),
        "--dest-page".into(),
        "2".into(),
        "--out".into(),
        path(&fit_out),
    ]);
    success(&output);
    let saved = std::fs::read(&fit_out.0).expect("read output");
    let document = pdf2::Document::open(&saved[..]).expect("reopen");
    let page = document.page(0).expect("page 1");
    let links = document.links_on(&page).expect("links");
    assert_eq!(links.len(), 1);
    let pdf2::LinkAction::GoTo(destination) = &links[0].action else {
        panic!("expected GoTo: {:?}", links[0].action);
    };
    assert_eq!(destination.page, Some(1));
    assert_eq!(destination.kind, pdf2::DestinationKind::Fit);

    let xyz_out = temp("xyz.pdf");
    let output = run(&[
        "add-link".into(),
        input,
        "--page".into(),
        "1".into(),
        "--rect".into(),
        "10".into(),
        "20".into(),
        "100".into(),
        "60".into(),
        "--dest-page".into(),
        "2".into(),
        "--xyz".into(),
        "10".into(),
        "null".into(),
        "1.5".into(),
        "--out".into(),
        path(&xyz_out),
    ]);
    success(&output);
    let saved = std::fs::read(&xyz_out.0).expect("read output");
    let document = pdf2::Document::open(&saved[..]).expect("reopen");
    let annotations = document.annotations().expect("annotations");
    let id = annotations[0].1.id.expect("annotation id");
    let dict = document
        .get_object(id)
        .expect("annotation object")
        .as_dict()
        .cloned()
        .expect("annotation dict");
    let pdf2::Object::Array(dest) = dict.get(b"Dest").expect("/Dest") else {
        panic!("expected /Dest array");
    };
    assert!(matches!(dest.get(1), Some(pdf2::Object::Name(name)) if name.as_slice() == b"XYZ"));
    assert_eq!(dest.get(2), Some(&pdf2::Object::Real(10.0)));
    assert_eq!(dest.get(3), Some(&pdf2::Object::Null));
    assert_eq!(dest.get(4), Some(&pdf2::Object::Real(1.5)));
}

#[test]
fn add_annotation_writes_every_kind_and_property_flags() {
    let input = blank_input();
    let mut guards = vec![input];
    let mut current = path(&guards[0]);
    let cases: Vec<(&str, Vec<&str>)> = vec![
        (
            "highlight",
            vec![
                "--contents",
                "highlight note",
                "--color",
                "1",
                "0",
                "0",
                "--title",
                "Ada",
                "--subject",
                "Review",
                "--opacity",
                "0.5",
            ],
        ),
        ("underline", vec![]),
        ("strikeout", vec![]),
        ("text", vec!["--contents", "sticky note"]),
        ("freetext", vec!["--contents", "Hello PDF"]),
        ("square", vec!["--contents", "box"]),
        ("circle", vec!["--color", "0", "1", "0"]),
        ("line", vec!["--color", "0.2", "0.3", "0.4"]),
    ];
    for (kind, extra) in &cases {
        let out = temp(&format!("{kind}.pdf"));
        let mut args = vec![
            "add-annotation".to_owned(),
            current.clone(),
            "--page".to_owned(),
            "1".to_owned(),
            "--kind".to_owned(),
            (*kind).to_owned(),
            "--rect".to_owned(),
            "10".to_owned(),
            "20".to_owned(),
            "100".to_owned(),
            "120".to_owned(),
        ];
        args.extend(extra.iter().map(|value| (*value).to_owned()));
        args.push("--out".to_owned());
        args.push(path(&out));
        if *kind == "highlight" {
            args.push("--json".to_owned());
        }
        let output = run(&args);
        success(&output);
        if *kind == "highlight" {
            assert!(String::from_utf8_lossy(&output.stdout).contains("\"subtype\":\"Highlight\""));
        }
        current = path(&out);
        guards.push(out);
    }
    let saved = std::fs::read(&current).expect("read output");
    let document = pdf2::Document::open(&saved[..]).expect("reopen");
    let annotations = document.annotations().expect("annotations");
    let subtypes: Vec<&str> = annotations
        .iter()
        .map(|(_, annotation)| annotation.subtype.as_str())
        .collect();
    assert_eq!(
        subtypes,
        vec![
            "Highlight",
            "Underline",
            "StrikeOut",
            "Text",
            "FreeText",
            "Square",
            "Circle",
            "Line"
        ]
    );
    let details = document.page_annotation_details(0).expect("details");
    assert_eq!(details[0].contents.as_deref(), Some("highlight note"));
    assert_eq!(details[0].title.as_deref(), Some("Ada"));
    assert_eq!(details[0].subject.as_deref(), Some("Review"));
    assert!((details[0].opacity - 0.5).abs() < 1e-9);
    assert_eq!(details[0].colour, vec![1.0, 0.0, 0.0]);
    assert_eq!(details[4].contents.as_deref(), Some("Hello PDF"));
    assert_eq!(details[5].contents.as_deref(), Some("box"));
    assert_eq!(details[7].colour, vec![0.2, 0.3, 0.4]);
}

#[test]
fn remove_and_clear_annotations_round_trip() {
    let input = fixture_path("annotations.pdf");
    let out = temp("removed.pdf");
    let output = run(&[
        "remove-annotation".into(),
        input.clone(),
        "--page".into(),
        "1".into(),
        "--index".into(),
        "2".into(),
        "--out".into(),
        path(&out),
        "--json".into(),
    ]);
    success(&output);
    assert!(String::from_utf8_lossy(&output.stdout).contains("\"index\":2"));
    let saved = std::fs::read(&out.0).expect("read output");
    let document = pdf2::Document::open(&saved[..]).expect("reopen");
    let remaining = document.page_annotation_details(0).expect("details");
    assert_eq!(remaining.len(), 2);
    assert!(remaining.iter().all(|entry| entry.subtype == "Square"));

    let page_out = temp("clear-page.pdf");
    let output = run(&[
        "clear-annotations".into(),
        input,
        "--page".into(),
        "1".into(),
        "--out".into(),
        path(&page_out),
    ]);
    success(&output);
    let saved = std::fs::read(&page_out.0).expect("read output");
    let document = pdf2::Document::open(&saved[..]).expect("reopen");
    assert!(document.annotations().expect("annotations").is_empty());

    let two_pages = annotated_two_pages();
    let all_out = temp("clear-all.pdf");
    let output = run(&[
        "clear-annotations".into(),
        path(&two_pages),
        "--all".into(),
        "--out".into(),
        path(&all_out),
    ]);
    success(&output);
    let saved = std::fs::read(&all_out.0).expect("read output");
    let document = pdf2::Document::open(&saved[..]).expect("reopen");
    assert_eq!(document.page_count().expect("pages"), 2);
    assert!(document.annotations().expect("annotations").is_empty());
}

#[test]
fn annotation_commands_round_trip_an_encrypted_document_with_password() {
    let input = fixture_path("encrypted-r6.pdf");
    let link_out = temp("encrypted-link.pdf");
    let output = run(&[
        "add-link".into(),
        input.clone(),
        "--page".into(),
        "1".into(),
        "--rect".into(),
        "10".into(),
        "10".into(),
        "50".into(),
        "50".into(),
        "--uri".into(),
        "https://example.test/secret".into(),
        "--password".into(),
        "user".into(),
        "--out".into(),
        path(&link_out),
    ]);
    success(&output);
    let saved = std::fs::read(&link_out.0).expect("read output");
    let document = pdf2::Document::open_with_password(saved, b"user").expect("reopen encrypted");
    let page = document.page(0).expect("page 1");
    let links = document.links_on(&page).expect("links");
    let uri = "https://example.test/secret";
    assert!(
        links
            .iter()
            .any(|link| matches!(&link.action, pdf2::LinkAction::Uri(value) if value == uri))
    );

    let refused = temp("wrong-password.pdf");
    let output = run(&[
        "add-link".into(),
        input,
        "--page".into(),
        "1".into(),
        "--rect".into(),
        "10".into(),
        "10".into(),
        "50".into(),
        "50".into(),
        "--uri".into(),
        "https://example.test/secret".into(),
        "--password".into(),
        "wrong".into(),
        "--out".into(),
        path(&refused),
    ]);
    assert_eq!(output.status.code(), Some(2));
    assert!(!refused.0.exists());
}

fn refused(input: &str, command: &[&str], code: i32) {
    let out = temp("refused.pdf");
    let mut args = vec![command[0].to_owned(), input.to_owned()];
    args.extend(command[1..].iter().map(|value| (*value).to_owned()));
    args.push("--out".to_owned());
    args.push(path(&out));
    let output = binary().args(&args).output().expect("spawn pdf2");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(
        output.status.code(),
        Some(code),
        "args {args:?} gave {stderr}"
    );
    assert!(!out.0.exists(), "output written for {args:?}");
    assert!(stderr.contains("error:"), "missing error prefix: {stderr}");
}

#[test]
fn annotation_commands_refuse_bad_arguments_without_writing() {
    let input = blank_input();
    let file = path(&input);
    let add = [
        "add-annotation",
        "--page",
        "1",
        "--kind",
        "highlight",
        "--rect",
        "10",
        "20",
        "100",
        "120",
    ];
    let mut bad_rect = add.to_vec();
    bad_rect.extend(["--rect", "10", "20"]);
    refused(&file, &bad_rect, 1);
    let mut zero_width = add.to_vec();
    zero_width[8] = "10";
    refused(&file, &zero_width, 1);
    let mut bad_color = add.to_vec();
    bad_color.extend(["--color", "1.5", "0", "0"]);
    refused(&file, &bad_color, 1);
    let mut bad_opacity = add.to_vec();
    bad_opacity.extend(["--opacity", "2"]);
    refused(&file, &bad_opacity, 1);
    let mut bad_kind = add.to_vec();
    bad_kind[4] = "stamp";
    refused(&file, &bad_kind, 1);
    let mut bad_page = add.to_vec();
    bad_page[2] = "0";
    refused(&file, &bad_page, 1);
    let mut missing_page = add.to_vec();
    missing_page[2] = "99";
    refused(&file, &missing_page, 2);
    let mut unknown = add.to_vec();
    unknown.extend(["--bogus"]);
    refused(&file, &unknown, 1);
    let mut equal_line = add.to_vec();
    equal_line[4] = "line";
    equal_line[8] = "10";
    equal_line[9] = "20";
    refused(&file, &equal_line, 1);

    let link = ["add-link", "--page", "1", "--rect", "10", "20", "100", "60"];
    let mut both = link.to_vec();
    both.extend(["--uri", "https://example.test/", "--dest-page", "1"]);
    refused(&file, &both, 1);
    refused(&file, &link, 1);
    let mut fit_xyz = link.to_vec();
    fit_xyz.extend(["--dest-page", "1", "--fit", "--xyz", "1", "2", "3"]);
    refused(&file, &fit_xyz, 1);
    let mut missing_target_page = link.to_vec();
    missing_target_page.extend(["--dest-page", "99"]);
    refused(&file, &missing_target_page, 2);

    refused(
        &file,
        &["remove-annotation", "--page", "1", "--index", "0"],
        1,
    );
    refused(
        &file,
        &["remove-annotation", "--page", "1", "--index", "99"],
        2,
    );
    refused(&file, &["clear-annotations"], 1);
    refused(&file, &["clear-annotations", "--page", "1", "--all"], 1);
    refused(&file, &["clear-annotations", "--page", "99"], 2);
}
