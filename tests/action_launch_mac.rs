//! Reading and authoring `/Launch` action `/Mac` compatibility entries
//! (§12.6.4.6, Table 207).

use pdf2::{
    Dictionary, Document, Error, LaunchMacDetail, MutableDocument, Object, ObjectId, PdfString,
    Stream,
};

fn build_pdf(objects: &[String]) -> Vec<u8> {
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::with_capacity(objects.len());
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

fn mac_dict() -> Dictionary {
    let mut dict = Dictionary::new();
    dict.insert("F", Object::string(b"legacy".to_vec()));
    dict.insert("D", Object::string(b"Mac Dir".to_vec()));
    dict.insert("P", Object::string(b"/q".to_vec()));
    dict.insert("O", Object::string(b"print".to_vec()));
    dict.insert("X", Object::string(b"keep".to_vec()));
    dict
}

fn open_mac_dict() -> Dictionary {
    let mut dict = Dictionary::new();
    dict.insert("F", Object::string(b"open-mac".to_vec()));
    dict.insert("D", Object::string(b"Open Dir".to_vec()));
    dict.insert("P", Object::string(b"-x".to_vec()));
    dict.insert("O", Object::string(b"print".to_vec()));
    dict
}

fn mac_array() -> Object {
    Object::Array(vec![
        Object::Integer(1),
        Object::Integer(2),
        Object::string(b"three".to_vec()),
        Object::name("Four"),
    ])
}

// Objects: 1 catalog with a /Mac open action, 2 pages, 3 page, 4 link with a
// full /Mac dictionary, /F, /NewWindow and /Next, 5 link with an opaque string
// /Mac, 6 link with a URI action carrying /Mac, 7 link launch without /Mac,
// 8 link without an action, 9 non-annotation dictionary, 10 link with an
// indirect /Mac array, 11 array value, 12 link with a null /Mac, 13 link with
// an integer /Mac, 14 link with a name /Mac, 15 link with a boolean /Mac.
fn fixture() -> Vec<u8> {
    build_pdf(&[
        r"<< /Type /Catalog /Pages 2 0 R /OpenAction << /S /Launch /Mac << /F (open-mac) /D (Open Dir) /P (-x) /O (print) >> >> >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R 5 0 R 6 0 R 7 0 R 8 0 R 9 0 R 10 0 R 12 0 R 13 0 R 14 0 R 15 0 R] >>".to_owned(),
        r"<< /Type /Annot /Subtype /Link /Rect [0 0 10 10] /Contents (keep) /A << /S /Launch /F (app.exe) /NewWindow true /Next << /S /URI /URI (https://next.example) >> /Mac << /F (legacy) /D (Mac Dir) /P (/q) /O (print) /X (keep) >> >> >>".to_owned(),
        r"<< /Type /Annot /Subtype /Link /Rect [0 0 10 10] /A << /S /Launch /Mac (opaque string) >> >>".to_owned(),
        "<< /Type /Annot /Subtype /Link /Rect [0 0 10 10] /A << /S /URI /URI (https://old.example) /Mac << /F (ignored) >> >> >>".to_owned(),
        "<< /Type /Annot /Subtype /Link /Rect [0 0 10 10] /A << /S /Launch /F (plain.exe) >> >>".to_owned(),
        "<< /Type /Annot /Subtype /Link /Rect [0 0 10 10] >>".to_owned(),
        "<< /NotAnAnnotation true >>".to_owned(),
        "<< /Type /Annot /Subtype /Link /Rect [0 0 10 10] /A << /S /Launch /Mac 11 0 R >> >>".to_owned(),
        "[1 2 (three) /Four]".to_owned(),
        "<< /Type /Annot /Subtype /Link /Rect [0 0 10 10] /A << /S /Launch /Mac null >> >>".to_owned(),
        "<< /Type /Annot /Subtype /Link /Rect [0 0 10 10] /A << /S /Launch /Mac 42 >> >>".to_owned(),
        "<< /Type /Annot /Subtype /Link /Rect [0 0 10 10] /A << /S /Launch /Mac /MacName >> >>".to_owned(),
        "<< /Type /Annot /Subtype /Link /Rect [0 0 10 10] /A << /S /Launch /Mac true >> >>".to_owned(),
    ])
}

#[test]
fn reads_mac_values_preserving_types() {
    let doc = Document::open(&fixture()[..]).expect("opens");
    let details = doc
        .page_annotation_launch_mac_details(0)
        .expect("reads mac entries");
    assert_eq!(details.len(), 11);
    assert_eq!(
        details[0],
        Some(LaunchMacDetail {
            value: Object::Dictionary(mac_dict()),
        })
    );
    assert_eq!(
        details[1],
        Some(LaunchMacDetail {
            value: Object::string(b"opaque string".to_vec()),
        })
    );
    assert_eq!(details[2], None);
    assert_eq!(details[3], None);
    assert_eq!(details[4], None);
    assert_eq!(details[5], None);
    assert_eq!(details[6], Some(LaunchMacDetail { value: mac_array() }));
    assert_eq!(details[7], None);
    assert_eq!(
        details[8],
        Some(LaunchMacDetail {
            value: Object::Integer(42),
        })
    );
    assert_eq!(
        details[9],
        Some(LaunchMacDetail {
            value: Object::name("MacName"),
        })
    );
    assert_eq!(
        details[10],
        Some(LaunchMacDetail {
            value: Object::Boolean(true),
        })
    );
    assert_eq!(
        doc.open_action_launch_mac_detail()
            .expect("reads open action mac"),
        Some(LaunchMacDetail {
            value: Object::Dictionary(open_mac_dict()),
        })
    );
}

#[test]
fn caps_mac_entries_and_arrays() {
    let mut fillers = String::new();
    for index in 0..=4096 {
        fillers.push_str(&format!(" /K{index} 0"));
    }

    let pdf = build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R] >>".to_owned(),
        format!(
            "<< /Type /Annot /Subtype /Link /Rect [0 0 10 10] /A << /S /Launch /Mac << {fillers} >> >> >>"
        ),
    ]);
    let doc = Document::open(&pdf[..]).expect("opens");
    assert_eq!(
        doc.page_annotation_launch_mac_details(0),
        Err(Error::TooMany {
            what: "a /Launch action /Mac dictionary's entries",
            limit: 4096,
        })
    );

    let mut array = String::new();
    for _ in 0..=4096 {
        array.push_str(" 0");
    }
    let pdf = build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R] >>".to_owned(),
        format!(
            "<< /Type /Annot /Subtype /Link /Rect [0 0 10 10] /A << /S /Launch /Mac [{array}] >> >>"
        ),
    ]);
    let doc = Document::open(&pdf[..]).expect("opens");
    assert_eq!(
        doc.page_annotation_launch_mac_details(0),
        Err(Error::TooMany {
            what: "a /Launch action /Mac array's entries",
            limit: 4096,
        })
    );

    let pdf = build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R] >>".to_owned(),
        format!(
            "<< /Type /Annot /Subtype /Link /Rect [0 0 10 10] /A << /S /Launch{fillers} /Mac (x) >> >>"
        ),
    ]);
    let doc = Document::open(&pdf[..]).expect("opens");
    assert_eq!(
        doc.page_annotation_launch_mac_details(0),
        Err(Error::TooMany {
            what: "a /Launch action dictionary's entries",
            limit: 4096,
        })
    );
}

#[test]
fn authors_round_trips_and_clears_mac_entries() {
    let fixture = fixture();
    let mut edit = MutableDocument::new(Document::open(&fixture[..]).expect("opens"));
    let mut new_dict = Dictionary::new();
    new_dict.insert("F", Object::string(b"new".to_vec()));
    new_dict.insert(
        "Weird",
        Object::Array(vec![Object::Integer(1), Object::Integer(2)]),
    );
    new_dict.insert("Flag", Object::Boolean(true));
    let detail = LaunchMacDetail {
        value: Object::Dictionary(new_dict.clone()),
    };
    edit.set_page_annotation_launch_mac_detail(0, 0, Some(&detail))
        .expect("updates mac entry");
    edit.set_page_annotation_launch_mac_detail(
        0,
        4,
        Some(&LaunchMacDetail {
            value: Object::string(b"new string".to_vec()),
        }),
    )
    .expect("creates launch action with mac entry");
    let saved = edit.save_incremental().expect("saves");
    let reopened = Document::open(&saved[..]).expect("reopens");

    let details = reopened
        .page_annotation_launch_mac_details(0)
        .expect("reads saved mac entries");
    assert_eq!(details[0], Some(detail.clone()));
    assert_eq!(
        details[4],
        Some(LaunchMacDetail {
            value: Object::string(b"new string".to_vec()),
        })
    );

    // Existing action keys, annotation keys and /Next survive.
    let link = reopened.get_object(ObjectId::new(4, 0)).expect("link");
    let dict = link.as_dict().expect("link dict");
    assert_eq!(
        dict.get(b"Contents")
            .and_then(|value| value.as_string())
            .map(PdfString::text_value),
        Some("keep".to_owned())
    );
    let action_dict = dict
        .get(b"A")
        .and_then(|value| value.as_dict())
        .expect("action dict");
    assert_eq!(
        action_dict.get(b"S").and_then(|v| v.as_name()),
        Some(b"Launch".as_slice())
    );
    assert_eq!(
        action_dict
            .get(b"F")
            .and_then(|v| v.as_string())
            .map(PdfString::text_value),
        Some("app.exe".to_owned())
    );
    assert!(matches!(
        action_dict.get(b"NewWindow"),
        Some(Object::Boolean(true))
    ));
    assert!(
        action_dict
            .get(b"Next")
            .and_then(|value| value.as_dict())
            .is_some()
    );
    assert_eq!(
        action_dict
            .get(b"Mac")
            .and_then(|value| value.as_dict())
            .cloned(),
        Some(new_dict)
    );

    // Clearing removes only /Mac and keeps the launch action intact.
    let mut edit = MutableDocument::new(reopened);
    edit.set_page_annotation_launch_mac_detail(0, 0, None)
        .expect("clears mac entry");
    let saved = edit.save_incremental().expect("saves cleared");
    let reopened = Document::open(&saved[..]).expect("reopens cleared");
    assert_eq!(
        reopened
            .page_annotation_launch_mac_details(0)
            .expect("reads cleared")[0],
        None
    );
    let link = reopened.get_object(ObjectId::new(4, 0)).expect("link");
    let dict = link.as_dict().expect("link dict");
    let action_dict = dict
        .get(b"A")
        .and_then(|value| value.as_dict())
        .expect("action dict");
    assert!(action_dict.get(b"Mac").is_none());
    assert_eq!(
        action_dict.get(b"S").and_then(|v| v.as_name()),
        Some(b"Launch".as_slice())
    );
    assert_eq!(
        action_dict
            .get(b"F")
            .and_then(|v| v.as_string())
            .map(PdfString::text_value),
        Some("app.exe".to_owned())
    );
    assert!(matches!(
        action_dict.get(b"NewWindow"),
        Some(Object::Boolean(true))
    ));
    assert!(action_dict.get(b"Next").is_some());
    // The open action's /Mac is untouched.
    assert!(
        reopened
            .open_action_launch_mac_detail()
            .expect("open")
            .is_some()
    );
}

#[test]
fn authoring_checks_caps_and_preserves_page_on_errors() {
    let mut fillers = String::new();
    for index in 0..4095 {
        fillers.push_str(&format!(" /K{index} 0"));
    }
    // Existing action has 4096 entries (/S plus 4095 fillers); adding /Mac
    // grows it to 4097 and is refused without changing the page.
    let pdf = build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R] >>".to_owned(),
        format!("<< /Type /Annot /Subtype /Link /Rect [0 0 10 10] /A << /S /Launch{fillers} >> >>"),
    ]);
    let mut edit = MutableDocument::new(Document::open(&pdf[..]).expect("opens"));
    let detail = LaunchMacDetail {
        value: Object::string(b"mac".to_vec()),
    };
    assert_eq!(
        edit.set_page_annotation_launch_mac_detail(0, 0, Some(&detail)),
        Err(Error::TooMany {
            what: "a /Launch action dictionary's entries",
            limit: 4096,
        })
    );
    assert!(matches!(
        edit.set_page_annotation_launch_mac_detail(
            0,
            0,
            Some(&LaunchMacDetail {
                value: Object::Null,
            }),
        ),
        Err(Error::Malformed { .. })
    ));
    assert!(matches!(
        edit.set_page_annotation_launch_mac_detail(
            0,
            0,
            Some(&LaunchMacDetail {
                value: Object::Stream(Stream::new(Dictionary::new(), Vec::new())),
            }),
        ),
        Err(Error::Malformed { .. })
    ));

    // A dictionary or array above the entry cap is refused.
    let mut big_dict = Dictionary::new();
    for index in 0..=4096 {
        big_dict.insert(format!("K{index}"), Object::Integer(0));
    }
    assert_eq!(
        edit.set_page_annotation_launch_mac_detail(
            0,
            0,
            Some(&LaunchMacDetail {
                value: Object::Dictionary(big_dict),
            }),
        ),
        Err(Error::TooMany {
            what: "a /Launch action /Mac dictionary's entries",
            limit: 4096,
        })
    );
    let big_array = Object::Array(vec![Object::Integer(0); 4097]);
    assert_eq!(
        edit.set_page_annotation_launch_mac_detail(
            0,
            0,
            Some(&LaunchMacDetail { value: big_array }),
        ),
        Err(Error::TooMany {
            what: "a /Launch action /Mac array's entries",
            limit: 4096,
        })
    );
    // Non-link annotation and out-of-range index are refused.
    assert!(
        edit.set_page_annotation_launch_mac_detail(0, 9, Some(&detail))
            .is_err()
    );
    assert!(
        edit.set_page_annotation_launch_mac_detail(0, 9, None)
            .is_err()
    );
    // The failed writes left the action and annotation unchanged.
    let saved = edit.save_incremental().expect("saves");
    let reopened = Document::open(&saved[..]).expect("reopens");
    assert_eq!(
        reopened
            .page_annotation_launch_mac_details(0)
            .expect("reads unchanged"),
        vec![None]
    );
    assert_eq!(
        reopened
            .get_object(ObjectId::new(4, 0))
            .expect("link")
            .as_dict()
            .expect("link dict")
            .get(b"A")
            .and_then(Object::as_dict)
            .map(Dictionary::len),
        Some(4096)
    );
}

#[test]
fn authoring_accepts_mac_at_entry_cap() {
    let mut fillers = String::new();
    for index in 0..4094 {
        fillers.push_str(&format!(" /K{index} 0"));
    }
    let pdf = build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R] >>".to_owned(),
        format!(
            "<< /Type /Annot /Subtype /Link /Rect [0 0 10 10] /A << /S /Launch /Mac (old){fillers} >> >>"
        ),
    ]);
    let mut edit = MutableDocument::new(Document::open(&pdf[..]).expect("opens"));
    let detail = LaunchMacDetail {
        value: Object::string(b"new".to_vec()),
    };
    edit.set_page_annotation_launch_mac_detail(0, 0, Some(&detail))
        .expect("replaces mac at action cap");
    let saved = edit.save_incremental().expect("saves");
    let reopened = Document::open(&saved[..]).expect("reopens");
    assert_eq!(
        reopened
            .page_annotation_launch_mac_details(0)
            .expect("reads"),
        vec![Some(detail.clone())]
    );

    let mut entries = String::new();
    for index in 0..4096 {
        entries.push_str(&format!(" /K{index} 0"));
    }
    let pdf = build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R] >>".to_owned(),
        format!(
            "<< /Type /Annot /Subtype /Link /Rect [0 0 10 10] /A << /S /Launch /Mac << {entries} >> >> >>"
        ),
    ]);
    let mut edit = MutableDocument::new(Document::open(&pdf[..]).expect("opens"));
    edit.set_page_annotation_launch_mac_detail(0, 0, Some(&detail))
        .expect("writes mac dictionary at cap");
    let saved = edit.save_incremental().expect("saves");
    let reopened = Document::open(&saved[..]).expect("reopens");
    assert_eq!(
        reopened
            .page_annotation_launch_mac_details(0)
            .expect("reads"),
        vec![Some(detail)]
    );
}
