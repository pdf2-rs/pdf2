use std::path::PathBuf;
use std::process::Command;

fn binary() -> Command {
    Command::new(env!("CARGO_BIN_EXE_pdf2"))
}

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures")
        .join(name)
}

struct Temp(PathBuf);

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn temp_out() -> Temp {
    let mut path = std::env::temp_dir();
    path.push(format!(
        "pdf2-cli-set-box-{}-{}.pdf",
        std::process::id(),
        format_args!(
            "{}-{}",
            std::thread::current().name().unwrap_or(""),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("clock")
                .as_nanos()
        )
    ));
    Temp(path)
}

#[test]
fn set_box_writes_a_crop_box_and_reopens() {
    let out = temp_out();
    let output = binary()
        .args([
            "set-box",
            fixture("calibration.pdf").to_str().expect("utf-8"),
            "--page",
            "1",
            "--box",
            "crop",
            "--rect",
            "10",
            "20",
            "100",
            "120",
            "--out",
            out.0.to_str().expect("utf-8"),
        ])
        .output()
        .expect("spawn pdf2");
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let saved = std::fs::read(&out.0).expect("read output");
    let document = pdf2::Document::open(&saved[..]).expect("reopen");
    let page = document.page(0).expect("page");
    let boxes = document.page_boxes(&page).expect("boxes");
    assert_eq!(
        boxes.crop_box,
        Some(pdf2::Rect::new(10.0, 20.0, 100.0, 120.0))
    );
}
