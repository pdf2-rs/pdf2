use std::path::PathBuf;
use std::process::Command;

fn binary() -> Command {
    Command::new(env!("CARGO_BIN_EXE_pdf2"))
}

fn run(args: &[&str]) -> std::process::Output {
    binary().args(args).output().expect("spawn pdf2")
}

fn assert_ok(output: &std::process::Output) -> String {
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn assert_refused(args: &[&str], out: &Temp, code: i32) {
    let output = run(args);
    assert_eq!(
        output.status.code(),
        Some(code),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(String::from_utf8_lossy(&output.stderr).contains("error:"));
    assert!(
        !out.0.exists(),
        "refused command must not write {}",
        out.0.display()
    );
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

fn temp_path(suffix: &str) -> Temp {
    let mut path = std::env::temp_dir();
    path.push(format!(
        "pdf2-cli-attach-{}-{}-{suffix}",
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
fn attach_refuses_a_missing_payload_without_writing() {
    let out = temp_path("pdf");
    let output = binary()
        .args([
            "attach",
            fixture("text.pdf").to_str().expect("utf-8"),
            "missing.bin",
            temp_path("absent").0.to_str().expect("utf-8"),
            "--out",
            out.0.to_str().expect("utf-8"),
        ])
        .output()
        .expect("spawn pdf2");
    assert_eq!(output.status.code(), Some(2));
    assert!(!out.0.exists());
    assert!(String::from_utf8_lossy(&output.stderr).contains("error:"));
}

#[test]
fn attach_embeds_a_file_and_round_trips_its_bytes() {
    let payload = temp_path("bin");
    std::fs::write(&payload.0, b"attachment bytes").expect("write payload");
    let out = temp_path("pdf");
    let output = binary()
        .args([
            "attach",
            fixture("text.pdf").to_str().expect("utf-8"),
            "note.bin",
            payload.0.to_str().expect("utf-8"),
            "--description",
            "A note",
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
    let files = document.embedded_files().expect("embedded files");
    let file = files
        .iter()
        .find(|file| file.name == "note.bin")
        .expect("attached file present");
    assert_eq!(file.description.as_deref(), Some("A note"));
    assert_eq!(
        document.embedded_file_data(file).expect("data"),
        b"attachment bytes"
    );
}

#[test]
fn attachment_lifecycle_updates_and_removes_through_the_cli() {
    let payload = temp_path("lifecycle-first.bin");
    let initial = b"attachment bytes";
    std::fs::write(&payload.0, initial).expect("write payload");
    let replacement = temp_path("lifecycle-second.bin");
    let updated_bytes = b"updated attachment bytes";
    std::fs::write(&replacement.0, updated_bytes).expect("write replacement");
    let file = fixture("text.pdf");
    let file = file.to_str().expect("utf-8");
    let payload = payload.0.to_str().expect("utf-8");
    let replacement = replacement.0.to_str().expect("utf-8");

    let attached = temp_path("lifecycle-attached.pdf");
    let attached_path = attached.0.to_str().expect("utf-8");
    let output = assert_ok(&run(&[
        "attach",
        file,
        "note.bin",
        payload,
        "--description",
        "Initial note",
        "--out",
        attached_path,
    ]));
    assert!(output.contains("attached `note.bin`"), "{output}");

    let listed = assert_ok(&run(&["attachments", attached_path, "--json"]));
    assert!(listed.contains("\"name\":\"note.bin\""), "{listed}");
    assert!(
        listed.contains("\"description\":\"Initial note\""),
        "{listed}"
    );
    let extracted = run(&["attachments", attached_path, "--extract", "note.bin"]);
    assert!(
        extracted.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&extracted.stderr)
    );
    assert_eq!(extracted.stdout, initial);

    let updated = temp_path("lifecycle-updated.pdf");
    let updated_path = updated.0.to_str().expect("utf-8");
    let output = assert_ok(&run(&[
        "update-attachment",
        attached_path,
        "note.bin",
        replacement,
        "--description",
        "Updated note",
        "--relationship",
        "Data",
        "--out",
        updated_path,
        "--json",
    ]));
    assert!(output.contains("\"name\":\"note.bin\""), "{output}");
    assert!(
        output.contains("\"description\":\"Updated note\""),
        "{output}"
    );
    assert!(output.contains("\"relationship\":\"Data\""), "{output}");
    assert!(
        output.contains(&format!("\"bytes\":{}", updated_bytes.len())),
        "{output}"
    );

    let listed = assert_ok(&run(&["attachments", updated_path, "--json"]));
    assert!(
        listed.contains("\"description\":\"Updated note\""),
        "{listed}"
    );
    assert_eq!(
        listed.matches("\"name\":\"note.bin\"").count(),
        1,
        "update must not duplicate the listing: {listed}"
    );
    let extracted = run(&["attachments", updated_path, "--extract", "note.bin"]);
    assert!(
        extracted.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&extracted.stderr)
    );
    assert_eq!(extracted.stdout, updated_bytes);
    let saved = std::fs::read(&updated.0).expect("read updated");
    let document = pdf2::Document::open(&saved[..]).expect("reopen updated");
    let files = document.embedded_files().expect("embedded files");
    assert_eq!(files.len(), 1);
    assert_eq!(files[0].name, "note.bin");
    assert_eq!(files[0].description.as_deref(), Some("Updated note"));
    assert_eq!(
        document
            .embedded_file_data(&files[0])
            .expect("updated data"),
        updated_bytes
    );
    let pdf2::Object::Dictionary(spec) = document.get_object(files[0].id).expect("filespec object")
    else {
        panic!("the filespec is a dictionary");
    };
    assert_eq!(
        spec.get(b"AFRelationship"),
        Some(&pdf2::Object::Name(b"Data".to_vec()))
    );

    let removed = temp_path("lifecycle-removed.pdf");
    let removed_path = removed.0.to_str().expect("utf-8");
    let output = assert_ok(&run(&[
        "remove-attachment",
        updated_path,
        "note.bin",
        "--out",
        removed_path,
        "--json",
    ]));
    assert!(output.contains("\"name\":\"note.bin\""), "{output}");
    let listed = assert_ok(&run(&["attachments", removed_path, "--json"]));
    assert!(listed.contains("\"attachments\":[]"), "{listed}");
    let saved = std::fs::read(&removed.0).expect("read removed");
    let document = pdf2::Document::open(&saved[..]).expect("reopen removed");
    assert!(
        document
            .embedded_files()
            .expect("embedded files")
            .is_empty()
    );
}

#[test]
fn page_attachment_removal_and_lifecycle_refusals() {
    let seed = temp_path("lifecycle-page.pdf");
    let base = std::fs::read(fixture("text.pdf")).expect("read fixture");
    let mut edit =
        pdf2::MutableDocument::new(pdf2::Document::open(&base[..]).expect("open fixture"));
    edit.attach_file_to_page(
        0,
        "page.txt",
        b"page bytes",
        Some("Page note"),
        Some("Data"),
    )
    .expect("attach to page");
    std::fs::write(&seed.0, edit.save_incremental().expect("save seeded")).expect("write seed");
    let seed_path = seed.0.to_str().expect("utf-8");
    let payload = temp_path("lifecycle-refusal.bin");
    std::fs::write(&payload.0, b"payload").expect("write payload");
    let payload_path = payload.0.to_str().expect("utf-8");

    let attached = assert_ok(&run(&["associated-files", seed_path, "--json"]));
    assert!(attached.contains("\"filename\":\"page.txt\""), "{attached}");

    let detached = temp_path("lifecycle-detached.pdf");
    let detached_path = detached.0.to_str().expect("utf-8");
    let output = assert_ok(&run(&[
        "remove-page-attachment",
        seed_path,
        "--page",
        "1",
        "--name",
        "page.txt",
        "--out",
        detached_path,
        "--json",
    ]));
    assert!(output.contains("\"page\":1"), "{output}");
    assert!(output.contains("\"name\":\"page.txt\""), "{output}");
    let saved = std::fs::read(&detached.0).expect("read detached");
    let document = pdf2::Document::open(&saved[..]).expect("reopen detached");
    assert!(
        document.associated_files().expect("associated").is_empty(),
        "the page /AF array is pruned"
    );
    let files = document.embedded_files().expect("embedded files");
    assert_eq!(files.len(), 1, "the embedded file itself stays");
    assert_eq!(files[0].name, "page.txt");
    assert_eq!(
        document.embedded_file_data(&files[0]).expect("page data"),
        b"page bytes"
    );

    let missing_page_out = temp_path("lifecycle-missing-page.pdf");
    let missing_page_out_path = missing_page_out.0.to_str().expect("utf-8");
    assert_refused(
        &[
            "remove-page-attachment",
            detached_path,
            "--page",
            "1",
            "--name",
            "page.txt",
            "--out",
            missing_page_out_path,
        ],
        &missing_page_out,
        2,
    );
    let missing_name_out = temp_path("lifecycle-missing-name.pdf");
    let missing_name_out_path = missing_name_out.0.to_str().expect("utf-8");
    assert_refused(
        &[
            "remove-page-attachment",
            seed_path,
            "--page",
            "1",
            "--name",
            "missing.txt",
            "--out",
            missing_name_out_path,
        ],
        &missing_name_out,
        2,
    );
    let out_of_range = temp_path("lifecycle-page-range.pdf");
    let out_of_range_path = out_of_range.0.to_str().expect("utf-8");
    assert_refused(
        &[
            "remove-page-attachment",
            seed_path,
            "--page",
            "9",
            "--name",
            "page.txt",
            "--out",
            out_of_range_path,
        ],
        &out_of_range,
        2,
    );
    let zero_page = temp_path("lifecycle-page-zero.pdf");
    let zero_page_path = zero_page.0.to_str().expect("utf-8");
    assert_refused(
        &[
            "remove-page-attachment",
            seed_path,
            "--page",
            "0",
            "--name",
            "page.txt",
            "--out",
            zero_page_path,
        ],
        &zero_page,
        1,
    );
    let no_name = temp_path("lifecycle-no-name.pdf");
    let no_name_path = no_name.0.to_str().expect("utf-8");
    assert_refused(
        &[
            "remove-page-attachment",
            seed_path,
            "--page",
            "1",
            "--out",
            no_name_path,
        ],
        &no_name,
        1,
    );

    let update_missing = temp_path("lifecycle-update-missing.pdf");
    let update_missing_path = update_missing.0.to_str().expect("utf-8");
    assert_refused(
        &[
            "update-attachment",
            seed_path,
            "missing.txt",
            payload_path,
            "--out",
            update_missing_path,
        ],
        &update_missing,
        2,
    );
    let update_no_payload = temp_path("lifecycle-update-payload.pdf");
    let update_no_payload_path = update_no_payload.0.to_str().expect("utf-8");
    assert_refused(
        &[
            "update-attachment",
            seed_path,
            "page.txt",
            "absent-payload.bin",
            "--out",
            update_no_payload_path,
        ],
        &update_no_payload,
        2,
    );
    let remove_missing = temp_path("lifecycle-remove-missing.pdf");
    let remove_missing_path = remove_missing.0.to_str().expect("utf-8");
    assert_refused(
        &[
            "remove-attachment",
            seed_path,
            "missing.txt",
            "--out",
            remove_missing_path,
        ],
        &remove_missing,
        2,
    );
}
