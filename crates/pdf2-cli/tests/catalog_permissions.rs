//! `pdf2 info --json` reports the catalog `/Perms` permissions dictionary.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures")
        .join(name)
}

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_pdf2"))
        .args(args)
        .output()
        .expect("spawn pdf2")
}

fn assert_success(output: &Output) -> String {
    let text = String::from_utf8_lossy(&output.stdout).into_owned();
    assert!(
        output.status.success(),
        "exit {:?}, stdout: {text}, stderr: {}",
        output.status.code(),
        String::from_utf8_lossy(&output.stderr)
    );
    text
}

#[test]
fn info_json_reports_catalog_permissions_references_and_direct_dictionaries() {
    let indirect = assert_success(&run(&[
        "info",
        fixture("pdfa4-damaged-perms.pdf").to_str().expect("path"),
        "--json",
    ]));
    assert!(
        indirect.contains(
            "\"catalogPermissions\":{\"docMdp\":{\"reference\":\"8 0\"},\"usageRights\":{\"reference\":\"9 0\"},\"usageRightsPdf15\":null,\"certification\":null}"
        ),
        "{indirect}"
    );

    let direct = assert_success(&run(&[
        "info",
        fixture("pdfa4-clean-catalog.pdf").to_str().expect("path"),
        "--json",
    ]));
    assert!(
        direct.contains(
            "\"catalogPermissions\":{\"docMdp\":{\"dictionary\":\"<<>>\"},\"usageRights\":null,\"usageRightsPdf15\":null,\"certification\":null}"
        ),
        "{direct}"
    );

    let plain = assert_success(&run(&[
        "info",
        fixture("text.pdf").to_str().expect("path"),
        "--json",
    ]));
    assert!(plain.contains("\"catalogPermissions\":null"), "{plain}");
}

#[test]
fn info_json_refuses_a_non_dictionary_perms_entry() {
    let mut path = std::env::temp_dir();
    path.push(format!("pdf2-catalog-perms-{}.pdf", std::process::id()));
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R /Perms << /DocMDP 5 >> >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>",
    ];
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n{body}\nendobj\n", index + 1).as_bytes());
    }
    let xref = out.len();
    out.extend_from_slice(
        format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).as_bytes(),
    );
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
    std::fs::write(&path, out).expect("write fixture");
    let output = run(&["info", path.to_str().expect("path"), "--json"]);
    let _ = std::fs::remove_file(&path);
    assert_eq!(output.status.code(), Some(2));
    assert!(
        String::from_utf8_lossy(&output.stderr)
            .contains("a /Perms /DocMDP entry must be a dictionary"),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}
