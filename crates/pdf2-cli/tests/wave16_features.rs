use std::path::PathBuf;
use std::process::{Command, Output};

use pdf2::{AnnotationReviewState, Document, LineEndings, ObjectId};

fn binary() -> Command {
    Command::new(env!("CARGO_BIN_EXE_pdf2"))
}

fn temp_file(name: &str, bytes: &[u8]) -> PathBuf {
    let mut path = std::env::temp_dir();
    path.push(format!("pdf2-wave16-{}-{name}", std::process::id()));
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
        "<< /Type /Catalog /Pages 2 0 R /OCProperties 7 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R 5 0 R 6 0 R] >>",
        "<< /Type /Annot /Subtype /Highlight /Rect [10 10 50 30] >>",
        "<< /Type /Annot /Subtype /Popup /Rect [60 10 160 80] >>",
        "<< /Type /Annot /Subtype /Line /Rect [10 50 80 80] /L [10 50 80 80] >>",
        "<< /OCGs [8 0 R] /D << /BaseState /ON /ON [8 0 R] >> >>",
        "<< /Type /OCG /Name (Layer A) >>",
    ])
}

fn run(args: &[&str]) -> Output {
    binary().args(args).output().expect("runs")
}

#[test]
fn annotation_properties_command_sets_reads_clears_and_refuses() {
    let file = temp_file("annotations.pdf", &fixture());
    let spec = temp_file(
        "properties.json",
        br#"{"reviewState":{"model":"Review","state":"Completed"},"highlight":"N","lineEndings":["OpenArrow","Butt"],"popup":2,"layer":"Layer A"}"#,
    );
    let out = temp_file("properties-out.pdf", b"");
    let output = run(&[
        "set-annotation-properties",
        file.to_str().expect("path"),
        "--page",
        "1",
        "--annotation",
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
    let doc = Document::open(std::fs::read(&out).expect("read")).expect("opens");
    assert_eq!(
        doc.page_annotation_review_states(0).expect("states")[0],
        Some(AnnotationReviewState {
            model: "Review".into(),
            state: "Completed".into(),
        })
    );
    assert_eq!(
        doc.page_annotation_highlight_modes(0).expect("modes")[0].as_deref(),
        Some("N")
    );
    assert_eq!(
        doc.page_annotation_line_endings(0).expect("ends")[0],
        Some(LineEndings {
            start: "OpenArrow".into(),
            end: "Butt".into(),
        })
    );
    let links = doc.page_annotation_popups(0).expect("popups");
    assert_eq!(
        links[0].as_ref().and_then(|link| link.popup),
        Some(ObjectId::new(5, 0))
    );
    assert_eq!(
        links[1].as_ref().and_then(|link| link.parent),
        Some(ObjectId::new(4, 0))
    );
    assert_eq!(
        doc.page_annotation_optional_content(0).expect("oc")[0],
        Some(ObjectId::new(8, 0))
    );

    let clear = temp_file(
        "clear.json",
        br#"{"reviewState":null,"highlight":null,"lineEndings":null,"popup":null,"layer":null}"#,
    );
    let cleared = temp_file("cleared.pdf", b"");
    let output = run(&[
        "set-annotation-properties",
        out.to_str().expect("path"),
        "--page",
        "1",
        "--annotation",
        "1",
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
        doc.page_annotation_review_states(0).expect("states")[0],
        None
    );
    assert_eq!(
        doc.page_annotation_highlight_modes(0).expect("modes")[0],
        None
    );
    assert_eq!(doc.page_annotation_line_endings(0).expect("ends")[0], None);
    assert_eq!(
        doc.page_annotation_popups(0).expect("popups"),
        vec![None, None, None]
    );
    assert_eq!(
        doc.page_annotation_optional_content(0).expect("oc")[0],
        None
    );

    let bad = temp_file("bad.json", br#"{"highlight":"X"}"#);
    let refused = temp_file("refused.pdf", b"");
    let output = run(&[
        "set-annotation-properties",
        file.to_str().expect("path"),
        "--page",
        "1",
        "--annotation",
        "1",
        "--spec",
        bad.to_str().expect("path"),
        "--out",
        refused.to_str().expect("path"),
    ]);
    assert!(!output.status.success());
    assert!(!refused.exists() || std::fs::read(&refused).expect("read").is_empty());
}

#[test]
fn annotation_properties_command_sets_colours_and_refuses_invalid() {
    let file = temp_file("colours.pdf", &fixture());
    let spec = temp_file(
        "colours-spec.json",
        br#"{"color":[0.2,0.3,0.4],"interiorColor":[0.5,0.6,0.7]}"#,
    );
    let out = temp_file("colours-out.pdf", b"");
    let output = run(&[
        "set-annotation-properties",
        file.to_str().expect("path"),
        "--page",
        "1",
        "--annotation",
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
    let doc = Document::open(std::fs::read(&out).expect("read")).expect("opens");
    let details = doc.page_annotation_details(0).expect("details");
    assert_eq!(details[0].colour, vec![0.2, 0.3, 0.4]);
    assert!(details[1].colour.is_empty());
    let interior = doc
        .page_annotation_interior_colours(0)
        .expect("interior colours");
    assert_eq!(interior[0], vec![0.5, 0.6, 0.7]);
    assert!(interior[1].is_empty());

    let clear = temp_file("colours-clear.json", br#"{"interiorColor":null}"#);
    let cleared = temp_file("colours-cleared.pdf", b"");
    let output = run(&[
        "set-annotation-properties",
        out.to_str().expect("path"),
        "--page",
        "1",
        "--annotation",
        "1",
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
        doc.page_annotation_details(0).expect("details")[0].colour,
        vec![0.2, 0.3, 0.4]
    );
    assert!(
        doc.page_annotation_interior_colours(0)
            .expect("interior colours")[0]
            .is_empty()
    );

    for (name, body) in [
        ("colours-range.json", br#"{"color":[1.5,0,0]}"#.as_slice()),
        (
            "colours-length.json",
            br#"{"interiorColor":[0.1,0.2]}"#.as_slice(),
        ),
        ("colours-null.json", br#"{"color":null}"#.as_slice()),
        ("colours-type.json", br#"{"color":"red"}"#.as_slice()),
    ] {
        let bad = temp_file(name, body);
        let refused = temp_file("colours-refused.pdf", b"unchanged");
        let output = run(&[
            "set-annotation-properties",
            file.to_str().expect("path"),
            "--page",
            "1",
            "--annotation",
            "1",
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

    let valid = temp_file("colours-valid.json", br#"{"interiorColor":[0.1,0.2,0.3]}"#);
    let refused = temp_file("colours-index-refused.pdf", b"unchanged");
    let output = run(&[
        "set-annotation-properties",
        file.to_str().expect("path"),
        "--page",
        "1",
        "--annotation",
        "9",
        "--spec",
        valid.to_str().expect("path"),
        "--out",
        refused.to_str().expect("path"),
    ]);
    assert!(!output.status.success());
    assert_eq!(std::fs::read(&refused).expect("read"), b"unchanged");
}

#[test]
fn annotation_properties_command_sets_and_clears_creation_date() {
    let file = temp_file(
        "creation-date.pdf",
        &pdf(&[
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R] >>",
            "<< /Type /Annot /Subtype /Text /Rect [10 10 50 50] /M (D:20260102030405Z) >>",
        ]),
    );
    let spec = temp_file(
        "creation-date.json",
        br#"{"creationDate":"D:20261222120000Z"}"#,
    );
    let out = temp_file("creation-date-out.pdf", b"");
    let output = run(&[
        "set-annotation-properties",
        file.to_str().expect("path"),
        "--page",
        "1",
        "--annotation",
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
    let doc = Document::open(std::fs::read(&out).expect("read")).expect("opens");
    assert_eq!(
        doc.page_annotation_creation_dates(0).expect("dates"),
        vec![Some(
            pdf2::PdfDate::parse("D:20261222120000Z").expect("date")
        )]
    );
    assert_eq!(
        doc.page_annotation_dates(0).expect("dates"),
        vec![Some(
            pdf2::PdfDate::parse("D:20260102030405Z").expect("date")
        )]
    );

    let clear = temp_file("creation-date-clear.json", br#"{"creationDate":null}"#);
    let cleared = temp_file("creation-date-cleared.pdf", b"");
    let output = run(&[
        "set-annotation-properties",
        out.to_str().expect("path"),
        "--page",
        "1",
        "--annotation",
        "1",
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
        doc.page_annotation_creation_dates(0).expect("dates"),
        vec![None]
    );
    assert_eq!(
        doc.page_annotation_dates(0).expect("dates"),
        vec![Some(
            pdf2::PdfDate::parse("D:20260102030405Z").expect("date")
        )]
    );

    let bad = temp_file(
        "creation-date-bad.json",
        br#"{"creationDate":"not-a-date"}"#,
    );
    let refused = temp_file("creation-date-refused.pdf", b"unchanged");
    let output = run(&[
        "set-annotation-properties",
        file.to_str().expect("path"),
        "--page",
        "1",
        "--annotation",
        "1",
        "--spec",
        bad.to_str().expect("path"),
        "--out",
        refused.to_str().expect("path"),
    ]);
    assert!(!output.status.success());
    assert_eq!(std::fs::read(&refused).expect("read"), b"unchanged");
}

#[test]
fn annotation_properties_command_sets_and_clears_line_geometry_and_caption() {
    let file = temp_file("line.pdf", &fixture());
    let spec = temp_file(
        "line.json",
        br#"{"line":{"start":[20,30],"end":[180,170],"leaderLength":10,"leaderExtension":5,"leaderOffset":2,"caption":true,"captionPosition":"Top","captionOffset":[1,-2]}}"#,
    );
    let out = temp_file("line-out.pdf", b"");
    let output = run(&[
        "set-annotation-properties",
        file.to_str().expect("path"),
        "--page",
        "1",
        "--annotation",
        "3",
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
    let lines = document.page_line_annotations(0).expect("lines");
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0].start, (20.0, 30.0));
    assert_eq!(lines[0].end, (180.0, 170.0));
    assert_eq!(lines[0].leader_length, Some(10.0));
    assert_eq!(lines[0].leader_extension, Some(5.0));
    assert_eq!(lines[0].leader_offset, Some(2.0));
    assert!(lines[0].caption);
    assert_eq!(lines[0].caption_position.as_deref(), Some("Top"));
    assert_eq!(lines[0].caption_offset, Some([1.0, -2.0]));
    assert_eq!(lines[0].rect, pdf2::Rect::new(10.0, 50.0, 80.0, 80.0));

    let clear = temp_file(
        "line-clear.json",
        br#"{"line":{"start":[25,35],"end":[175,165]}}"#,
    );
    let cleared = temp_file("line-cleared.pdf", b"");
    let output = run(&[
        "set-annotation-properties",
        out.to_str().expect("path"),
        "--page",
        "1",
        "--annotation",
        "3",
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
    let document = Document::open(std::fs::read(&cleared).expect("read")).expect("opens");
    let lines = document.page_line_annotations(0).expect("lines");
    assert_eq!(lines[0].start, (25.0, 35.0));
    assert_eq!(lines[0].end, (175.0, 165.0));
    assert_eq!(lines[0].leader_length, None);
    assert_eq!(lines[0].leader_extension, None);
    assert_eq!(lines[0].leader_offset, None);
    assert!(!lines[0].caption);
    assert_eq!(lines[0].caption_position, None);
    assert_eq!(lines[0].caption_offset, None);

    let bad = temp_file(
        "line-bad.json",
        br#"{"line":{"start":[10,10],"end":[10,10]}}"#,
    );
    let refused = temp_file("line-refused.pdf", b"unchanged");
    let output = run(&[
        "set-annotation-properties",
        file.to_str().expect("path"),
        "--page",
        "1",
        "--annotation",
        "3",
        "--spec",
        bad.to_str().expect("path"),
        "--out",
        refused.to_str().expect("path"),
    ]);
    assert!(!output.status.success());
    assert_eq!(std::fs::read(&refused).expect("read"), b"unchanged");

    let valid = temp_file(
        "line-valid.json",
        br#"{"line":{"start":[20,30],"end":[180,170]}}"#,
    );
    let refused = temp_file("line-non-line.pdf", b"unchanged");
    let output = run(&[
        "set-annotation-properties",
        file.to_str().expect("path"),
        "--page",
        "1",
        "--annotation",
        "1",
        "--spec",
        valid.to_str().expect("path"),
        "--out",
        refused.to_str().expect("path"),
    ]);
    assert!(!output.status.success());
    assert_eq!(std::fs::read(&refused).expect("read"), b"unchanged");
}
