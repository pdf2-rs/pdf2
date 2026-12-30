//! `/Info` `/Trapped` and custom string entries (§14.3.3): bounded reads,
//! overlay and builder authoring, preservation and encryption.

use std::collections::BTreeMap;

use pdf2::{
    Document, DocumentBuilder, DocumentInfo, Error, InfoExtras, InfoTrapped, MutableDocument, Rect,
};

fn pdf(objects: &[String], trailer_extra: &str) -> Vec<u8> {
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
            "trailer\n<< /Size {} /Root 1 0 R {trailer_extra} >>\nstartxref\n{xref}\n%%EOF\n",
            objects.len() + 1
        )
        .as_bytes(),
    );
    out
}

fn document_with_info(info: &str) -> Document {
    Document::open(pdf(
        &[
            "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
            "<< /Type /Pages /Kids [] /Count 0 >>".to_owned(),
            info.to_owned(),
        ],
        "/Info 3 0 R",
    ))
    .expect("opens")
}

fn extras_with(entries: &[(&str, &str)], trapped: Option<InfoTrapped>) -> InfoExtras {
    InfoExtras {
        trapped,
        entries: entries
            .iter()
            .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
            .collect::<BTreeMap<_, _>>(),
    }
}

#[test]
fn info_reads_trapped_and_custom_string_entries() {
    let document = document_with_info(
        "<< /Title (Hello) /Trapped /True /Custom (value) /Other <4869> /Skipped 42 >>",
    );
    let fields = document.info_fields().expect("fields").expect("present");
    assert_eq!(fields.title.as_deref(), Some("Hello"));
    let extras = document.info_extras().expect("extras").expect("present");
    assert_eq!(
        extras,
        extras_with(
            &[("Custom", "value"), ("Other", "Hi")],
            Some(InfoTrapped::True)
        )
    );
    assert_eq!(
        document.info_trapped().expect("trapped"),
        Some(InfoTrapped::True)
    );

    let unknown = document_with_info("<< /Trapped /Unknown >>");
    assert_eq!(
        unknown.info_trapped().expect("trapped"),
        Some(InfoTrapped::Unknown)
    );
    let false_trapped = document_with_info("<< /Trapped /False >>");
    assert_eq!(
        false_trapped.info_trapped().expect("trapped"),
        Some(InfoTrapped::False)
    );
    let null = document_with_info("<< /Trapped null /Custom (x) >>");
    assert_eq!(null.info_trapped().expect("trapped"), None);
    assert_eq!(
        null.info_extras().expect("extras"),
        Some(extras_with(&[("Custom", "x")], None))
    );
    assert_eq!(InfoTrapped::from_name("True"), Some(InfoTrapped::True));
    assert_eq!(InfoTrapped::from_name("/True"), None);
    assert_eq!(InfoTrapped::True.as_str(), "True");
    assert_eq!(InfoTrapped::False.as_str(), "False");
    assert_eq!(InfoTrapped::Unknown.as_str(), "Unknown");
}

#[test]
fn info_refuses_bad_trapped_values_and_oversized_custom_entries() {
    for info in ["<< /Trapped /Maybe >>", "<< /Trapped (True) >>"] {
        let document = document_with_info(info);
        assert!(matches!(
            document.info_trapped(),
            Err(Error::Malformed { .. })
        ));
        assert!(matches!(
            document.info_extras(),
            Err(Error::Malformed { .. })
        ));
    }
    let long = "x".repeat(4097);
    let document = document_with_info(&format!("<< /Custom ({long}) >>"));
    assert!(matches!(
        document.info_extras(),
        Err(Error::TooMany {
            what: "a text string",
            limit: 4096
        })
    ));
    let key = "k".repeat(4097);
    let document = document_with_info(&format!("<< /{key} (value) >>"));
    assert!(matches!(
        document.info_extras(),
        Err(Error::TooMany {
            what: "a name-key string",
            limit: 4096
        })
    ));
}

#[test]
fn mutable_info_extras_round_trip_preserve_and_clear() {
    let base = document_with_info("<< /Title (Hello) /Trapped /True /Custom (value) >>");
    let mut edit = MutableDocument::new(base);
    edit.set_info_trapped(Some(InfoTrapped::False))
        .expect("set trapped");
    let reopened = Document::open(edit.save_incremental().expect("save")).expect("reopen");
    assert_eq!(
        reopened
            .info_fields()
            .expect("fields")
            .expect("present")
            .title
            .as_deref(),
        Some("Hello")
    );
    assert_eq!(
        reopened.info_extras().expect("extras").expect("present"),
        extras_with(&[("Custom", "value")], Some(InfoTrapped::False))
    );

    let mut edit = MutableDocument::new(reopened);
    edit.set_info_entry("Another", Some("second"))
        .expect("set entry");
    let reopened = Document::open(edit.save_incremental().expect("save")).expect("reopen");
    assert_eq!(
        reopened.info_extras().expect("extras").expect("present"),
        extras_with(
            &[("Another", "second"), ("Custom", "value")],
            Some(InfoTrapped::False)
        )
    );

    let mut edit = MutableDocument::new(reopened);
    edit.set_info_fields(&DocumentInfo {
        title: Some("Updated".to_owned()),
        ..DocumentInfo::default()
    })
    .expect("replace standard fields");
    let reopened = Document::open(edit.save_incremental().expect("save")).expect("reopen");
    let fields = reopened.info_fields().expect("fields").expect("present");
    assert_eq!(fields.title.as_deref(), Some("Updated"));
    assert_eq!(
        reopened.info_extras().expect("extras").expect("present"),
        extras_with(
            &[("Another", "second"), ("Custom", "value")],
            Some(InfoTrapped::False)
        )
    );

    let mut edit = MutableDocument::new(reopened);
    edit.remove_info_entry("Another").expect("remove entry");
    edit.set_info_trapped(None).expect("clear trapped");
    let reopened = Document::open(edit.save_incremental().expect("save")).expect("reopen");
    assert_eq!(
        reopened.info_extras().expect("extras").expect("present"),
        extras_with(&[("Custom", "value")], None)
    );

    let mut edit = MutableDocument::new(reopened);
    edit.set_info_extras(&InfoExtras::default())
        .expect("clear extras");
    let reopened = Document::open(edit.save_incremental().expect("save")).expect("reopen");
    assert_eq!(
        reopened.info_extras().expect("extras").expect("present"),
        InfoExtras::default()
    );
    assert_eq!(
        reopened
            .info_fields()
            .expect("fields")
            .expect("present")
            .title
            .as_deref(),
        Some("Updated")
    );
}

#[test]
fn mutable_info_setters_validate_before_mutating() {
    let base = || document_with_info("<< /Title (Hello) /Trapped /True >>");
    for (name, expected) in [
        (
            "",
            Error::Malformed {
                what: "a custom /Info key must not be empty",
                offset: None,
            },
        ),
        (
            "Title",
            Error::Malformed {
                what: "a custom /Info key must not be a standard key",
                offset: None,
            },
        ),
        (
            "Trapped",
            Error::Malformed {
                what: "a custom /Info key must not be a standard key",
                offset: None,
            },
        ),
        (
            "a\0b",
            Error::Malformed {
                what: "a custom /Info key must not contain NUL",
                offset: None,
            },
        ),
    ] {
        let mut edit = MutableDocument::new(base());
        let error = edit.set_info_entry(name, Some("v")).expect_err("refused");
        assert_eq!(error, expected);
        assert!(edit.changes().is_empty(), "refusal wrote no object");
    }
    let long = "x".repeat(4097);
    for error in [
        MutableDocument::new(base())
            .set_info_entry(&long, Some("v"))
            .expect_err("long key"),
        MutableDocument::new(base())
            .set_info_entry("Custom", Some(&long))
            .expect_err("long value"),
        MutableDocument::new(base())
            .set_info_extras(&InfoExtras {
                trapped: Some(InfoTrapped::Unknown),
                entries: extras_with(&[("Custom", &long)], None).entries,
            })
            .expect_err("long extras value"),
    ] {
        assert!(matches!(
            error,
            Error::TooMany {
                what: "a text string" | "a name-key string",
                limit: 4096
            }
        ));
    }
    let mut edit = MutableDocument::new(base());
    assert!(
        edit.set_info_extras(&extras_with(&[("Custom", &long)], None))
            .is_err()
    );
    assert!(edit.changes().is_empty(), "extras refusal wrote no object");

    let mut edit = MutableDocument::new(base());
    edit.set_info_trapped(Some(InfoTrapped::False))
        .expect("set trapped");
    assert!(edit.set_info_entry("Custom", Some(&long)).is_err());
    let reopened = Document::open(edit.save_incremental().expect("save")).expect("reopen");
    assert_eq!(
        reopened.info_extras().expect("extras").expect("present"),
        extras_with(&[], Some(InfoTrapped::False))
    );
}

#[test]
fn builder_info_extras_round_trip_preserve_clear_and_encrypt() {
    let mut builder = DocumentBuilder::new();
    builder
        .set_info_fields(&DocumentInfo {
            title: Some("Builder title".to_owned()),
            ..DocumentInfo::default()
        })
        .expect("set fields");
    builder
        .set_info_trapped(Some(InfoTrapped::True))
        .expect("set trapped");
    builder
        .set_info_entry("Custom", Some("value"))
        .expect("set entry");
    let reopened = Document::open(builder.save().expect("save")).expect("reopen");
    assert_eq!(
        reopened
            .info_fields()
            .expect("fields")
            .expect("present")
            .title
            .as_deref(),
        Some("Builder title")
    );
    assert_eq!(
        reopened.info_extras().expect("extras").expect("present"),
        extras_with(&[("Custom", "value")], Some(InfoTrapped::True))
    );

    let mut builder = DocumentBuilder::new();
    builder.add_page(Rect::new(0.0, 0.0, 100.0, 100.0), "");
    builder
        .set_info_fields(&DocumentInfo {
            author: Some("Ada".to_owned()),
            ..DocumentInfo::default()
        })
        .expect("set fields");
    builder
        .set_info_extras(&extras_with(
            &[("Custom", "value")],
            Some(InfoTrapped::Unknown),
        ))
        .expect("set extras");
    builder
        .set_info_fields(&DocumentInfo {
            title: Some("Updated".to_owned()),
            ..DocumentInfo::default()
        })
        .expect("update fields preserving extras");
    let invalid = builder.set_info_entry("Custom", Some(&"x".repeat(4097)));
    assert!(matches!(
        invalid,
        Err(Error::TooMany {
            what: "a text string",
            limit: 4096
        })
    ));
    let reopened = Document::open(builder.save().expect("save")).expect("reopen");
    assert_eq!(
        reopened
            .info_fields()
            .expect("fields")
            .expect("present")
            .title
            .as_deref(),
        Some("Updated")
    );
    assert_eq!(
        reopened.info_extras().expect("extras").expect("present"),
        extras_with(&[("Custom", "value")], Some(InfoTrapped::Unknown))
    );

    let mut builder = DocumentBuilder::new();
    builder
        .set_info_fields(&DocumentInfo {
            title: Some("Secret title".to_owned()),
            ..DocumentInfo::default()
        })
        .expect("set fields");
    builder
        .set_info_trapped(Some(InfoTrapped::False))
        .expect("set trapped");
    builder
        .set_info_entry("Custom", Some("Secret custom"))
        .expect("set entry");
    builder.remove_info_entry("Absent").expect("remove absent");
    builder.encrypt(b"user", b"owner", -4);
    let bytes = builder.save().expect("save encrypted");
    assert!(!String::from_utf8_lossy(&bytes).contains("Secret custom"));
    let reopened = Document::open_with_password(bytes, b"user").expect("reopen encrypted");
    assert_eq!(
        reopened
            .info_fields()
            .expect("fields")
            .expect("present")
            .title
            .as_deref(),
        Some("Secret title")
    );
    assert_eq!(
        reopened.info_extras().expect("extras").expect("present"),
        extras_with(&[("Custom", "Secret custom")], Some(InfoTrapped::False))
    );

    let mut builder = DocumentBuilder::new();
    builder
        .set_info_trapped(Some(InfoTrapped::True))
        .expect("trapped");
    builder
        .set_info_entry("Custom", Some("value"))
        .expect("entry");
    builder.set_info_trapped(None).expect("clear trapped");
    builder.remove_info_entry("Custom").expect("remove entry");
    let reopened = Document::open(builder.save().expect("save")).expect("reopen");
    assert_eq!(
        reopened.info_extras().expect("extras").expect("present"),
        InfoExtras::default()
    );
}

#[test]
fn info_extras_entry_ceiling_is_checked_before_building() {
    let entries = |count: usize| -> BTreeMap<String, String> {
        (0..count)
            .map(|index| (format!("k{index}"), "v".to_owned()))
            .collect()
    };
    let too_many = InfoExtras {
        trapped: None,
        entries: entries(4097),
    };
    let expected = Error::TooMany {
        what: "/Info entries",
        limit: 4096,
    };

    let mut edit = MutableDocument::new(document_with_info(
        "<< /Title (Hello) /Trapped /True /Custom (value) >>",
    ));
    assert_eq!(
        edit.set_info_extras(&too_many).expect_err("refused"),
        expected
    );
    assert!(edit.changes().is_empty(), "refusal wrote no object");

    let mut builder = DocumentBuilder::new();
    builder
        .set_info_fields(&DocumentInfo {
            title: Some("Keep".to_owned()),
            ..DocumentInfo::default()
        })
        .expect("set fields");
    assert_eq!(
        builder.set_info_extras(&too_many).expect_err("refused"),
        expected
    );
    let reopened = Document::open(builder.save().expect("save")).expect("reopen");
    assert_eq!(
        reopened
            .info_fields()
            .expect("fields")
            .expect("present")
            .title
            .as_deref(),
        Some("Keep")
    );
    assert_eq!(
        reopened.info_extras().expect("extras"),
        Some(InfoExtras::default())
    );

    // Standard fields and `/Trapped` count toward the ceiling.
    let with_trapped = InfoExtras {
        trapped: Some(InfoTrapped::Unknown),
        entries: entries(4096),
    };
    let mut edit = MutableDocument::new(document_with_info("<< /Title (Hello) >>"));
    assert_eq!(
        edit.set_info_extras(&with_trapped).expect_err("refused"),
        expected
    );
    assert!(edit.changes().is_empty(), "refusal wrote no object");

    // Exactly 4096 custom entries still fit and round-trip.
    let at_cap = InfoExtras {
        trapped: None,
        entries: entries(4096),
    };
    let mut builder = DocumentBuilder::new();
    builder
        .set_info_extras(&at_cap)
        .expect("at-cap extras accepted");
    let reopened = Document::open(builder.save().expect("save")).expect("reopen");
    assert_eq!(
        reopened.info_extras().expect("extras").expect("present"),
        at_cap
    );
}
