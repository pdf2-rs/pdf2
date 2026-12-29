use std::path::PathBuf;
use std::process::{Command, Output};

fn binary() -> Command {
    Command::new(env!("CARGO_BIN_EXE_pdf2"))
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn temp_file(name: &str, bytes: &[u8]) -> PathBuf {
    let mut path = std::env::temp_dir();
    path.push(format!("pdf2-intents-{}-{name}", std::process::id()));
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

#[test]
fn intents_lists_output_intent_fields() {
    let file = temp_file(
        "intents.pdf",
        &pdf(&[
            "<< /Type /Catalog /Pages 2 0 R /OutputIntents [4 0 R] >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>",
            "<< /Type /OutputIntent /S /GTS_PDFA1 /OutputConditionIdentifier (FOGRA39) /OutputCondition (Coated) /RegistryName (http://example.test) /Info (Coated FOGRA39) /DestOutputProfile 5 0 R /DestOutputProfileRef << /CheckSum <00112233445566778899AABBCCDDEEFF> /ColorantTable [/Cyan /Magenta /Yellow /Black] /ICCVersion <04300000> /ProfileCS (CMYK) /ProfileName (Coated FOGRA39) /URLs [<< /FS /URL /F (https://example.test/fogra39.icc) >>] >> >>",
            "<< /Length 3 >>\nstream\nICC\nendstream",
        ]),
    );
    let output = binary()
        .args(["intents", file.to_str().expect("path")])
        .output()
        .expect("spawn");
    assert!(output.status.success(), "{}", stdout(&output));
    let text = stdout(&output);
    assert!(text.contains("GTS_PDFA1"), "{text}");
    assert!(text.contains("identifier: FOGRA39"), "{text}");
    assert!(text.contains("profile: 5 0"), "{text}");
    assert!(
        text.contains("profileRef: https://example.test/fogra39.icc"),
        "{text}"
    );

    let output = binary()
        .args(["intents", file.to_str().expect("path"), "--json"])
        .output()
        .expect("spawn");
    assert!(output.status.success());
    let json = stdout(&output);
    assert!(json.contains("\"subtype\":\"GTS_PDFA1\""), "{json}");
    assert!(
        json.contains("\"registryName\":\"http://example.test\""),
        "{json}"
    );
    for needle in [
        "\"profileRef\":{",
        "\"checksum\":\"00112233445566778899aabbccddeeff\"",
        "\"colorantTable\":[\"Cyan\",\"Magenta\",\"Yellow\",\"Black\"]",
        "\"iccVersion\":\"04300000\"",
        "\"profileCS\":\"CMYK\"",
        "\"profileName\":\"Coated FOGRA39\"",
        "\"urls\":[\"https://example.test/fogra39.icc\"]",
    ] {
        assert!(json.contains(needle), "missing {needle} in {json}");
    }
    let _ = std::fs::remove_file(file);
}
