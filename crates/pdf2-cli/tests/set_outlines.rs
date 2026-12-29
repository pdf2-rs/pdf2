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
        "pdf2-cli-set-outlines-{}-{}-{suffix}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    Temp(path)
}

fn three_pages() -> Vec<u8> {
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R 4 0 R 5 0 R] /Count 3 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 200] >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 200] >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 200] >>",
    ];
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

fn input_pdf() -> Temp {
    let input = temp("input.pdf");
    std::fs::write(&input.0, three_pages()).expect("write input");
    input
}

fn write_json(text: &str) -> Temp {
    let json = temp("outlines.json");
    std::fs::write(&json.0, text).expect("write json");
    json
}

fn run(args: &[&str]) -> std::process::Output {
    binary().args(args).output().expect("spawn pdf2")
}

#[test]
fn set_outlines_writes_nested_tree_and_round_trips() {
    let input = input_pdf();
    let json = write_json(
        r#"[
            {"title":"Chapter 1","destination":{"page":1,"view":"fit"},"open":true,"bold":true,
             "children":[
                {"title":"Section 1.1","destination":{"page":2,"view":"xyz","left":10,"top":150,"zoom":1.5},"italic":true},
                {"title":"Section 1.2","destination":{"page":2,"view":"fit-h","top":90}}
             ]},
            {"title":"Chapter 2","destination":{"page":3,"view":"fit-r","rect":[0,0,100,200]}},
            {"title":"Chapter 3","destination":{"page":3,"view":"fit-v","left":5},"open":true}
        ]"#,
    );
    let out = temp("out.pdf");
    let output = run(&[
        "set-outlines",
        input.0.to_str().expect("utf-8"),
        "--outlines",
        json.0.to_str().expect("utf-8"),
        "--out",
        out.0.to_str().expect("utf-8"),
        "--json",
    ]);
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("\"bookmarks\":5"), "{stdout}");

    let saved = std::fs::read(&out.0).expect("read output");
    let document = pdf2::Document::open(&saved[..]).expect("reopen");
    let outlines = document.outlines().expect("outlines");
    assert_eq!(outlines.len(), 3);
    assert_eq!(outlines[0].title, "Chapter 1");
    assert!(outlines[0].open && outlines[0].bold && !outlines[0].italic);
    let destination = outlines[0].destination.as_ref().expect("destination");
    assert_eq!(destination.page, Some(0));
    assert_eq!(destination.kind, pdf2::DestinationKind::Fit);
    assert_eq!(outlines[0].children.len(), 2);
    let section = &outlines[0].children[0];
    assert_eq!(section.title, "Section 1.1");
    assert!(section.italic);
    let destination = section.destination.as_ref().expect("destination");
    assert_eq!(destination.page, Some(1));
    assert_eq!(destination.kind, pdf2::DestinationKind::Xyz);
    let second = &outlines[0].children[1];
    assert_eq!(
        second.destination.as_ref().expect("destination").kind,
        pdf2::DestinationKind::FitHorizontally
    );
    assert_eq!(
        outlines[1].destination.as_ref().expect("destination").kind,
        pdf2::DestinationKind::FitRectangle
    );
    assert_eq!(
        outlines[2].destination.as_ref().expect("destination").kind,
        pdf2::DestinationKind::FitVertically
    );

    let output = run(&["outlines", out.0.to_str().expect("utf-8"), "--json"]);
    assert!(output.status.success());
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.contains("\"title\":\"Chapter 1\""), "{text}");
    assert!(text.contains("\"title\":\"Section 1.1\""), "{text}");
}

#[test]
fn set_outlines_accepts_flat_page_shorthand_as_fit() {
    let input = input_pdf();
    let json = write_json(
        r#"[
            {"title":"Flat","page":2},
            {"title":"Nested","page":3,"children":[{"title":"Child","page":1}]}
        ]"#,
    );
    let out = temp("flat-page.pdf");
    let output = run(&[
        "set-outlines",
        input.0.to_str().expect("utf-8"),
        "--outlines",
        json.0.to_str().expect("utf-8"),
        "--out",
        out.0.to_str().expect("utf-8"),
        "--json",
    ]);
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(String::from_utf8_lossy(&output.stdout).contains("\"bookmarks\":3"));

    let saved = std::fs::read(&out.0).expect("read output");
    let document = pdf2::Document::open(&saved[..]).expect("reopen");
    let outlines = document.outlines().expect("outlines");
    assert_eq!(outlines.len(), 2);
    assert_eq!(outlines[0].title, "Flat");
    let destination = outlines[0].destination.as_ref().expect("destination");
    assert_eq!(destination.page, Some(1));
    assert_eq!(destination.kind, pdf2::DestinationKind::Fit);
    assert_eq!(outlines[1].title, "Nested");
    let destination = outlines[1].destination.as_ref().expect("destination");
    assert_eq!(destination.page, Some(2));
    assert_eq!(destination.kind, pdf2::DestinationKind::Fit);
    let child = &outlines[1].children[0];
    assert_eq!(child.title, "Child");
    let destination = child.destination.as_ref().expect("destination");
    assert_eq!(destination.page, Some(0));
    assert_eq!(destination.kind, pdf2::DestinationKind::Fit);
}

#[test]
fn set_outlines_empty_array_clears_an_existing_tree() {
    let input = input_pdf();
    let seed = write_json(r#"[{"title":"Old","destination":{"page":1}}]"#);
    let seeded = temp("seeded.pdf");
    let output = run(&[
        "set-outlines",
        input.0.to_str().expect("utf-8"),
        "--outlines",
        seed.0.to_str().expect("utf-8"),
        "--out",
        seeded.0.to_str().expect("utf-8"),
    ]);
    assert!(output.status.success());

    let empty = write_json("[]");
    let out = temp("cleared.pdf");
    let output = run(&[
        "set-outlines",
        seeded.0.to_str().expect("utf-8"),
        "--outlines",
        empty.0.to_str().expect("utf-8"),
        "--out",
        out.0.to_str().expect("utf-8"),
    ]);
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(String::from_utf8_lossy(&output.stdout).contains("outlines cleared"));
    let saved = std::fs::read(&out.0).expect("read output");
    let document = pdf2::Document::open(&saved[..]).expect("reopen");
    assert!(document.outlines().expect("outlines").is_empty());
}

#[test]
fn set_outlines_refuses_missing_out_and_unknown_options() {
    let input = input_pdf();
    let json = write_json("[]");
    let output = run(&[
        "set-outlines",
        input.0.to_str().expect("utf-8"),
        "--outlines",
        json.0.to_str().expect("utf-8"),
    ]);
    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("--out"), "{stderr}");

    let out = temp("unused.pdf");
    let output = run(&[
        "set-outlines",
        input.0.to_str().expect("utf-8"),
        "--outlines",
        json.0.to_str().expect("utf-8"),
        "--out",
        out.0.to_str().expect("utf-8"),
        "--bogus",
    ]);
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr).contains("unknown option"));
}

#[test]
fn set_outlines_refuses_malformed_input_without_writing() {
    let input = input_pdf();
    for bad in [
        "[",
        "[{}]",
        r#"[{"title":"A","bogus":1}]"#,
        r#"[{"title":"A","destination":{"page":0}}]"#,
        r#"[{"title":"A","destination":{"page":1,"view":"fit-r"}}]"#,
        r#"[{"title":"A","destination":{"page":1,"view":"fit","top":10}}]"#,
        r#"[{"title":"A","destination":{"page":9}}]"#,
        r#"[{"title":"A","page":0}]"#,
        r#"[{"title":"A","page":-1}]"#,
        r#"[{"title":"A","page":1.5}]"#,
        r#"[{"title":"A","page":null}]"#,
        r#"[{"title":"A","page":"1"}]"#,
        r#"[{"title":"A","page":9}]"#,
        r#"[{"title":"A","page":1,"destination":{"page":2}}]"#,
        r#"[{"title":"A","page":1,"destination":null}]"#,
        r#"[{"title":"A","destination":{"page":2},"page":1}]"#,
        r#"[{"title":"A","children":"no"}]"#,
        r#"[{"title":"A","page":1,"colour":[1,2,0]}]"#,
        r#"[{"title":"A","page":1,"colour":[-0.1,0,0]}]"#,
        r#"[{"title":"A","page":1,"colour":[1,0]}]"#,
        r#"[{"title":"A","page":1,"colour":"red"}]"#,
        r#"[{"title":"A","page":1,"colour":[1,"x",0]}]"#,
        r#"[{"title":"A","page":1,"colour":[1,1e999,0]}]"#,
    ] {
        let json = write_json(bad);
        let out = temp("refused.pdf");
        let output = run(&[
            "set-outlines",
            input.0.to_str().expect("utf-8"),
            "--outlines",
            json.0.to_str().expect("utf-8"),
            "--out",
            out.0.to_str().expect("utf-8"),
        ]);
        assert_eq!(
            output.status.code(),
            Some(2),
            "input {bad} stderr: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(!out.0.exists(), "output written for {bad}");
        assert!(String::from_utf8_lossy(&output.stderr).contains("error:"));
    }
}

#[test]
fn set_outlines_round_trips_an_encrypted_document_with_password() {
    let json = write_json(r#"[{"title":"Secret","destination":{"page":1}}]"#);
    let out = temp("encrypted-out.pdf");
    let output = run(&[
        "set-outlines",
        fixture("encrypted-r6.pdf").to_str().expect("utf-8"),
        "--outlines",
        json.0.to_str().expect("utf-8"),
        "--out",
        out.0.to_str().expect("utf-8"),
        "--password",
        "user",
    ]);
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let saved = std::fs::read(&out.0).expect("read output");
    let document =
        pdf2::Document::open_with_password(saved.clone(), b"user").expect("reopen encrypted");
    let outlines = document.outlines().expect("outlines");
    assert_eq!(outlines.len(), 1);
    assert_eq!(outlines[0].title, "Secret");

    let refused = temp("wrong-password.pdf");
    let output = run(&[
        "set-outlines",
        fixture("encrypted-r6.pdf").to_str().expect("utf-8"),
        "--outlines",
        json.0.to_str().expect("utf-8"),
        "--out",
        refused.0.to_str().expect("utf-8"),
        "--password",
        "wrong",
    ]);
    assert_eq!(output.status.code(), Some(2));
    assert!(!refused.0.exists());
}

#[test]
fn set_outlines_round_trips_and_clears_title_colours() {
    let input = input_pdf();
    let json = write_json(
        r#"[
            {"title":"Red","destination":{"page":1,"view":"fit"},"colour":[1,0,0],
             "children":[
                {"title":"Blue","page":2,"colour":[0,0.5,1]},
                {"title":"Plain","page":3,"colour":null}
             ]}
        ]"#,
    );
    let out = temp("coloured.pdf");
    let output = run(&[
        "set-outlines",
        input.0.to_str().expect("utf-8"),
        "--outlines",
        json.0.to_str().expect("utf-8"),
        "--out",
        out.0.to_str().expect("utf-8"),
        "--json",
    ]);
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(String::from_utf8_lossy(&output.stdout).contains("\"bookmarks\":3"));

    let saved = std::fs::read(&out.0).expect("read output");
    let document = pdf2::Document::open(&saved[..]).expect("reopen");
    let styled = document.outlines_styled().expect("styled outlines");
    assert_eq!(styled.len(), 1);
    assert_eq!(styled[0].title, "Red");
    assert_eq!(styled[0].colour, Some([1.0, 0.0, 0.0]));
    assert_eq!(styled[0].children.len(), 2);
    assert_eq!(styled[0].children[0].title, "Blue");
    assert_eq!(styled[0].children[0].colour, Some([0.0, 0.5, 1.0]));
    assert_eq!(styled[0].children[1].title, "Plain");
    assert_eq!(styled[0].children[1].colour, None);
    assert_eq!(
        document.outline_colours().expect("colours"),
        vec![Some([1.0, 0.0, 0.0]), Some([0.0, 0.5, 1.0]), None,]
    );

    let listed = run(&["outlines", out.0.to_str().expect("utf-8"), "--json"]);
    assert!(listed.status.success());
    let text = String::from_utf8_lossy(&listed.stdout);
    assert!(text.contains("\"colour\":[1,0,0]"), "{text}");
    assert!(text.contains("\"colour\":[0,0.5,1]"), "{text}");
    assert!(text.contains("\"colour\":null"), "{text}");

    let plain = write_json(
        r#"[
            {"title":"Red","destination":{"page":1,"view":"fit"},
             "children":[{"title":"Blue","page":2},{"title":"Plain","page":3}]}
        ]"#,
    );
    let cleared = temp("colour-cleared.pdf");
    let output = run(&[
        "set-outlines",
        out.0.to_str().expect("utf-8"),
        "--outlines",
        plain.0.to_str().expect("utf-8"),
        "--out",
        cleared.0.to_str().expect("utf-8"),
    ]);
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let saved = std::fs::read(&cleared.0).expect("read cleared output");
    let document = pdf2::Document::open(&saved[..]).expect("reopen cleared");
    assert_eq!(
        document.outline_colours().expect("colours"),
        vec![None, None, None]
    );
    assert_eq!(document.outlines().expect("outlines")[0].children.len(), 2);
}
