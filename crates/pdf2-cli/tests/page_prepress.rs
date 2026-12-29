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
    path.push(format!("pdf2-prepress-{}-{name}", std::process::id()));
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
fn pages_json_reports_box_color_info_and_separation_info() {
    let file = temp_file(
        "prepress.pdf",
        &pdf(&[
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] \
             /BoxColorInfo << /CropBox << /C [1 0 0] /W 2 /S /D /D [4 2] >> >> \
             /SeparationInfo << /Pages [3 0 R 4 0 R] /DeviceColorant /Cyan \
             /ColorSpace [/Separation /Cyan /DeviceCMYK 5 0 R] >> >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] >>",
            "<< /FunctionType 2 /Domain [0 1] /N 1 >>",
        ]),
    );
    let output = binary()
        .args(["pages", file.to_str().expect("path"), "--json"])
        .output()
        .expect("spawn");
    assert!(output.status.success(), "{}", stdout(&output));
    let text = stdout(&output);
    assert!(
        text.contains(
            "\"boxColorInfo\":{\"mediaBox\":null,\"cropBox\":{\"color\":[1,0,0],\"width\":2,\"style\":\"D\",\"dash\":[4,2]},\"bleedBox\":null,\"trimBox\":null,\"artBox\":null}"
        ),
        "{text}"
    );
    assert!(
        text.contains(
            "\"separationInfo\":{\"pages\":[0,1],\"deviceColorant\":\"Cyan\",\"colorSpace\":[\"Separation\",\"Cyan\",\"DeviceCMYK\",null]}"
        ),
        "{text}"
    );
    assert!(
        text.contains("\"boxColorInfo\":null,\"separationInfo\":null"),
        "{text}"
    );
}
