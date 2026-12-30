//! Portfolio collection item values `/CI` reading and authoring (§7.11.4.1,
//! Table 45; §12.3.5).

use pdf2::{Document, Error, MutableDocument, Object};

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

fn base() -> Vec<u8> {
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>".into(),
    ])
}

fn reopened(edit: MutableDocument) -> Document {
    Document::open(edit.save_incremental().expect("saves")).expect("opens")
}

#[test]
fn set_read_clear_round_trip_preserves_other_entries() {
    let mut edit = MutableDocument::new(Document::open(base()).expect("opens"));
    edit.attach_file("zeta.txt", b"zeta", Some("last"))
        .expect("attach zeta");
    edit.attach_file("alpha.txt", b"alpha", Some("first"))
        .expect("attach alpha");
    edit.set_collection_item_value("zeta.txt", "Title", Some("Zeta"))
        .expect("set zeta title");
    edit.set_collection_item_value("alpha.txt", "Title", Some("Alpha"))
        .expect("set alpha title");
    edit.set_collection_item_value("alpha.txt", "Author", Some("Ada"))
        .expect("set alpha author");
    edit.set_collection_item_value("alpha.txt", "Title", Some("Alpha 2"))
        .expect("replace alpha title");

    let document = reopened(edit);
    let files = document.embedded_files().expect("embedded files");
    assert_eq!(files.len(), 2);
    assert_eq!(
        document.embedded_file_data(&files[0]).expect("data"),
        b"alpha"
    );
    let id_by_name = |name: &str| files.iter().find(|f| f.name == name).unwrap().id;

    let items = document.collection_item_values().expect("item values");
    assert_eq!(items.len(), 2);
    assert_eq!(items[0].file_spec, "alpha.txt");
    assert_eq!(items[0].object, id_by_name("alpha.txt"));
    assert_eq!(
        items[0].values,
        vec![
            pdf2::CollectionItemValue {
                key: "Author".into(),
                value: "Ada".into(),
            },
            pdf2::CollectionItemValue {
                key: "Title".into(),
                value: "Alpha 2".into(),
            },
        ]
    );
    assert_eq!(items[1].file_spec, "zeta.txt");
    assert_eq!(items[1].object, id_by_name("zeta.txt"));
    assert_eq!(
        items[1].values,
        vec![pdf2::CollectionItemValue {
            key: "Title".into(),
            value: "Zeta".into(),
        }]
    );

    let mut edit = MutableDocument::new(document);
    edit.clear_collection_item_value("alpha.txt", "Author")
        .expect("clear author");
    let document = reopened(edit);
    let items = document
        .collection_item_values()
        .expect("values after clear");
    assert_eq!(
        items[0].values,
        vec![pdf2::CollectionItemValue {
            key: "Title".into(),
            value: "Alpha 2".into(),
        }]
    );
    let alpha_id = items[0].object;
    let Object::Dictionary(spec) = document.get_object(alpha_id).expect("spec") else {
        panic!("spec is not a dictionary");
    };
    assert!(matches!(spec.get(b"F"), Some(Object::String(_))));
    assert!(matches!(spec.get(b"UF"), Some(Object::String(_))));
    assert!(matches!(spec.get(b"EF"), Some(Object::Dictionary(_))));
    assert!(matches!(spec.get(b"Desc"), Some(Object::String(_))));
    assert!(spec.get(b"CI").is_some());

    let mut edit = MutableDocument::new(document);
    edit.set_collection_item_value("alpha.txt", "Title", None)
        .expect("remove last alpha value");
    let document = reopened(edit);
    let items = document
        .collection_item_values()
        .expect("values after removing all");
    assert!(items[0].values.is_empty());
    let Object::Dictionary(spec) = document.get_object(alpha_id).expect("spec") else {
        panic!("spec is not a dictionary");
    };
    assert!(spec.get(b"CI").is_none(), "empty /CI is removed");
    assert!(matches!(spec.get(b"F"), Some(Object::String(_))));
    assert!(matches!(spec.get(b"Desc"), Some(Object::String(_))));
}

#[test]
fn reads_existing_ci_sorted_and_empty_when_absent() {
    let bytes = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /Names << /EmbeddedFiles << /Names [(b.bin) 5 0 R (a.bin) 4 0 R] >> >> >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>".into(),
        "<< /Type /Filespec /F (a.bin) /CI << /Title (Doc) /Author (Ada) >> /EF << /F 6 0 R >> >>".into(),
        "<< /Type /Filespec /F (b.bin) /EF << /F 7 0 R >> >>".into(),
        "<< /Length 1 >>\nstream\nA\nendstream".into(),
        "<< /Length 1 >>\nstream\nB\nendstream".into(),
    ]);
    let document = Document::open(&bytes[..]).expect("opens");
    let items = document.collection_item_values().expect("reads");
    assert_eq!(items.len(), 2);
    assert_eq!(items[0].file_spec, "a.bin");
    assert_eq!(items[0].object.number, 4);
    assert_eq!(
        items[0].values,
        vec![
            pdf2::CollectionItemValue {
                key: "Author".into(),
                value: "Ada".into(),
            },
            pdf2::CollectionItemValue {
                key: "Title".into(),
                value: "Doc".into(),
            },
        ]
    );
    assert_eq!(items[1].file_spec, "b.bin");
    assert_eq!(items[1].object.number, 5);
    assert!(items[1].values.is_empty());
}

#[test]
fn rejects_missing_duplicate_malformed_and_caps() {
    let mut edit = MutableDocument::new(Document::open(base()).expect("opens"));
    edit.attach_file("doc.txt", b"data", None).expect("attach");
    assert!(matches!(
        edit.set_collection_item_value("missing.txt", "Title", Some("x")),
        Err(Error::Malformed { .. })
    ));
    assert!(matches!(
        edit.clear_collection_item_value("missing.txt", "Title"),
        Err(Error::Malformed { .. })
    ));
    assert!(matches!(
        edit.set_collection_item_value("doc.txt", "", Some("x")),
        Err(Error::Malformed { .. })
    ));
    let long = "k".repeat(4097);
    assert!(matches!(
        edit.set_collection_item_value("doc.txt", &long, Some("x")),
        Err(Error::TooMany { .. })
    ));
    let long_value = "v".repeat(4097);
    assert!(matches!(
        edit.set_collection_item_value("doc.txt", "Title", Some(&long_value)),
        Err(Error::TooMany { .. })
    ));

    let non_dict = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /Names << /EmbeddedFiles << /Names [(a.bin) 4 0 R] >> >> >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>".into(),
        "<< /Type /Filespec /F (a.bin) /CI (oops) >>".into(),
    ]);
    let document = Document::open(&non_dict[..]).expect("opens");
    assert!(matches!(
        document.collection_item_values(),
        Err(Error::Malformed { .. })
    ));
    let mut edit = MutableDocument::new(Document::open(&non_dict[..]).expect("opens"));
    assert!(matches!(
        edit.set_collection_item_value("a.bin", "Title", Some("x")),
        Err(Error::Malformed { .. })
    ));

    let wrong_value = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /Names << /EmbeddedFiles << /Names [(a.bin) 4 0 R] >> >> >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>".into(),
        "<< /Type /Filespec /F (a.bin) /CI << /Title 42 >> >>".into(),
    ]);
    let document = Document::open(&wrong_value[..]).expect("opens");
    assert!(matches!(
        document.collection_item_values(),
        Err(Error::Malformed { .. })
    ));

    let oversized_value = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /Names << /EmbeddedFiles << /Names [(a.bin) 4 0 R] >> >> >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>".into(),
        format!("<< /Type /Filespec /F (a.bin) /CI << /Title ({}) >> >>", "v".repeat(4097)),
    ]);
    let document = Document::open(&oversized_value[..]).expect("opens");
    assert!(matches!(
        document.collection_item_values(),
        Err(Error::TooMany { .. })
    ));

    let mut entries = String::new();
    for index in 0..4097 {
        entries.push_str(&format!("/K{index} (v) "));
    }
    let oversized_dict = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /Names << /EmbeddedFiles << /Names [(a.bin) 4 0 R] >> >> >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>".into(),
        format!("<< /Type /Filespec /F (a.bin) /CI << {entries}>> >>"),
    ]);
    let document = Document::open(&oversized_dict[..]).expect("opens");
    assert!(matches!(
        document.collection_item_values(),
        Err(Error::TooMany { .. })
    ));

    let mut edit = MutableDocument::new(Document::open(&oversized_dict[..]).expect("opens"));
    assert!(matches!(
        edit.set_collection_item_value("a.bin", "Extra", Some("x")),
        Err(Error::TooMany { .. })
    ));

    let duplicate = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /Names << /EmbeddedFiles << /Names [(a.bin) 4 0 R (a.bin) 5 0 R] >> >> >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>".into(),
        "<< /Type /Filespec /F (a.bin) >>".into(),
        "<< /Type /Filespec /F (a.bin) >>".into(),
    ]);
    let mut edit = MutableDocument::new(Document::open(&duplicate[..]).expect("opens"));
    assert!(matches!(
        edit.set_collection_item_value("a.bin", "Title", Some("x")),
        Err(Error::Malformed { .. })
    ));
}
