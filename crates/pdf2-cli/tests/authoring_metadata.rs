//! CLI tests for measurement and geospatial authoring.

use std::path::PathBuf;
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};

fn binary() -> Command {
    Command::new(env!("CARGO_BIN_EXE_pdf2"))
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
        "pdf2-cli-authoring-meta-{}-{}-{suffix}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    Temp(path)
}

fn write_temp(suffix: &str, bytes: &[u8]) -> Temp {
    let file = temp(suffix);
    std::fs::write(&file.0, bytes).expect("write temp file");
    file
}

fn pdf() -> Vec<u8> {
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R /Lang (en-US) >>",
        "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>",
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

fn run(args: &[&str]) -> Output {
    binary().args(args).output().expect("spawn pdf2")
}

fn assert_ok(output: &Output) -> String {
    assert!(
        output.status.success(),
        "exit {:?}, stderr: {}",
        output.status.code(),
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn refused(args: &[&str], code: i32, out: &Temp) {
    let output = run(args);
    assert_eq!(
        output.status.code(),
        Some(code),
        "stdout: {}, stderr: {}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(!out.0.exists(), "refused command wrote output");
}

#[test]
fn measurement_round_trips_and_clears() {
    let input = write_temp("measure.pdf", &pdf());
    let measure = write_temp(
        "measure.json",
        br#"{"subtype":"RL","scaleRatio":"1 in = 1 ft"}"#,
    );
    let out = temp("out.pdf");
    let output = run(&[
        "set-measurement",
        input.0.to_str().expect("utf-8"),
        "--page",
        "1",
        "--measure",
        measure.0.to_str().expect("utf-8"),
        "--out",
        out.0.to_str().expect("utf-8"),
        "--json",
    ]);
    let stdout = assert_ok(&output);
    assert!(stdout.contains("\"page\":1"), "{stdout}");
    assert!(stdout.contains("\"subtype\":\"RL\""), "{stdout}");
    assert!(
        stdout.contains("\"scaleRatio\":\"1 in = 1 ft\""),
        "{stdout}"
    );
    let read = assert_ok(&run(&[
        "measurements",
        out.0.to_str().expect("utf-8"),
        "--page",
        "1",
        "--json",
    ]));
    assert!(
        read.contains("{\"page\":1,\"subtype\":\"RL\",\"scaleRatio\":\"1 in = 1 ft\"}"),
        "{read}"
    );

    let cleared = temp("cleared.pdf");
    let output = run(&[
        "clear-measurement",
        out.0.to_str().expect("utf-8"),
        "--page",
        "1",
        "--out",
        cleared.0.to_str().expect("utf-8"),
        "--json",
    ]);
    let stdout = assert_ok(&output);
    assert!(stdout.contains("\"page\":1"), "{stdout}");
    let read = assert_ok(&run(&[
        "measurements",
        cleared.0.to_str().expect("utf-8"),
        "--page",
        "1",
        "--json",
    ]));
    assert!(read.contains("\"measurements\":[]"), "{read}");

    let bad = write_temp("bad.json", br#"{"subtype":"RL","nope":1}"#);
    let failed = temp("bad.pdf");
    refused(
        &[
            "set-measurement",
            input.0.to_str().expect("utf-8"),
            "--page",
            "1",
            "--measure",
            bad.0.to_str().expect("utf-8"),
            "--out",
            failed.0.to_str().expect("utf-8"),
        ],
        2,
        &failed,
    );
    let empty_subtype = write_temp("empty.json", br#"{"subtype":""}"#);
    refused(
        &[
            "set-measurement",
            input.0.to_str().expect("utf-8"),
            "--page",
            "1",
            "--measure",
            empty_subtype.0.to_str().expect("utf-8"),
            "--out",
            failed.0.to_str().expect("utf-8"),
        ],
        2,
        &failed,
    );
    refused(
        &[
            "set-measurement",
            input.0.to_str().expect("utf-8"),
            "--page",
            "0",
            "--measure",
            measure.0.to_str().expect("utf-8"),
            "--out",
            failed.0.to_str().expect("utf-8"),
        ],
        1,
        &failed,
    );
    refused(
        &[
            "set-measurement",
            input.0.to_str().expect("utf-8"),
            "--page",
            "1",
            "--out",
            failed.0.to_str().expect("utf-8"),
        ],
        1,
        &failed,
    );
}

#[test]
fn geospatial_round_trips_and_clears() {
    let input = write_temp("geo.pdf", &pdf());
    let geo = write_temp(
        "geo.json",
        br#"{
            "bounds":[0,0,1,0,1,1,0,1],
            "gcs":{"type":"GEOGCS","epsg":4326,"wkt":"WGS 84"},
            "dcs":{"type":"PROJCS","epsg":null,"wkt":"Web Mercator"},
            "pdu":["meters","square meters","degrees"],
            "gpts":[1.5,2.5,3.5,4.5],
            "lpts":[0,0,0.5,0.5],
            "pcsm":[1,0,0,0,1,0,0,0,1,0,0,1]
        }"#,
    );
    let out = temp("out.pdf");
    let output = run(&[
        "set-geospatial",
        input.0.to_str().expect("utf-8"),
        "--page",
        "2",
        "--geospatial",
        geo.0.to_str().expect("utf-8"),
        "--out",
        out.0.to_str().expect("utf-8"),
        "--json",
    ]);
    let stdout = assert_ok(&output);
    assert!(stdout.contains("\"page\":2"), "{stdout}");
    assert!(stdout.contains("\"subtype\":\"GEO\""), "{stdout}");
    let read = assert_ok(&run(&[
        "geospatial",
        out.0.to_str().expect("utf-8"),
        "--page",
        "2",
        "--json",
    ]));
    assert!(read.contains("\"epsg\":4326"), "{read}");
    assert!(read.contains("\"wkt\":\"WGS 84\""), "{read}");
    assert!(
        read.contains("\"pdu\":[\"meters\",\"square meters\",\"degrees\"]"),
        "{read}"
    );
    assert!(read.contains("\"gpts\":[1.5,2.5,3.5,4.5]"), "{read}");
    assert!(
        read.contains("\"pcsm\":[1,0,0,0,1,0,0,0,1,0,0,1]"),
        "{read}"
    );

    let cleared = temp("cleared.pdf");
    let output = run(&[
        "clear-geospatial",
        out.0.to_str().expect("utf-8"),
        "--page",
        "2",
        "--out",
        cleared.0.to_str().expect("utf-8"),
    ]);
    assert_ok(&output);
    let read = assert_ok(&run(&[
        "geospatial",
        cleared.0.to_str().expect("utf-8"),
        "--page",
        "2",
        "--json",
    ]));
    assert!(read.contains("\"geospatial\":[]"), "{read}");

    let bad = write_temp(
        "bad-geo.json",
        br#"{"gcs":{"type":"GEOGCS"},"gpts":[1,2,3,4],"pcsm":[1,2,3]}"#,
    );
    let failed = temp("bad.pdf");
    refused(
        &[
            "set-geospatial",
            input.0.to_str().expect("utf-8"),
            "--page",
            "1",
            "--geospatial",
            bad.0.to_str().expect("utf-8"),
            "--out",
            failed.0.to_str().expect("utf-8"),
        ],
        2,
        &failed,
    );
    let no_gcs = write_temp("no-gcs.json", br#"{"gpts":[1,2]}"#);
    refused(
        &[
            "set-geospatial",
            input.0.to_str().expect("utf-8"),
            "--page",
            "1",
            "--geospatial",
            no_gcs.0.to_str().expect("utf-8"),
            "--out",
            failed.0.to_str().expect("utf-8"),
        ],
        2,
        &failed,
    );
    refused(
        &[
            "clear-geospatial",
            input.0.to_str().expect("utf-8"),
            "--out",
            failed.0.to_str().expect("utf-8"),
        ],
        1,
        &failed,
    );
}

#[test]
fn geospatial_epsg_refuses_values_above_i64_range() {
    let input = write_temp("epsg.pdf", &pdf());
    let too_large = write_temp(
        "epsg-too-large.json",
        br#"{"gcs":{"type":"GEOGCS","epsg":9223372036854775808},"gpts":[1,2,3,4]}"#,
    );
    let failed = temp("epsg-failed.pdf");
    refused(
        &[
            "set-geospatial",
            input.0.to_str().expect("utf-8"),
            "--page",
            "1",
            "--geospatial",
            too_large.0.to_str().expect("utf-8"),
            "--out",
            failed.0.to_str().expect("utf-8"),
        ],
        2,
        &failed,
    );

    let largest = write_temp(
        "epsg-largest.json",
        br#"{"gcs":{"type":"GEOGCS","epsg":9223372036854774784},"gpts":[1,2,3,4]}"#,
    );
    let out = temp("epsg-out.pdf");
    let output = run(&[
        "set-geospatial",
        input.0.to_str().expect("utf-8"),
        "--page",
        "1",
        "--geospatial",
        largest.0.to_str().expect("utf-8"),
        "--out",
        out.0.to_str().expect("utf-8"),
        "--json",
    ]);
    assert_ok(&output);
    let read = assert_ok(&run(&[
        "geospatial",
        out.0.to_str().expect("utf-8"),
        "--page",
        "1",
        "--json",
    ]));
    assert!(read.contains("\"epsg\":9223372036854774784"), "{read}");
}
