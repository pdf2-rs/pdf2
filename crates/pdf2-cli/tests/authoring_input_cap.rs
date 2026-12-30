//! Oversized CLI authoring JSON files are refused while reading, not after
//! loading the whole file into memory.

use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

const MAX_INPUT_BYTES: usize = 16 << 20;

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
        "pdf2-cli-input-cap-{}-{}-{suffix}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    Temp(path)
}

fn pdf() -> Temp {
    let file = temp("input.pdf");
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>",
    ];
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n{body}\nendobj\n", index + 1).as_bytes());
    }
    let xref = out.len();
    out.extend_from_slice(b"xref\n0 4\n0000000000 65535 f \n");
    for offset in offsets {
        out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(
        format!("trailer\n<< /Size 4 /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n").as_bytes(),
    );
    std::fs::write(&file.0, out).expect("write pdf");
    file
}

fn path_text(path: &Path) -> &str {
    path.to_str().expect("utf-8 path")
}

fn assert_refused(path_arg: &str, input: &Temp, out: &Temp, stderr_probe: &str) -> String {
    let output = binary()
        .args([
            "set-requirements",
            path_text(&input.0),
            "--requirements",
            path_arg,
            "--out",
            path_text(&out.0),
        ])
        .output()
        .expect("spawn pdf2");
    assert_eq!(
        output.status.code(),
        Some(2),
        "stdout: {}, stderr: {}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(!out.0.exists(), "refusal wrote no output");
    let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
    assert!(stderr.contains(stderr_probe), "{stderr}");
    stderr
}

#[test]
fn oversized_requirements_file_is_refused_before_parsing() {
    let input = pdf();
    let json = temp("oversized.json");
    std::fs::write(&json.0, vec![b' '; MAX_INPUT_BYTES + 1]).expect("write json");
    let out = temp("out.pdf");
    let stderr = assert_refused(path_text(&json.0), &input, &out, "input exceeds");
    assert!(
        !stderr.contains("valid JSON expected"),
        "the cap must be enforced by the bounded read, not after loading the file: {stderr}"
    );
}

#[cfg(unix)]
fn kill_child(mut child: Child) {
    let _ = child.kill();
    let _ = child.wait();
}

#[cfg(unix)]
fn wait_for_exit(child: &mut Child, limit: Duration) -> bool {
    let start = Instant::now();
    while start.elapsed() < limit {
        if child.try_wait().expect("wait for pdf2").is_some() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    false
}

#[cfg(unix)]
#[test]
fn endless_json_stream_is_refused_without_waiting_for_eof() {
    let input = pdf();
    let fifo = temp("stream.json");
    let status = Command::new("mkfifo")
        .arg(&fifo.0)
        .status()
        .expect("run mkfifo");
    assert!(status.success(), "mkfifo failed");
    // Write past the cap and keep the write end open: a reader that waits for
    // EOF before applying the cap blocks forever. Run dd directly rather than
    // through a shell so killing the handle actually reaps the writer.
    let writer = Command::new("dd")
        .args([
            "if=/dev/zero",
            &format!("of={}", path_text(&fifo.0)),
            "bs=1048576",
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn writer");
    let out = temp("out.pdf");
    let mut child = binary()
        .args([
            "set-requirements",
            path_text(&input.0),
            "--requirements",
            path_text(&fifo.0),
            "--out",
            path_text(&out.0),
        ])
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn pdf2");
    let exited = wait_for_exit(&mut child, Duration::from_secs(10));
    if !exited {
        kill_child(child);
        kill_child(writer);
        panic!("pdf2 blocked reading an endless JSON stream instead of enforcing the cap");
    }
    let output = child.wait_with_output().expect("collect pdf2 output");
    kill_child(writer);
    assert_eq!(output.status.code(), Some(2));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("input exceeds"), "{stderr}");
    assert!(!out.0.exists(), "refusal wrote no output");
}
