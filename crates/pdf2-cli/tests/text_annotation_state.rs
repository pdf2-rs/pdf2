use std::path::PathBuf;
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};

use pdf2::{Document, Object, Rect, TextAnnotationState};

fn binary() -> Command {
    Command::new(env!("CARGO_BIN_EXE_pdf2"))
}

fn temp_file(name: &str, bytes: &[u8]) -> PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let mut path = std::env::temp_dir();
    path.push(format!(
        "pdf2-text-state-{}-{}-{name}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::write(&path, bytes).expect("write file");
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

fn blank() -> Vec<u8> {
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] >>",
    ])
}

fn annotated() -> Vec<u8> {
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Annots [4 0 R 5 0 R] >>",
        "<< /Type /Annot /Subtype /Text /Rect [10 10 50 50] /Contents (Sticky) >>",
        "<< /Type /Annot /Subtype /Square /Rect [100 10 150 60] >>",
    ])
}

fn run(args: &[&str]) -> Output {
    binary().args(args).output().expect("runs")
}

fn success(output: &Output) {
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

fn refused(args: &[&str], code: i32) {
    let out = temp_file("refused.pdf", b"");
    std::fs::remove_file(&out).expect("remove placeholder");
    let mut all = args.to_vec();
    all.push("--out");
    all.push(out.to_str().expect("path"));
    let output = run(&all);
    assert_eq!(
        output.status.code(),
        Some(code),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(!out.exists(), "output written for {all:?}");
}

#[test]
fn add_annotation_text_icon_open_and_properties_round_trip() {
    let input = temp_file("blank.pdf", &blank());
    let out = temp_file("text.pdf", b"");
    std::fs::remove_file(&out).expect("remove placeholder");
    let output = run(&[
        "add-annotation",
        input.to_str().expect("path"),
        "--page",
        "1",
        "--kind",
        "text",
        "--rect",
        "10",
        "20",
        "100",
        "120",
        "--contents",
        "sticky",
        "--icon",
        "Comment",
        "--open",
        "--title",
        "Ada",
        "--subject",
        "Review",
        "--opacity",
        "0.5",
        "--out",
        out.to_str().expect("path"),
        "--json",
    ]);
    success(&output);
    let saved = std::fs::read(&out).expect("read output");
    let document = Document::open(&saved[..]).expect("reopen");
    assert_eq!(
        document.page_text_annotation_states(0).expect("states"),
        vec![Some(TextAnnotationState {
            icon: String::from("Comment"),
            open: true,
        })]
    );
    let details = document.page_annotation_details(0).expect("details");
    assert_eq!(details[0].contents.as_deref(), Some("sticky"));
    assert_eq!(details[0].title.as_deref(), Some("Ada"));
    assert_eq!(details[0].subject.as_deref(), Some("Review"));
    assert!((details[0].opacity - 0.5).abs() < 1e-9);
    let id = details[0].id.expect("annotation id");
    let dict = document
        .get_object(id)
        .expect("annot object")
        .as_dict()
        .cloned()
        .expect("annot dict");
    assert_eq!(dict.get(b"Name"), Some(&Object::name("Comment")));
    assert_eq!(dict.get(b"Open"), Some(&Object::Boolean(true)));
    assert!(dict.get(b"AP").is_some());
    assert_eq!(
        dict.get(b"Rect")
            .and_then(|value| value.as_array().map(|_| ())),
        Some(())
    );

    let default_out = temp_file("default.pdf", b"");
    std::fs::remove_file(&default_out).expect("remove placeholder");
    let output = run(&[
        "add-annotation",
        input.to_str().expect("path"),
        "--page",
        "1",
        "--kind",
        "text",
        "--rect",
        "10",
        "20",
        "100",
        "120",
        "--contents",
        "plain",
        "--out",
        default_out.to_str().expect("path"),
    ]);
    success(&output);
    let saved = std::fs::read(&default_out).expect("read output");
    let document = Document::open(&saved[..]).expect("reopen");
    assert_eq!(
        document.page_text_annotation_states(0).expect("states"),
        vec![Some(TextAnnotationState::default())]
    );
}

#[test]
fn add_annotation_text_refuses_bad_icon_and_non_text_options() {
    let input = temp_file("blank.pdf", &blank());
    let file = input.to_str().expect("path");
    let base = [
        "add-annotation",
        file,
        "--page",
        "1",
        "--kind",
        "text",
        "--rect",
        "10",
        "20",
        "100",
        "120",
    ];
    let mut bad_icon = base.to_vec();
    bad_icon.extend(["--icon", "Bogus"]);
    refused(&bad_icon, 1);
    let mut non_text = base.to_vec();
    non_text[5] = "square";
    non_text.extend(["--icon", "Comment"]);
    refused(&non_text, 1);
    let mut non_text_open = base.to_vec();
    non_text_open[5] = "square";
    non_text_open.push("--open");
    refused(&non_text_open, 1);
}

#[test]
fn set_annotation_properties_text_state_sets_clears_and_refuses() {
    let input = temp_file("annotated.pdf", &annotated());
    let file = input.to_str().expect("path");
    let spec = temp_file(
        "state.json",
        br#"{"textState":{"icon":"Help","open":true}}"#,
    );
    let out = temp_file("set.pdf", b"");
    std::fs::remove_file(&out).expect("remove placeholder");
    let output = run(&[
        "set-annotation-properties",
        file,
        "--page",
        "1",
        "--annotation",
        "1",
        "--spec",
        spec.to_str().expect("path"),
        "--out",
        out.to_str().expect("path"),
    ]);
    success(&output);
    let saved = std::fs::read(&out).expect("read output");
    let document = Document::open(&saved[..]).expect("reopen");
    assert_eq!(
        document.page_text_annotation_states(0).expect("states"),
        vec![
            Some(TextAnnotationState {
                icon: String::from("Help"),
                open: true,
            }),
            None,
        ]
    );
    let details = document.page_annotation_details(0).expect("details");
    assert_eq!(details[0].contents.as_deref(), Some("Sticky"));
    assert_eq!(details[0].rect, Rect::new(10.0, 10.0, 50.0, 50.0));

    let clear_spec = temp_file("clear.json", br#"{"textState":null}"#);
    let cleared_out = temp_file("cleared.pdf", b"");
    std::fs::remove_file(&cleared_out).expect("remove placeholder");
    let output = run(&[
        "set-annotation-properties",
        out.to_str().expect("path"),
        "--page",
        "1",
        "--annotation",
        "1",
        "--spec",
        clear_spec.to_str().expect("path"),
        "--out",
        cleared_out.to_str().expect("path"),
    ]);
    success(&output);
    let saved = std::fs::read(&cleared_out).expect("read output");
    let document = Document::open(&saved[..]).expect("reopen");
    assert_eq!(
        document.page_text_annotation_states(0).expect("states"),
        vec![Some(TextAnnotationState::default()), None]
    );
    let id = document.page_annotation_details(0).expect("details")[0]
        .id
        .expect("annotation id");
    let dict = document
        .get_object(id)
        .expect("annot object")
        .as_dict()
        .cloned()
        .expect("annot dict");
    assert!(dict.get(b"Name").is_none());
    assert!(dict.get(b"Open").is_none());
    assert!(dict.get(b"Contents").is_some());

    let non_text_spec = temp_file(
        "non-text.json",
        br#"{"textState":{"icon":"Comment","open":true}}"#,
    );
    let refused_out = temp_file("non-text.pdf", b"");
    std::fs::remove_file(&refused_out).expect("remove placeholder");
    let output = run(&[
        "set-annotation-properties",
        file,
        "--page",
        "1",
        "--annotation",
        "2",
        "--spec",
        non_text_spec.to_str().expect("path"),
        "--out",
        refused_out.to_str().expect("path"),
    ]);
    assert_eq!(output.status.code(), Some(2));
    assert!(!refused_out.exists());

    let bad_icon_spec = temp_file("bad-icon.json", br#"{"textState":{"icon":"Bogus"}}"#);
    let refused_out = temp_file("bad-icon.pdf", b"");
    std::fs::remove_file(&refused_out).expect("remove placeholder");
    let output = run(&[
        "set-annotation-properties",
        file,
        "--page",
        "1",
        "--annotation",
        "1",
        "--spec",
        bad_icon_spec.to_str().expect("path"),
        "--out",
        refused_out.to_str().expect("path"),
    ]);
    assert_eq!(output.status.code(), Some(2));
    assert!(!refused_out.exists());
}
