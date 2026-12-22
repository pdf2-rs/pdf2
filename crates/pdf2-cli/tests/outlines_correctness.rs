//! Regression test for outline `/F` flag and `/Count` reporting in `pdf2 outlines`.
//! PDF outline item flags are bit 1 italic (value 1) and bit 2 bold (value 2);
//! open/collapsed state comes from the `/Count` sign, not from `/F`.

use std::process::Command;

fn binary() -> Command {
    Command::new(env!("CARGO_BIN_EXE_pdf2"))
}

fn outline_pdf() -> Vec<u8> {
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R /Outlines 3 0 R >>",
        "<< /Type /Pages /Kids [] /Count 0 >>",
        "<< /Type /Outlines /First 4 0 R /Last 4 0 R /Count 2 >>",
        "<< /Title (Chapter) /Parent 3 0 R /Count 1 /F 3 /First 5 0 R /Last 5 0 R >>",
        // /F 4 is not italic in PDF: bit 1 is italic, bit 2 is bold.
        "<< /Title (Child) /Parent 4 0 R /F 4 >>",
    ];
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n{body}\nendobj\n", index + 1).as_bytes());
    }
    let count = objects.len() + 1;
    let xref = out.len();
    out.extend_from_slice(format!("xref\n0 {count}\n0000000000 65535 f \n").as_bytes());
    for offset in offsets {
        out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(
        format!("trailer\n<< /Size {count} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n").as_bytes(),
    );
    out
}

#[test]
fn outlines_report_open_from_count_and_italic_bold_from_f_bits() {
    let mut path = std::env::temp_dir();
    path.push(format!(
        "pdf2-cli-outlines-flags-{}.pdf",
        std::process::id()
    ));
    std::fs::write(&path, outline_pdf()).expect("write fixture");
    let output = binary()
        .args(["outlines", path.to_str().expect("utf-8 path"), "--json"])
        .output()
        .expect("spawn pdf2");
    let _ = std::fs::remove_file(&path);
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success(), "{text}");
    assert!(
        text.contains("\"title\":\"Chapter\",\"open\":true,\"bold\":true,\"italic\":true"),
        "open must come from /Count and flags from /F bits 1/2: {text}"
    );
    assert!(
        text.contains("\"title\":\"Child\",\"open\":false,\"bold\":false,\"italic\":false"),
        "/F 4 is neither italic nor bold in PDF: {text}"
    );
}
