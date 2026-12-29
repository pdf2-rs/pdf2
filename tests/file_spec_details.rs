//! Complete `/Filespec` detail reading and authoring (§7.11.2.2, Table 44).

use pdf2::{Document, FileSpecDetails, MutableDocument, Object, ObjectId, RelatedFileSpec};

fn pdf(objects: &[String]) -> Vec<u8> {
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
    out
}

fn detailed_pdf() -> Vec<u8> {
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /Names << /EmbeddedFiles << /Names [(doc.txt) 4 0 R] >> >> /AF [4 0 R] >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>".into(),
        "<< /Type /Filespec /FS /Unix /F (doc.txt) /UF (doc-unicode.txt) /DOS (DOC.TXT) /Mac (doc.txt) /Unix (/tmp/doc.txt) /ID [<0102> <0304>] /V true /Desc (A document) /AFRelationship /Data /EF << /F 5 0 R >> /RF << /F [6 0 R] >> >>".into(),
        "<< /Length 5 >>\nstream\nhello\nendstream".into(),
        "<< /Type /Filespec /FS /DOS /F (related.txt) /ID [<aa> <bb>] /V false /RF << /F [<< /Type /Filespec /F (nested.bin) >>] >> >>".into(),
    ])
}

#[test]
fn reads_all_table_44_entries_and_related_specs() {
    let bytes = detailed_pdf();
    let document = Document::open(&bytes[..]).expect("opens");
    let embedded = document.embedded_files().expect("embedded");
    assert_eq!(embedded.len(), 1);
    let details = document
        .embedded_file_details(&embedded[0])
        .expect("embedded details");
    assert_eq!(details.object, Some(embedded[0].id));
    assert_eq!(details.fs.as_deref(), Some("Unix"));
    assert_eq!(details.f.as_deref(), Some("doc.txt"));
    assert_eq!(details.uf.as_deref(), Some("doc-unicode.txt"));
    assert_eq!(details.dos.as_deref(), Some("DOC.TXT"));
    assert_eq!(details.mac.as_deref(), Some("doc.txt"));
    assert_eq!(details.unix.as_deref(), Some("/tmp/doc.txt"));
    assert_eq!(details.id, Some([vec![0x01, 0x02], vec![0x03, 0x04]]));
    assert_eq!(details.volatile, Some(true));
    assert_eq!(details.related.len(), 1);
    let related = &details.related[0];
    assert_eq!(related.key, "F");
    assert_eq!(related.files.len(), 1);
    let target = &related.files[0];
    assert_eq!(target.object, Some(ObjectId::new(6, 0)));
    assert_eq!(target.fs.as_deref(), Some("DOS"));
    assert_eq!(target.f.as_deref(), Some("related.txt"));
    assert_eq!(target.id, Some([vec![0xaa], vec![0xbb]]));
    assert_eq!(target.volatile, Some(false));
    assert_eq!(target.related.len(), 1);
    assert_eq!(target.related[0].key, "F");
    assert_eq!(target.related[0].files.len(), 1);
    let nested = &target.related[0].files[0];
    assert_eq!(
        nested.object, None,
        "an inline related spec keeps no target id"
    );
    assert_eq!(nested.f.as_deref(), Some("nested.bin"));

    let by_id = document.file_spec_detail(embedded[0].id).expect("by id");
    assert_eq!(by_id, details);

    let associated = document.associated_files().expect("associated");
    assert_eq!(associated.len(), 1);
    let associated_details = document
        .associated_file_details(&associated[0].1)
        .expect("associated details");
    assert_eq!(associated_details, details);
}

#[test]
fn authoring_updates_fs_id_v_and_rf_and_preserves_other_entries() {
    let bytes = detailed_pdf();
    let before = Document::open(&bytes[..]).expect("opens");
    let embedded = before.embedded_files().expect("embedded");
    let spec_id = embedded[0].id;
    let mut edit = MutableDocument::new(before);
    let details = FileSpecDetails {
        object: Some(spec_id),
        fs: Some("URL".into()),
        id: Some([b"first".to_vec(), b"second".to_vec()]),
        volatile: Some(false),
        related: vec![RelatedFileSpec {
            key: "UF".into(),
            files: vec![
                FileSpecDetails {
                    object: Some(ObjectId::new(6, 0)),
                    ..FileSpecDetails::default()
                },
                FileSpecDetails {
                    f: Some("inline.txt".into()),
                    fs: Some("Mac".into()),
                    ..FileSpecDetails::default()
                },
            ],
        }],
        // The setter preserves the existing filename/OS entries instead of
        // replacing them from these fields.
        f: Some("ignored.txt".into()),
        uf: None,
        dos: None,
        mac: None,
        unix: None,
    };
    edit.set_embedded_file_details("doc.txt", &details)
        .expect("set details");
    let saved = edit.save_incremental().expect("save");
    let reopened = Document::open(&saved[..]).expect("reopens");
    let files = reopened.embedded_files().expect("files");
    assert_eq!(files.len(), 1);
    assert_eq!(files[0].filename.as_deref(), Some("doc-unicode.txt"));
    assert_eq!(files[0].description.as_deref(), Some("A document"));
    assert_eq!(
        reopened.embedded_file_data(&files[0]).expect("data"),
        b"hello"
    );
    let associated = reopened.associated_files().expect("associated");
    assert_eq!(associated.len(), 1);
    assert_eq!(associated[0].1.filename.as_deref(), Some("doc-unicode.txt"));
    assert_eq!(associated[0].1.description.as_deref(), Some("A document"));
    assert_eq!(associated[0].1.relationship.as_deref(), Some("Data"));

    let read = reopened
        .embedded_file_details(&files[0])
        .expect("details after edit");
    assert_eq!(read.fs.as_deref(), Some("URL"));
    assert_eq!(read.id, Some([b"first".to_vec(), b"second".to_vec()]));
    assert_eq!(read.volatile, Some(false));
    assert_eq!(read.f.as_deref(), Some("doc.txt"), "filename is preserved");
    assert_eq!(read.uf.as_deref(), Some("doc-unicode.txt"));
    assert_eq!(read.dos.as_deref(), Some("DOC.TXT"));
    assert_eq!(read.mac.as_deref(), Some("doc.txt"));
    assert_eq!(read.unix.as_deref(), Some("/tmp/doc.txt"));
    assert_eq!(read.related.len(), 1);
    assert_eq!(read.related[0].key, "UF");
    assert_eq!(read.related[0].files.len(), 2);
    assert_eq!(read.related[0].files[0].object, Some(ObjectId::new(6, 0)));
    assert_eq!(read.related[0].files[1].object, None);
    assert_eq!(read.related[0].files[1].f.as_deref(), Some("inline.txt"));
    assert_eq!(read.related[0].files[1].fs.as_deref(), Some("Mac"));

    let Object::Dictionary(spec) = reopened.get_object(spec_id).expect("spec") else {
        panic!("the filespec is a dictionary");
    };
    assert_eq!(
        spec.get(b"AFRelationship"),
        Some(&Object::Name(b"Data".to_vec()))
    );
    assert!(spec.get(b"EF").is_some(), "/EF is preserved");
    assert!(spec.get(b"Desc").is_some(), "/Desc is preserved");

    // The associated-file setter updates the same `/Filespec` through its id.
    let mut associated_edit = MutableDocument::new(reopened);
    let cleared = FileSpecDetails {
        object: Some(spec_id),
        ..FileSpecDetails::default()
    };
    associated_edit
        .set_associated_file_details(&associated[0].1, &cleared)
        .expect("clear details");
    let saved = associated_edit.save_incremental().expect("save clear");
    let reopened = Document::open(&saved[..]).expect("reopens clear");
    let read = reopened.file_spec_detail(spec_id).expect("cleared details");
    assert_eq!(read.fs, None);
    assert_eq!(read.id, None);
    assert_eq!(read.volatile, None);
    assert!(read.related.is_empty());
    assert_eq!(read.uf.as_deref(), Some("doc-unicode.txt"));
    assert_eq!(
        reopened
            .embedded_file_data(&reopened.embedded_files().expect("files")[0])
            .expect("data still decodes"),
        b"hello"
    );
}

fn malformed_pdf(spec: &str) -> Vec<u8> {
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /Names << /EmbeddedFiles << /Names [(a.txt) 4 0 R] >> >> >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>".into(),
        spec.into(),
        "<< /Length 1 >>\nstream\na\nendstream".into(),
    ])
}

#[test]
fn malformed_id_and_v_are_refused() {
    for (spec, what) in [
        (
            "<< /Type /Filespec /F (a.txt) /ID [<01>] /EF << /F 5 0 R >> >>",
            "one-element /ID",
        ),
        (
            "<< /Type /Filespec /F (a.txt) /ID [<01> <02> <03>] /EF << /F 5 0 R >> >>",
            "three-element /ID",
        ),
        (
            "<< /Type /Filespec /F (a.txt) /ID [<01> 7] /EF << /F 5 0 R >> >>",
            "non-string /ID entry",
        ),
        (
            "<< /Type /Filespec /F (a.txt) /V (yes) /EF << /F 5 0 R >> >>",
            "non-boolean /V",
        ),
        (
            "<< /Type /Filespec /F (a.txt) /FS 7 /EF << /F 5 0 R >> >>",
            "non-name /FS",
        ),
        (
            "<< /Type /Filespec /F (a.txt) /RF 7 /EF << /F 5 0 R >> >>",
            "non-dictionary /RF",
        ),
        (
            "<< /Type /Filespec /F (a.txt) /RF << /F 7 0 R >> /EF << /F 5 0 R >> >>",
            "non-array related files",
        ),
    ] {
        let bytes = malformed_pdf(spec);
        let document = Document::open(&bytes[..]).expect("opens");
        let file = document.embedded_files().expect("embedded")[0].clone();
        assert!(
            document.embedded_file_details(&file).is_err(),
            "{what} must be refused"
        );
    }
}

#[test]
fn invalid_fs_oversized_and_bad_related_refs_refuse_atomically() {
    let bytes = detailed_pdf();
    let mut edit = MutableDocument::new(Document::open(&bytes[..]).expect("opens"));
    let base = |fs: Option<&str>| FileSpecDetails {
        fs: fs.map(str::to_owned),
        ..FileSpecDetails::default()
    };

    assert!(
        edit.set_embedded_file_details("doc.txt", &base(Some("NFS")))
            .is_err(),
        "an unknown /FS value is refused"
    );
    assert!(edit.changes().is_empty(), "a refused /FS leaves no change");

    let oversized = "x".repeat(4097);
    assert!(
        edit.set_embedded_file_details("doc.txt", &base(Some(&oversized)))
            .is_err(),
        "an oversized /FS is refused"
    );
    assert!(edit.changes().is_empty());

    let oversized_id = FileSpecDetails {
        id: Some([vec![0; 64 * 1024 + 1], Vec::new()]),
        ..FileSpecDetails::default()
    };
    assert!(
        edit.set_embedded_file_details("doc.txt", &oversized_id)
            .is_err(),
        "an oversized /ID string is refused"
    );
    assert!(edit.changes().is_empty());

    let missing_ref = FileSpecDetails {
        related: vec![RelatedFileSpec {
            key: "F".into(),
            files: vec![FileSpecDetails {
                object: Some(ObjectId::new(99, 0)),
                ..FileSpecDetails::default()
            }],
        }],
        ..FileSpecDetails::default()
    };
    assert!(
        edit.set_embedded_file_details("doc.txt", &missing_ref)
            .is_err(),
        "a missing related reference is refused"
    );
    assert!(edit.changes().is_empty());

    let non_dict_ref = FileSpecDetails {
        related: vec![RelatedFileSpec {
            key: "F".into(),
            files: vec![FileSpecDetails {
                object: Some(ObjectId::new(5, 0)),
                ..FileSpecDetails::default()
            }],
        }],
        ..FileSpecDetails::default()
    };
    assert!(
        edit.set_embedded_file_details("doc.txt", &non_dict_ref)
            .is_err(),
        "a related reference that is not a dictionary is refused"
    );
    assert!(edit.changes().is_empty());

    let inline_bad_fs = FileSpecDetails {
        related: vec![RelatedFileSpec {
            key: "F".into(),
            files: vec![FileSpecDetails {
                fs: Some("NFS".into()),
                ..FileSpecDetails::default()
            }],
        }],
        ..FileSpecDetails::default()
    };
    assert!(
        edit.set_embedded_file_details("doc.txt", &inline_bad_fs)
            .is_err(),
        "an inline related spec is validated too"
    );
    assert!(edit.changes().is_empty());

    assert!(
        edit.set_embedded_file_details("missing.txt", &base(Some("URL")))
            .is_err(),
        "an unknown attachment name is refused"
    );
    assert!(edit.changes().is_empty());
}

#[test]
fn related_id_copies_hit_the_aggregate_byte_budget() {
    let id = format!("<{}>", "AB".repeat(64 * 1024));
    let refs = "2 0 R ".repeat(4096);
    let bytes = pdf(&[
        format!("<< /Type /Filespec /F (root.txt) /RF << /F [{refs}] >> >>"),
        format!("<< /Type /Filespec /F (big.txt) /ID [{id} {id}] >>"),
    ]);
    let document = Document::open(&bytes[..]).expect("opens");
    let error = document
        .file_spec_detail(ObjectId::new(1, 0))
        .expect_err("4096 related specs with two 64 KiB /ID strings exceed the byte budget");
    assert!(
        matches!(
            error,
            pdf2::Error::TooMany { what, .. } if what == "the copied file specification bytes"
        ),
        "unexpected error: {error:?}"
    );
}

#[test]
fn large_id_within_the_per_string_cap_is_read() {
    let id = format!("<{}>", "00".repeat(64 * 1024));
    let bytes = pdf(&[format!(
        "<< /Type /Filespec /F (big.txt) /ID [{id} {id}] >>"
    )]);
    let document = Document::open(&bytes[..]).expect("opens");
    let details = document
        .file_spec_detail(ObjectId::new(1, 0))
        .expect("a 64 KiB /ID string fits both caps");
    let id = details.id.expect("id");
    assert_eq!(id[0].len(), 64 * 1024);
    assert_eq!(id[1].len(), 64 * 1024);
}
