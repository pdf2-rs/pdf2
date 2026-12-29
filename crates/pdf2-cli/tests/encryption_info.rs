//! `pdf2 info --json` reports non-secret security-handler details.

use std::path::PathBuf;
use std::process::{Command, Output};

fn fixture(name: &str) -> String {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures")
        .join(name)
        .to_str()
        .expect("utf-8 path")
        .to_owned()
}

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_pdf2"))
        .args(args)
        .output()
        .expect("spawn pdf2")
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn assert_success(output: &Output) -> String {
    let text = stdout(output);
    assert!(
        output.status.success(),
        "exit {:?}, stdout: {text}, stderr: {}",
        output.status.code(),
        String::from_utf8_lossy(&output.stderr)
    );
    text
}

#[test]
fn info_json_reports_null_encryption_for_a_plain_document() {
    let text = assert_success(&run(&["info", &fixture("text.pdf"), "--json"]));
    assert!(text.contains("\"encrypted\":false"), "{text}");
    assert!(text.contains("\"encryption\":null"), "{text}");
    let human = assert_success(&run(&["info", &fixture("text.pdf")]));
    assert!(human.contains("encrypted: no"), "{human}");
}

#[test]
fn info_json_reports_the_revision_6_handler_without_secrets() {
    let text = assert_success(&run(&[
        "info",
        &fixture("encrypted-r6.pdf"),
        "--password",
        "user",
        "--json",
    ]));
    let expected = "\"encryption\":{\"version\":5,\"revision\":6,\"keyLength\":256,\"encryptMetadata\":true,\"stringCipher\":\"AES-256\",\"streamCipher\":\"AES-256\",\"embeddedCipher\":\"AES-256\",\"cryptFilters\":{\"StdCF\":\"AES-256\"}}";
    assert!(text.contains(expected), "{text}");
    assert!(!text.to_lowercase().contains("647eea44"), "{text}");
    assert!(text.contains("\"permissions\":-1"), "{text}");
}

#[test]
fn info_json_reports_legacy_rc4_and_aes128_handlers() {
    for (name, cipher) in [
        ("encrypted-r4-rc4.pdf", "RC4"),
        ("encrypted-r4-aes.pdf", "AES-128"),
    ] {
        let text = assert_success(&run(&[
            "info",
            &fixture(name),
            "--password",
            "user",
            "--json",
        ]));
        let expected = format!(
            "\"encryption\":{{\"version\":4,\"revision\":4,\"keyLength\":128,\"encryptMetadata\":true,\"stringCipher\":\"{cipher}\",\"streamCipher\":\"{cipher}\",\"embeddedCipher\":\"{cipher}\",\"cryptFilters\":{{\"StdCF\":\"{cipher}\"}}}}"
        );
        assert!(text.contains(&expected), "{name}: {text}");
        assert!(!text.to_lowercase().contains("8b754d5a"), "{name}: {text}");
    }
}

#[test]
fn info_json_lists_named_crypt_filters() {
    let text = assert_success(&run(&[
        "info",
        &fixture("crypt-r6.pdf"),
        "--password",
        "user",
        "--json",
    ]));
    assert!(
        text.contains("\"cryptFilters\":{\"AltCF\":\"Identity\",\"StdCF\":\"AES-256\"}"),
        "{text}"
    );
}

#[test]
fn info_text_lines_are_unchanged_for_encrypted_documents() {
    let text = assert_success(&run(&[
        "info",
        &fixture("encrypted-r6.pdf"),
        "--password",
        "user",
    ]));
    for line in ["encrypted: yes", "permissions: -1", "metadata: yes"] {
        assert!(text.contains(line), "{text}");
    }
}
