//! Tests for wave-10 PDF/A clause groups: ICCBased colour-space profiles,
//! Separation/DeviceN colorants, TrueType character encodings, composite font
//! CMaps/CID maps and inline image dictionaries. Each group has a generated
//! clean control and a damaged fixture, checked in text and JSON modes.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn binary() -> Command {
    Command::new(env!("CARGO_BIN_EXE_pdf2"))
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures")
        .join(name)
}

fn check(path: &Path, profile: &str, json: bool) -> Output {
    let mut command = binary();
    command.args([
        "check",
        path.to_str().expect("utf-8 path"),
        "--profile",
        profile,
    ]);
    if json {
        command.arg("--json");
    }
    command.output().expect("spawn pdf2")
}

fn assert_clean(path: &Path, profile: &str, check_name: &str) {
    let output = check(path, profile, false);
    let text = stdout(&output);
    assert_eq!(output.status.code(), Some(0), "{text}");
    assert!(text.contains("no structural findings"), "{text}");
    assert!(!text.contains(check_name), "{text}");
    let json = stdout(&check(path, profile, true));
    assert!(json.contains("\"ok\":true"), "{json}");
    assert!(!json.contains(check_name), "{json}");
}

#[test]
fn icc_based_profiles_report_header_version_and_component_mismatches() {
    assert_clean(
        &fixture("pdfa2b-clean-icc.pdf"),
        "pdfa-2b",
        "pdfa-icc-based",
    );
    let path = fixture("pdfa2b-damaged-icc.pdf");
    let output = check(&path, "pdfa-2b", false);
    assert_eq!(output.status.code(), Some(1), "{}", stdout(&output));
    let text = stdout(&output);
    for needle in [
        "pdfa-icc-based (6.2.4.2)",
        "does not reference an ICC profile stream",
        "ICC header names device class `xxxx` and colour space `XYZ `",
        "ICC profile version major 5",
        "has /N 4 but its ICC profile colour space `RGB ` requires /N 3",
    ] {
        assert!(text.contains(needle), "missing {needle} in: {text}");
    }
    let json = stdout(&check(&path, "pdfa-2b", true));
    assert!(
        json.contains("\"check\":\"pdfa-icc-based\",\"clause\":\"6.2.4.2\""),
        "{json}"
    );
    let pdfa1 = stdout(&check(&path, "pdfa-1b", false));
    assert!(pdfa1.contains("pdfa-icc-based (6.2.3.2)"), "{pdfa1}");
    let pdfa4 = stdout(&check(&path, "pdfa-4", false));
    assert!(pdfa4.contains("pdfa-icc-based (6.2.4.2)"), "{pdfa4}");
}

#[test]
fn separation_and_devicen_check_colorants_and_consistent_definitions() {
    assert_clean(
        &fixture("pdfa2b-clean-separation.pdf"),
        "pdfa-2b",
        "pdfa-separation",
    );
    let path = fixture("pdfa2b-damaged-separation.pdf");
    let output = check(&path, "pdfa-2b", false);
    assert_eq!(output.status.code(), Some(1), "{}", stdout(&output));
    let text = stdout(&output);
    for needle in [
        "pdfa-separation (6.2.4.4)",
        "uses spot colorant `/Missing` without a matching /Colorants Separation entry",
        "Separation colour space for colorant `/Spot` is defined with different alternate colour space or tint transform",
    ] {
        assert!(text.contains(needle), "missing {needle} in: {text}");
    }
    let json = stdout(&check(&path, "pdfa-2b", true));
    assert!(
        json.contains("\"check\":\"pdfa-separation\",\"clause\":\"6.2.4.4\""),
        "{json}"
    );
    let pdfa1 = stdout(&check(&path, "pdfa-1b", false));
    assert!(!pdfa1.contains("pdfa-separation"), "{pdfa1}");
    let pdfa4 = stdout(&check(&path, "pdfa-4", false));
    assert!(pdfa4.contains("pdfa-separation (6.2.4.4)"), "{pdfa4}");
}

#[test]
fn truetype_character_encodings_are_checked_for_each_part() {
    assert_clean(
        &fixture("pdfa2b-clean-font-encoding.pdf"),
        "pdfa-2b",
        "pdfa-font-encoding",
    );
    let path = fixture("pdfa2b-damaged-font-encoding.pdf");
    let output = check(&path, "pdfa-2b", false);
    assert_eq!(output.status.code(), Some(1), "{}", stdout(&output));
    let text = stdout(&output);
    for needle in [
        "pdfa-font-encoding (6.2.11.6)",
        "/Encoding /MacExpertEncoding",
        "/BaseEncoding /StandardEncoding",
        "symbolic TrueType font `/F3` carries an /Encoding entry",
    ] {
        assert!(text.contains(needle), "missing {needle} in: {text}");
    }
    let json = stdout(&check(&path, "pdfa-2b", true));
    assert!(
        json.contains("\"check\":\"pdfa-font-encoding\",\"clause\":\"6.2.11.6\""),
        "{json}"
    );
    let pdfa1 = stdout(&check(&path, "pdfa-1b", false));
    assert!(pdfa1.contains("pdfa-font-encoding (6.3.7)"), "{pdfa1}");
    let pdfa4 = stdout(&check(&path, "pdfa-4", false));
    assert!(pdfa4.contains("pdfa-font-encoding (6.2.10.6)"), "{pdfa4}");
}

#[test]
fn composite_fonts_check_cmap_embedding_wmode_system_info_and_cid_map() {
    assert_clean(
        &fixture("pdfa2b-clean-composite.pdf"),
        "pdfa-2b",
        "pdfa-composite-font",
    );
    let path = fixture("pdfa2b-damaged-composite.pdf");
    let output = check(&path, "pdfa-2b", false);
    assert_eq!(output.status.code(), Some(1), "{}", stdout(&output));
    let text = stdout(&output);
    for needle in [
        "pdfa-composite-font (6.2.11.3.3)",
        "CMap /NotInTable118",
        "declares WMode 1 in its stream but /WMode 0 in its dictionary",
        "/UseCMap /UnknownPredefined",
        "pdfa-composite-font (6.2.11.3.1)",
        "/CIDSystemInfo (Adobe/Japan1) does not match its embedded CMap /CIDSystemInfo (Adobe/Identity)",
        "pdfa-composite-font (6.2.11.3.2)",
        "no /CIDToGIDMap stream or /Identity",
    ] {
        assert!(text.contains(needle), "missing {needle} in: {text}");
    }
    let json = stdout(&check(&path, "pdfa-2b", true));
    for clause in ["6.2.11.3.3", "6.2.11.3.1", "6.2.11.3.2"] {
        assert!(
            json.contains(&format!(
                "\"check\":\"pdfa-composite-font\",\"clause\":\"{clause}\""
            )),
            "missing clause {clause} in JSON: {json}"
        );
    }
    let pdfa1 = stdout(&check(&path, "pdfa-1b", false));
    for clause in ["6.3.3.3", "6.3.3.1", "6.3.3.2"] {
        assert!(
            pdfa1.contains(&format!("pdfa-composite-font ({clause})")),
            "missing PDF/A-1 clause {clause} in: {pdfa1}"
        );
    }
    let pdfa4 = stdout(&check(&path, "pdfa-4", false));
    for clause in ["6.2.10.3.3", "6.2.10.3.1"] {
        assert!(
            pdfa4.contains(&format!("pdfa-composite-font ({clause})")),
            "missing PDF/A-4 clause {clause} in: {pdfa4}"
        );
    }
}

#[test]
fn inline_images_check_filters_and_the_pdfa4_length_key() {
    assert_clean(
        &fixture("pdfa2b-clean-inline.pdf"),
        "pdfa-2b",
        "pdfa-inline-image",
    );
    assert_clean(
        &fixture("pdfa4-clean-inline.pdf"),
        "pdfa-4",
        "pdfa-inline-image",
    );
    let path = fixture("pdfa2b-damaged-inline.pdf");
    let output = check(&path, "pdfa-2b", false);
    assert_eq!(output.status.code(), Some(1), "{}", stdout(&output));
    let text = stdout(&output);
    assert!(text.contains("pdfa-inline-image (6.1.10)"), "{text}");
    assert!(text.contains("uses filter /LZWDecode"), "{text}");
    assert!(!text.contains("no /L length entry"), "{text}");
    let json = stdout(&check(&path, "pdfa-2b", true));
    assert!(
        json.contains("\"check\":\"pdfa-inline-image\",\"clause\":\"6.1.10\""),
        "{json}"
    );
    let pdfa4 = stdout(&check(&path, "pdfa-4", false));
    assert!(pdfa4.contains("pdfa-inline-image (6.1.9)"), "{pdfa4}");
    assert!(pdfa4.contains("uses filter /LZWDecode"), "{pdfa4}");
    assert!(pdfa4.contains("has no /L length entry"), "{pdfa4}");
    assert!(
        pdfa4.contains("has /L 2 but its data is 3 bytes"),
        "{pdfa4}"
    );
    let pdfa1 = stdout(&check(&path, "pdfa-1b", false));
    assert!(!pdfa1.contains("pdfa-inline-image"), "{pdfa1}");
}
