use pdf2::{AttachmentIntegrity, AttachmentParameters, Document, MutableDocument};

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

fn plain() -> Vec<u8> {
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] >>",
    ])
}

fn reopened(edit: MutableDocument) -> Document {
    Document::open(edit.save_incremental().expect("saves")).expect("opens")
}

fn md5_hello() -> [u8; 16] {
    [
        0x5d, 0x41, 0x40, 0x2a, 0xbc, 0x4b, 0x2a, 0x76, 0xb9, 0x71, 0x9d, 0x91, 0x10, 0x17, 0xc5,
        0x92,
    ]
}

#[test]
fn verify_attachment_checks_size_and_checksum() {
    let mut edit = MutableDocument::new(Document::open(plain()).expect("opens"));
    edit.attach_file("report.txt", b"hello", Some("desc"))
        .expect("attaches");
    edit.set_attachment_parameters(
        "report.txt",
        &AttachmentParameters {
            size: Some(5),
            checksum: Some(md5_hello().to_vec()),
            ..AttachmentParameters::default()
        },
    )
    .expect("sets parameters");
    let document = reopened(edit);
    assert_eq!(
        document
            .verify_attachment("report.txt")
            .expect("verifies")
            .expect("present"),
        AttachmentIntegrity {
            size: Some(5),
            computed_size: 5,
            size_matches: Some(true),
            checksum: Some(md5_hello().to_vec()),
            computed_checksum: md5_hello(),
            checksum_matches: Some(true),
        }
    );
    assert_eq!(
        document.verify_attachment("missing.txt").expect("verifies"),
        None
    );

    let mut edit = MutableDocument::new(Document::open(plain()).expect("opens"));
    edit.attach_file("report.txt", b"hello", None)
        .expect("attaches");
    edit.set_attachment_parameters(
        "report.txt",
        &AttachmentParameters {
            size: Some(4),
            checksum: Some(b"abcd".to_vec()),
            ..AttachmentParameters::default()
        },
    )
    .expect("sets parameters");
    let document = reopened(edit);
    let tampered = document
        .verify_attachment("report.txt")
        .expect("verifies")
        .expect("present");
    assert_eq!(tampered.size, Some(4));
    assert_eq!(tampered.computed_size, 5);
    assert_eq!(tampered.size_matches, Some(false));
    assert_eq!(tampered.checksum.as_deref(), Some(b"abcd".as_slice()));
    assert_eq!(tampered.computed_checksum, md5_hello());
    assert_eq!(tampered.checksum_matches, Some(false));

    let mut edit = MutableDocument::new(Document::open(plain()).expect("opens"));
    edit.attach_file("report.txt", b"hello", None)
        .expect("attaches");
    let document = reopened(edit);
    let absent = document
        .verify_attachment("report.txt")
        .expect("verifies")
        .expect("present");
    assert_eq!(absent.size, None);
    assert_eq!(absent.size_matches, None);
    assert_eq!(absent.checksum, None);
    assert_eq!(absent.checksum_matches, None);
    assert_eq!(absent.computed_size, 5);
    assert_eq!(absent.computed_checksum, md5_hello());
}

#[test]
fn verify_attachment_refuses_malformed_params_and_decoded_stream_errors() {
    let malformed_params = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /Names << /EmbeddedFiles 6 0 R >> >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] >>",
        "<< /Type /Filespec /F (a.txt) /UF (a.txt) /EF << /F 5 0 R >> >>",
        "<< /Type /EmbeddedFile /Length 5 /Params 42 >>\nstream\nhello\nendstream",
        "<< /Names [(a.txt) 4 0 R] >>",
    ]);
    let document = Document::open(malformed_params).expect("opens");
    assert!(document.verify_attachment("a.txt").is_err());

    let bad_size = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /Names << /EmbeddedFiles 6 0 R >> >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] >>",
        "<< /Type /Filespec /F (a.txt) /UF (a.txt) /EF << /F 5 0 R >> >>",
        "<< /Type /EmbeddedFile /Length 5 /Params << /Size -1 >> >>\nstream\nhello\nendstream",
        "<< /Names [(a.txt) 4 0 R] >>",
    ]);
    let document = Document::open(bad_size).expect("opens");
    assert!(document.verify_attachment("a.txt").is_err());

    let bad_filter = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /Names << /EmbeddedFiles 6 0 R >> >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] >>",
        "<< /Type /Filespec /F (a.txt) /UF (a.txt) /EF << /F 5 0 R >> >>",
        "<< /Type /EmbeddedFile /Filter /FlateDecode /Length 4 >>\nstream\nxxxx\nendstream",
        "<< /Names [(a.txt) 4 0 R] >>",
    ]);
    let document = Document::open(bad_filter).expect("opens");
    assert!(document.verify_attachment("a.txt").is_err());
}
