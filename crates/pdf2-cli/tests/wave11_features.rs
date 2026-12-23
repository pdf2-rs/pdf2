use std::path::PathBuf;
use std::process::{Command, Output};

use pdf2::{AnnotationReply, ChoiceOption, Collection, ObjectId, ReplyKind};

fn binary() -> Command {
    Command::new(env!("CARGO_BIN_EXE_pdf2"))
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn temp_file(name: &str, bytes: &[u8]) -> PathBuf {
    let mut path = std::env::temp_dir();
    path.push(format!("pdf2-wave11-{}-{name}", std::process::id()));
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

fn two_page_pdf() -> Vec<u8> {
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
fn additional_actions_cli_sets_reads_clears_and_refuses() {
    let file = temp_file("aa.pdf", &two_page_pdf());
    let catalog = temp_file(
        "catalog-aa.json",
        br#"{"willClose":{"action":"uri","target":"https://example.com/close"},"willSave":{"action":"named","name":"Save"},"willPrint":{"action":"goto","page":1,"kind":"fit"}}"#,
    );
    let out = temp_file("aa-catalog.pdf", b"");
    let output = run(&[
        "set-additional-actions",
        file.to_str().expect("path"),
        "--actions",
        catalog.to_str().expect("path"),
        "--out",
        out.to_str().expect("path"),
        "--json",
    ]);
    assert!(output.status.success(), "{}", stdout(&output));
    let doc = pdf2::Document::open(std::fs::read(&out).expect("read")).expect("opens");
    let read = doc
        .catalog_additional_actions()
        .expect("reads")
        .expect("present");
    assert_eq!(
        read.will_close,
        Some(pdf2::Action::Uri("https://example.com/close".into()))
    );
    assert_eq!(read.will_save, Some(pdf2::Action::Named("Save".into())));
    assert!(read.will_print.is_some());

    let page = temp_file(
        "page-aa.json",
        br#"{"open":{"action":"launch","file":"viewer.exe"}}"#,
    );
    let page_out = temp_file("aa-page.pdf", b"");
    let output = run(&[
        "set-additional-actions",
        file.to_str().expect("path"),
        "--page",
        "1",
        "--actions",
        page.to_str().expect("path"),
        "--out",
        page_out.to_str().expect("path"),
    ]);
    assert!(output.status.success(), "{}", stdout(&output));
    let doc = pdf2::Document::open(std::fs::read(&page_out).expect("read")).expect("opens");
    assert_eq!(
        doc.page_additional_actions(0)
            .expect("reads")
            .expect("present")
            .open,
        Some(pdf2::Action::Launch {
            file: "viewer.exe".into(),
        })
    );

    let cleared = temp_file("aa-cleared.pdf", b"");
    let output = run(&[
        "clear-additional-actions",
        page_out.to_str().expect("path"),
        "--page",
        "1",
        "--out",
        cleared.to_str().expect("path"),
    ]);
    assert!(output.status.success(), "{}", stdout(&output));
    let doc = pdf2::Document::open(std::fs::read(&cleared).expect("read")).expect("opens");
    assert_eq!(doc.page_additional_actions(0).expect("reads"), None);

    let bad = temp_file(
        "bad-aa.json",
        br#"{"willClose":{"action":"other","target":"x"}}"#,
    );
    let missing = temp_file("never-aa.pdf", b"unchanged");
    let status = run(&[
        "set-additional-actions",
        file.to_str().expect("path"),
        "--actions",
        bad.to_str().expect("path"),
        "--out",
        missing.to_str().expect("path"),
    ])
    .status;
    assert!(!status.success(), "an unmodelled action must be refused");
    assert_eq!(
        std::fs::read(&missing).expect("read"),
        b"unchanged",
        "a refused update must not touch --out"
    );
}

#[test]
fn collection_cli_sets_reads_clears_and_refuses() {
    let file = temp_file("collection.pdf", &two_page_pdf());
    let collection = temp_file(
        "collection.json",
        br#"{"view":"D","sort":{"key":"Title","ascending":true},"fields":[{"name":"Title","subtype":"S","order":0},{"name":"Created","subtype":"D","order":1,"readOnly":true}]}"#,
    );
    let out = temp_file("collection-out.pdf", b"");
    let output = run(&[
        "set-collection",
        file.to_str().expect("path"),
        "--collection",
        collection.to_str().expect("path"),
        "--out",
        out.to_str().expect("path"),
        "--json",
    ]);
    assert!(output.status.success(), "{}", stdout(&output));
    let doc = pdf2::Document::open(std::fs::read(&out).expect("read")).expect("opens");
    let read = doc.collection().expect("reads").expect("present");
    assert_eq!(
        read,
        Collection {
            view: Some("D".into()),
            sort: Some(pdf2::CollectionSort {
                key: "Title".into(),
                ascending: true,
            }),
            fields: vec![
                pdf2::CollectionField {
                    name: "Title".into(),
                    subtype: "S".into(),
                    order: Some(0),
                    read_only: false,
                    hidden: false,
                    editable: false,
                },
                pdf2::CollectionField {
                    name: "Created".into(),
                    subtype: "D".into(),
                    order: Some(1),
                    read_only: true,
                    hidden: false,
                    editable: false,
                },
            ],
        }
    );
    let listed = run(&["collection", out.to_str().expect("path"), "--json"]);
    assert!(listed.status.success(), "{}", stdout(&listed));
    assert!(stdout(&listed).contains("\"sort\":{\"key\":\"Title\""));
    assert!(stdout(&listed).contains("\"readOnly\":true"));

    let cleared = temp_file("collection-cleared.pdf", b"");
    let output = run(&[
        "clear-collection",
        out.to_str().expect("path"),
        "--out",
        cleared.to_str().expect("path"),
    ]);
    assert!(output.status.success(), "{}", stdout(&output));
    let doc = pdf2::Document::open(std::fs::read(&cleared).expect("read")).expect("opens");
    assert_eq!(doc.collection().expect("reads"), None);

    let bad = temp_file("bad-collection.json", br#"{"view":"Q"}"#);
    let missing = temp_file("never-collection.pdf", b"unchanged");
    let status = run(&[
        "set-collection",
        file.to_str().expect("path"),
        "--collection",
        bad.to_str().expect("path"),
        "--out",
        missing.to_str().expect("path"),
    ])
    .status;
    assert!(!status.success(), "an unknown view must be refused");
    assert_eq!(std::fs::read(&missing).expect("read"), b"unchanged");
}

fn annotations_pdf() -> Vec<u8> {
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R 5 0 R] >>",
        "<< /Type /Annot /Subtype /Text /Rect [0 0 10 10] >>",
        "<< /Type /Annot /Subtype /Text /Rect [10 0 20 10] >>",
    ])
}

#[test]
fn annotation_reply_cli_threads_clears_and_refuses_cycles() {
    let file = temp_file("reply.pdf", &annotations_pdf());
    let out = temp_file("reply-out.pdf", b"");
    let output = run(&[
        "set-annotation-reply",
        file.to_str().expect("path"),
        "--page",
        "1",
        "--annotation",
        "2",
        "--target",
        "1",
        "--type",
        "group",
        "--out",
        out.to_str().expect("path"),
    ]);
    assert!(output.status.success(), "{}", stdout(&output));
    let doc = pdf2::Document::open(std::fs::read(&out).expect("read")).expect("opens");
    let replies = doc.page_annotation_replies(0).expect("reads");
    assert_eq!(
        replies[1],
        Some(AnnotationReply {
            target: ObjectId::new(4, 0),
            target_index: Some(0),
            kind: ReplyKind::Group,
        })
    );

    let missing = temp_file("never-reply.pdf", b"unchanged");
    let status = run(&[
        "set-annotation-reply",
        out.to_str().expect("path"),
        "--page",
        "1",
        "--annotation",
        "1",
        "--target",
        "2",
        "--out",
        missing.to_str().expect("path"),
    ])
    .status;
    assert!(!status.success(), "a reply cycle must be refused");
    assert_eq!(std::fs::read(&missing).expect("read"), b"unchanged");

    let cleared = temp_file("reply-cleared.pdf", b"");
    let output = run(&[
        "clear-annotation-reply",
        out.to_str().expect("path"),
        "--page",
        "1",
        "--annotation",
        "2",
        "--out",
        cleared.to_str().expect("path"),
    ]);
    assert!(output.status.success(), "{}", stdout(&output));
    let doc = pdf2::Document::open(std::fs::read(&cleared).expect("read")).expect("opens");
    assert_eq!(doc.page_annotation_replies(0).expect("reads")[1], None);
}

fn choice_pdf() -> Vec<u8> {
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /AcroForm 5 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [6 0 R] >>",
        "<< >>",
        "<< /Fields [6 0 R] /DA (/Helv 12 Tf 0 g) >>",
        "<< /Type /Annot /Subtype /Widget /T (Country) /FT /Ch /Rect [0 0 100 20] /Opt [(Alpha) (Beta)] >>",
    ])
}

#[test]
fn field_options_cli_writes_and_clears_choices() {
    let file = temp_file("options.pdf", &choice_pdf());
    let options = temp_file(
        "options.json",
        br#"["Alpha",{"export":"DE","display":"Germany"}]"#,
    );
    let out = temp_file("options-out.pdf", b"");
    let output = run(&[
        "set-field-options",
        file.to_str().expect("path"),
        "Country",
        "--options",
        options.to_str().expect("path"),
        "--out",
        out.to_str().expect("path"),
        "--json",
    ]);
    assert!(output.status.success(), "{}", stdout(&output));
    let doc = pdf2::Document::open(std::fs::read(&out).expect("read")).expect("opens");
    let field = pdf2::field(&doc, "Country")
        .expect("reads")
        .expect("present");
    assert_eq!(
        field.choices(&doc).expect("choices"),
        vec![
            ChoiceOption {
                export: "Alpha".into(),
                display: "Alpha".into(),
            },
            ChoiceOption {
                export: "DE".into(),
                display: "Germany".into(),
            },
        ]
    );

    let cleared = temp_file("options-cleared.pdf", b"");
    let output = run(&[
        "clear-field-options",
        out.to_str().expect("path"),
        "Country",
        "--out",
        cleared.to_str().expect("path"),
    ]);
    assert!(output.status.success(), "{}", stdout(&output));
    let doc = pdf2::Document::open(std::fs::read(&cleared).expect("read")).expect("opens");
    let field = pdf2::field(&doc, "Country")
        .expect("reads")
        .expect("present");
    assert!(field.choices(&doc).expect("choices").is_empty());

    let bad = temp_file("bad-options.json", br#"[{"export":""}]"#);
    let missing = temp_file("never-options.pdf", b"unchanged");
    let status = run(&[
        "set-field-options",
        file.to_str().expect("path"),
        "Country",
        "--options",
        bad.to_str().expect("path"),
        "--out",
        missing.to_str().expect("path"),
    ])
    .status;
    assert!(!status.success(), "an empty export value must be refused");
    assert_eq!(std::fs::read(&missing).expect("read"), b"unchanged");
}
