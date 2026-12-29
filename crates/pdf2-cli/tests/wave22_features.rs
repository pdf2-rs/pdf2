use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use pdf2::{CoordinateSystem, Document, Geospatial, Measurement};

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

fn measured() -> Vec<u8> {
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] \
         /Measure << /Type /Measure /Subtype /RL /R (page ratio) >> \
         /Annots [4 0 R 5 0 R] >>",
        "<< /Type /Annot /Subtype /Square /Rect [10 10 60 60] /Contents (keep) >>",
        "<< /Type /Annot /Subtype /FreeText /Rect [10 80 120 120] /Contents (Note) >>",
    ])
}

fn measured_with_bad_target() -> Vec<u8> {
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R 5 0 R] >>",
        "<< /Type /Annot /Subtype /Square /Rect [10 10 60 60] >>",
        "<< /Type /Annot /Rect [70 70 90 90] >>",
    ])
}

fn assert_ok(output: &Output) {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

fn refused(args: &[&str], out: &Path) {
    let _ = std::fs::remove_file(out);
    let output = run(args);
    assert_eq!(
        output.status.code(),
        Some(2),
        "stdout: {}, stderr: {}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(!out.exists(), "refused command wrote output");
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
#[test]
fn set_annotation_details_measures_round_trip_and_clear() {
    let file = temp_file("measured.pdf", &measured());
    let measure_spec = temp_file(
        "annot-measure.json",
        br#"{"measure":{"subtype":"RL","scaleRatio":"1 in = 1 ft"}}"#,
    );
    let out = temp_file("annot-measure-out.pdf", b"");
    assert_ok(&run(&[
        "set-annotation-details",
        file.to_str().expect("path"),
        "--page",
        "1",
        "--index",
        "1",
        "--spec",
        measure_spec.to_str().expect("path"),
        "--out",
        out.to_str().expect("path"),
    ]));
    let document = Document::open(std::fs::read(&out).expect("read")).expect("opens");
    assert_eq!(
        document
            .annotation_measure(0, 0)
            .expect("annotation measure"),
        Some(Measurement {
            subtype: "RL".into(),
            scale_ratio: Some("1 in = 1 ft".into()),
        })
    );
    let measures = document.measurements(0).expect("measurements");
    assert_eq!(measures.len(), 2);
    assert_eq!(measures[0].scale_ratio.as_deref(), Some("page ratio"));
    let details = document.page_annotation_details(0).expect("details");
    assert_eq!(details[0].contents.as_deref(), Some("keep"));
    assert_eq!(details[1].contents.as_deref(), Some("Note"));

    let geo_spec = temp_file(
        "annot-geo.json",
        br#"{"geospatial":{"gcs":{"type":"GEOGCS","epsg":4326,"wkt":"WGS 84"},"gpts":[1,2,3,4],"bounds":[0,0,1,1],"lpts":[0,0,1,1],"pdu":["M"]}}"#,
    );
    let geo_out = temp_file("annot-geo-out.pdf", b"");
    assert_ok(&run(&[
        "set-annotation-details",
        file.to_str().expect("path"),
        "--page",
        "1",
        "--index",
        "2",
        "--spec",
        geo_spec.to_str().expect("path"),
        "--out",
        geo_out.to_str().expect("path"),
    ]));
    let document = Document::open(std::fs::read(&geo_out).expect("read")).expect("opens");
    assert_eq!(
        document
            .annotation_geospatial(0, 1)
            .expect("annotation geo"),
        Some(Geospatial {
            bounds: vec![0.0, 0.0, 1.0, 1.0],
            gcs: CoordinateSystem {
                kind: Some("GEOGCS".into()),
                epsg: Some(4326),
                wkt: Some("WGS 84".into()),
            },
            dcs: None,
            pdu: vec!["M".into()],
            gpts: vec![1.0, 2.0, 3.0, 4.0],
            lpts: vec![0.0, 0.0, 1.0, 1.0],
            pcsm: None,
        })
    );
    let measures = document.measurements(0).expect("measurements");
    assert_eq!(measures.len(), 2);
    assert_eq!(measures[0].scale_ratio.as_deref(), Some("page ratio"));
    let details = document.page_annotation_details(0).expect("details");
    assert_eq!(details[1].contents.as_deref(), Some("Note"));

    let null_spec = temp_file("annot-null.json", br#"{"measure":null}"#);
    let cleared = temp_file("annot-cleared.pdf", b"");
    assert_ok(&run(&[
        "set-annotation-details",
        geo_out.to_str().expect("path"),
        "--page",
        "1",
        "--index",
        "2",
        "--spec",
        null_spec.to_str().expect("path"),
        "--out",
        cleared.to_str().expect("path"),
    ]));
    let document = Document::open(std::fs::read(&cleared).expect("read")).expect("opens");
    assert_eq!(document.annotation_measure(0, 1).expect("cleared"), None);
    assert_eq!(document.annotation_geospatial(0, 1).expect("cleared"), None);
    assert_eq!(
        document.measurements(0).expect("measurements").len(),
        1,
        "the page measure stays"
    );

    let geo_null = temp_file("annot-geo-null.json", br#"{"geospatial":null}"#);
    let kept = temp_file("annot-kept.pdf", b"");
    assert_ok(&run(&[
        "set-annotation-details",
        out.to_str().expect("path"),
        "--page",
        "1",
        "--index",
        "1",
        "--spec",
        geo_null.to_str().expect("path"),
        "--out",
        kept.to_str().expect("path"),
    ]));
    let document = Document::open(std::fs::read(&kept).expect("read")).expect("opens");
    assert_eq!(
        document.annotation_measure(0, 0).expect("rectilinear kept"),
        Some(Measurement {
            subtype: "RL".into(),
            scale_ratio: Some("1 in = 1 ft".into()),
        })
    );
}

#[test]
fn set_annotation_details_measure_refusals_leave_output_untouched() {
    let file = temp_file("measure-refuse.pdf", &measured());
    let bad_target_file = temp_file("measure-bad-target.pdf", &measured_with_bad_target());
    let out = temp_file("measure-refuse-out.pdf", b"");

    let wrong_kind = temp_file("wrong-kind.json", br#"{"measure":{"subtype":"GEO"}}"#);
    refused(
        &[
            "set-annotation-details",
            file.to_str().expect("path"),
            "--page",
            "1",
            "--index",
            "1",
            "--spec",
            wrong_kind.to_str().expect("path"),
            "--out",
            out.to_str().expect("path"),
        ],
        &out,
    );

    let malformed = temp_file(
        "malformed-geo.json",
        br#"{"geospatial":{"gcs":{},"gpts":[1,2],"pcsm":[1,2,3]}}"#,
    );
    refused(
        &[
            "set-annotation-details",
            file.to_str().expect("path"),
            "--page",
            "1",
            "--index",
            "1",
            "--spec",
            malformed.to_str().expect("path"),
            "--out",
            out.to_str().expect("path"),
        ],
        &out,
    );

    let unknown = temp_file(
        "unknown-field.json",
        br#"{"measure":{"subtype":"RL","extra":1}}"#,
    );
    refused(
        &[
            "set-annotation-details",
            file.to_str().expect("path"),
            "--page",
            "1",
            "--index",
            "1",
            "--spec",
            unknown.to_str().expect("path"),
            "--out",
            out.to_str().expect("path"),
        ],
        &out,
    );

    let both = temp_file(
        "both-kinds.json",
        br#"{"measure":{"subtype":"RL"},"geospatial":{"gcs":{},"gpts":[1,2]}}"#,
    );
    refused(
        &[
            "set-annotation-details",
            file.to_str().expect("path"),
            "--page",
            "1",
            "--index",
            "1",
            "--spec",
            both.to_str().expect("path"),
            "--out",
            out.to_str().expect("path"),
        ],
        &out,
    );

    let valid = temp_file("valid-measure.json", br#"{"measure":{"subtype":"RL"}}"#);
    refused(
        &[
            "set-annotation-details",
            bad_target_file.to_str().expect("path"),
            "--page",
            "1",
            "--index",
            "2",
            "--spec",
            valid.to_str().expect("path"),
            "--out",
            out.to_str().expect("path"),
        ],
        &out,
    );
}
