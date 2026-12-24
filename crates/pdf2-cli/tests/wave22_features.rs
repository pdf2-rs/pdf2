use std::path::PathBuf;
use std::process::{Command, Output};

use pdf2::Document;

fn binary() -> Command {
    Command::new(env!("CARGO_BIN_EXE_pdf2"))
}

fn temp_file(name: &str, bytes: &[u8]) -> PathBuf {
    let mut path = std::env::temp_dir();
    path.push(format!("pdf2-wave22-{}-{name}", std::process::id()));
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

fn plain() -> Vec<u8> {
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /AcroForm 4 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [5 0 R] >>",
        "<< /Fields [5 0 R] >>",
        "<< /Type /Annot /Subtype /Widget /FT /Tx /T (Name) /Rect [10 10 120 40] /P 3 0 R >>",
    ])
}

fn annotated() -> Vec<u8> {
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R] >>",
        "<< /Type /Annot /Subtype /FreeText /Rect [10 10 120 50] /Contents (Note) >>",
    ])
}

fn run(args: &[&str]) -> Output {
    binary().args(args).output().expect("runs")
}

#[test]
fn add_push_button_field_command_round_trips() {
    let file = temp_file("push.pdf", &plain());
    let spec = temp_file(
        "push.json",
        br#"{"name":"Submit","rect":[10,10,150,50],"caption":"Send","tooltip":"Send it"}"#,
    );
    let out = temp_file("push-out.pdf", b"");
    let output = run(&[
        "add-push-button-field",
        file.to_str().expect("path"),
        "--page",
        "1",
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
    let fields = pdf2::fields(&document).expect("fields");
    let submitted = fields
        .iter()
        .find(|field| field.name == "Submit")
        .expect("Submit field");
    assert_eq!(submitted.flags & (1 << 16), 1 << 16);
}

#[test]
fn set_form_defaults_and_field_flags_commands_round_trip() {
    let file = temp_file("form.pdf", &plain());
    let spec = temp_file(
        "defaults.json",
        br#"{"defaultAppearance":"/Helv 16 Tf 0 g","quadding":2}"#,
    );
    let out = temp_file("form-out.pdf", b"");
    let output = run(&[
        "set-form-defaults",
        file.to_str().expect("path"),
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
    assert_eq!(
        document.form_default_appearance().expect("da").as_deref(),
        Some("/Helv 16 Tf 0 g")
    );
    assert_eq!(document.form_default_quadding().expect("q"), Some(2));

    let flagged = temp_file("form-flags.pdf", b"");
    let output = run(&[
        "set-field-flag",
        out.to_str().expect("path"),
        "Name",
        "--flag",
        "do-not-scroll",
        "--out",
        flagged.to_str().expect("path"),
    ]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let document = Document::open(std::fs::read(&flagged).expect("read")).expect("opens");
    let flags = document.form_field_flags().expect("flags")[0];
    assert_eq!(flags & (1 << 23), 1 << 23);
}

#[test]
fn set_annotation_details_command_round_trips() {
    let file = temp_file("annot.pdf", &annotated());
    let spec = temp_file(
        "details.json",
        br#"{"rectDifferences":[1,2,3,4],"freeText":{"defaultAppearance":"/Helv 12 Tf 0 g","quadding":1,"intent":"FreeTextCallout","callout":[10,10,60,70]}}"#,
    );
    let out = temp_file("annot-out.pdf", b"");
    let output = run(&[
        "set-annotation-details",
        file.to_str().expect("path"),
        "--page",
        "1",
        "--index",
        "1",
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
    assert_eq!(
        document.page_annotation_rect_differences(0).expect("rd"),
        vec![Some([1.0, 2.0, 3.0, 4.0])]
    );
    let items = document.free_text_annotations(0).expect("free text");
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].quadding, 1);
    assert_eq!(items[0].intent.as_deref(), Some("FreeTextCallout"));
    assert_eq!(items[0].callout, vec![(10.0, 10.0), (60.0, 70.0)]);
}
