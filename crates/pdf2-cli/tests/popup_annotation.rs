use std::path::PathBuf;
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};

use pdf2::{Document, Object, ObjectId};

fn binary() -> Command {
    Command::new(env!("CARGO_BIN_EXE_pdf2"))
}

fn temp_file(name: &str, bytes: &[u8]) -> PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let mut path = std::env::temp_dir();
    path.push(format!(
        "pdf2-popup-{}-{}-{name}",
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

fn annotated() -> Vec<u8> {
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Annots [4 0 R] >>",
        "<< /Type /Annot /Subtype /Square /Rect [10 10 60 60] >>",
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
fn add_annotation_popup_round_trips_with_reciprocal_links() {
    let input = temp_file("annotated.pdf", &annotated());
    let out = temp_file("popup.pdf", b"");
    std::fs::remove_file(&out).expect("remove placeholder");
    let output = run(&[
        "add-annotation",
        input.to_str().expect("path"),
        "--page",
        "1",
        "--kind",
        "popup",
        "--parent",
        "1",
        "--rect",
        "70",
        "10",
        "190",
        "80",
        "--open",
        "--out",
        out.to_str().expect("path"),
        "--json",
    ]);
    success(&output);
    let saved = std::fs::read(&out).expect("read output");
    let document = Document::open(&saved[..]).expect("reopen");
    let popups = document.page_annotation_popups(0).expect("popups");
    assert_eq!(popups.len(), 2);
    let parent = popups[0].as_ref().expect("parent link");
    assert_eq!(parent.popup_index, Some(1));
    let popup = popups[1].as_ref().expect("popup link");
    assert_eq!(popup.parent_index, Some(0));
    assert_eq!(popup.parent, Some(ObjectId::new(4, 0)));
    assert_eq!(parent.popup, Some(ObjectId::new(5, 0)));
    let popup_id = parent.popup.expect("popup id");
    let dict = document
        .get_object(popup_id)
        .expect("popup object")
        .as_dict()
        .cloned()
        .expect("popup dictionary");
    assert_eq!(dict.get(b"Subtype"), Some(&Object::name("Popup")));
    assert_eq!(dict.get(b"Open"), Some(&Object::Boolean(true)));

    let closed_out = temp_file("closed.pdf", b"");
    std::fs::remove_file(&closed_out).expect("remove placeholder");
    let output = run(&[
        "add-annotation",
        input.to_str().expect("path"),
        "--page",
        "1",
        "--kind",
        "popup",
        "--parent",
        "1",
        "--rect",
        "70",
        "10",
        "190",
        "80",
        "--out",
        closed_out.to_str().expect("path"),
    ]);
    success(&output);
    let saved = std::fs::read(&closed_out).expect("read output");
    let document = Document::open(&saved[..]).expect("reopen");
    let links = document.page_annotation_popups(0).expect("popups");
    let popup_id = links[0]
        .as_ref()
        .and_then(|links| links.popup)
        .expect("popup id");
    let dict = document
        .get_object(popup_id)
        .expect("popup object")
        .as_dict()
        .cloned()
        .expect("popup dictionary");
    assert_eq!(dict.get(b"Open"), Some(&Object::Boolean(false)));
}

#[test]
fn add_annotation_popup_refuses_bad_options_and_parents() {
    let input = temp_file("annotated.pdf", &annotated());
    let file = input.to_str().expect("path");
    let base = [
        "add-annotation",
        file,
        "--page",
        "1",
        "--kind",
        "popup",
        "--rect",
        "70",
        "10",
        "190",
        "80",
    ];
    refused(&base, 1);

    let mut wrong_kind = base.to_vec();
    wrong_kind[5] = "square";
    wrong_kind.extend(["--parent", "1"]);
    refused(&wrong_kind, 1);

    let mut zero_parent = base.to_vec();
    zero_parent.extend(["--parent", "0"]);
    refused(&zero_parent, 1);

    let mut out_of_range = base.to_vec();
    out_of_range.extend(["--parent", "9"]);
    refused(&out_of_range, 2);

    let popup_out = temp_file("popup.pdf", b"");
    std::fs::remove_file(&popup_out).expect("remove placeholder");
    let output = run(&[
        "add-annotation",
        file,
        "--page",
        "1",
        "--kind",
        "popup",
        "--parent",
        "1",
        "--rect",
        "70",
        "10",
        "190",
        "80",
        "--out",
        popup_out.to_str().expect("path"),
    ]);
    success(&output);
    let popup_file = popup_out.to_str().expect("path");

    refused(
        &[
            "add-annotation",
            popup_file,
            "--page",
            "1",
            "--kind",
            "popup",
            "--parent",
            "1",
            "--rect",
            "70",
            "10",
            "190",
            "80",
        ],
        2,
    );
    refused(
        &[
            "add-annotation",
            popup_file,
            "--page",
            "1",
            "--kind",
            "popup",
            "--parent",
            "2",
            "--rect",
            "70",
            "10",
            "190",
            "80",
        ],
        2,
    );
}
