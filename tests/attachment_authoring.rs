//! Embedded-file and associated-file authoring round trips through the overlay.

use pdf2::{Document, Error, MutableDocument, Object};

const TEXT: &[u8] = include_bytes!("fixtures/text.pdf");

fn opened() -> Document {
    Document::open(TEXT).expect("text.pdf opens")
}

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

#[test]
fn attach_update_and_remove_round_trip_through_incremental_save() {
    let mut edit = MutableDocument::new(opened());
    edit.attach_file("b.txt", b"second", Some("Second file"))
        .expect("attach b");
    edit.attach_file_with_relationship("a.txt", b"first", None, Some("Data"))
        .expect("attach a");
    edit.update_attachment("a.txt", b"first-updated", Some("Updated"), Some("Source"))
        .expect("update a");
    let saved = edit.save_incremental().expect("save");
    assert!(saved.starts_with(TEXT));

    let reopened = Document::open(&saved[..]).expect("reopens");
    let files = reopened.embedded_files().expect("files");
    assert_eq!(files.len(), 2, "update must not duplicate the tree entry");
    assert_eq!(files[0].name, "a.txt");
    assert_eq!(files[0].filename.as_deref(), Some("a.txt"));
    assert_eq!(files[0].description.as_deref(), Some("Updated"));
    assert_eq!(
        reopened.embedded_file_data(&files[0]).expect("a"),
        b"first-updated"
    );
    assert_eq!(files[1].name, "b.txt");
    assert_eq!(files[1].description.as_deref(), Some("Second file"));
    assert_eq!(
        reopened.embedded_file_data(&files[1]).expect("b"),
        b"second"
    );
    let Object::Dictionary(spec) = reopened.get_object(files[0].id).expect("spec") else {
        panic!("the filespec is a dictionary");
    };
    assert_eq!(
        spec.get(b"AFRelationship"),
        Some(&Object::Name(b"Source".to_vec()))
    );

    let mut cleared = MutableDocument::new(Document::open(&saved[..]).expect("reopen"));
    cleared
        .update_attachment("a.txt", b"third", None, None)
        .expect("clear metadata");
    let saved = cleared.save_incremental().expect("save");
    let reopened = Document::open(&saved[..]).expect("reopens");
    let files = reopened.embedded_files().expect("files");
    assert_eq!(files.len(), 2);
    assert_eq!(files[0].description, None);
    assert_eq!(reopened.embedded_file_data(&files[0]).expect("a"), b"third");
    let Object::Dictionary(spec) = reopened.get_object(files[0].id).expect("spec") else {
        panic!("the filespec is a dictionary");
    };
    assert_eq!(spec.get(b"AFRelationship"), None);

    let mut removal = MutableDocument::new(Document::open(&saved[..]).expect("reopen"));
    removal.remove_attachment("b.txt").expect("remove b");
    let saved = removal.save_incremental().expect("save");
    let reopened = Document::open(&saved[..]).expect("reopens");
    let files = reopened.embedded_files().expect("files");
    assert_eq!(files.len(), 1);
    assert_eq!(files[0].name, "a.txt");
    let mut empty = MutableDocument::new(Document::open(&saved[..]).expect("reopen"));
    empty.remove_attachment("a.txt").expect("remove last");
    let saved = empty.save_incremental().expect("save");
    let reopened = Document::open(&saved[..]).expect("reopens");
    assert!(reopened.embedded_files().expect("files").is_empty());
    let catalog = reopened.catalog().expect("catalog");
    assert_eq!(
        catalog.as_dict().and_then(|dict| dict.get(b"Names")),
        None,
        "an empty Names dictionary is pruned"
    );
}

#[test]
fn update_rewrites_uf_desc_relationship_and_preserves_filespec_id() {
    let bytes = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /Names << /EmbeddedFiles << /Names [(key.txt) 4 0 R] >> >> >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>".into(),
        "<< /Type /Filespec /F (old.txt) /UF (old.txt) /Desc (Old) /EF << /F 5 0 R >> >>".into(),
        "<< /Length 3 >>\nstream\nold\nendstream".into(),
    ]);
    let before = Document::open(&bytes[..]).expect("opens");
    let old_id = before.embedded_files().expect("files")[0].id;
    let mut edit = MutableDocument::new(before);
    edit.update_attachment("key.txt", b"new data", Some("New"), Some("Data"))
        .expect("update");
    let saved = edit.save_incremental().expect("save");
    let reopened = Document::open(&saved[..]).expect("reopens");
    let files = reopened.embedded_files().expect("files");
    assert_eq!(files.len(), 1);
    assert_eq!(
        files[0].id, old_id,
        "the existing Filespec object is updated"
    );
    assert_eq!(files[0].filename.as_deref(), Some("key.txt"));
    assert_eq!(files[0].description.as_deref(), Some("New"));
    assert_eq!(
        reopened.embedded_file_data(&files[0]).expect("data"),
        b"new data"
    );
    let Object::Dictionary(spec) = reopened.get_object(old_id).expect("spec") else {
        panic!("the filespec is a dictionary");
    };
    assert_eq!(
        spec.get(b"AFRelationship"),
        Some(&Object::Name(b"Data".to_vec()))
    );
}

#[test]
fn page_af_attach_update_and_remove_round_trip() {
    let mut edit = MutableDocument::new(opened());
    edit.attach_file_to_page(0, "page.txt", b"page data", Some("Page file"), Some("Data"))
        .expect("attach to page");
    let saved = edit.save_incremental().expect("save");
    let reopened = Document::open(&saved[..]).expect("reopens");
    let embedded = reopened.embedded_files().expect("embedded");
    assert_eq!(embedded.len(), 1);
    assert_eq!(embedded[0].name, "page.txt");
    assert_eq!(
        reopened.embedded_file_data(&embedded[0]).expect("data"),
        b"page data"
    );
    let associated = reopened.associated_files().expect("associated");
    assert_eq!(associated.len(), 1);
    assert_eq!(associated[0].0, Some(0));
    assert_eq!(associated[0].1.filename.as_deref(), Some("page.txt"));
    assert_eq!(associated[0].1.description.as_deref(), Some("Page file"));
    assert_eq!(associated[0].1.relationship.as_deref(), Some("Data"));
    assert_eq!(
        reopened
            .associated_file_data(&associated[0].1)
            .expect("page data"),
        b"page data"
    );

    let mut duplicate = MutableDocument::new(Document::open(&saved[..]).expect("reopen"));
    assert!(
        duplicate
            .attach_file_to_page(0, "page.txt", b"other", None, None)
            .is_err(),
        "a duplicate on the page is refused"
    );

    let mut updated = MutableDocument::new(Document::open(&saved[..]).expect("reopen"));
    updated
        .update_attachment("page.txt", b"new data", Some("New"), Some("Source"))
        .expect("update shared filespec");
    let saved = updated.save_incremental().expect("save");
    let reopened = Document::open(&saved[..]).expect("reopens");
    let associated = reopened.associated_files().expect("associated");
    assert_eq!(associated[0].1.description.as_deref(), Some("New"));
    assert_eq!(associated[0].1.relationship.as_deref(), Some("Source"));
    assert_eq!(
        reopened
            .associated_file_data(&associated[0].1)
            .expect("updated data"),
        b"new data"
    );

    let mut detached = MutableDocument::new(Document::open(&saved[..]).expect("reopen"));
    detached
        .remove_page_attachment(0, "page.txt")
        .expect("remove association");
    let saved = detached.save_incremental().expect("save");
    let reopened = Document::open(&saved[..]).expect("reopens");
    assert!(
        reopened.associated_files().expect("associated").is_empty(),
        "the page /AF array is pruned"
    );
    let embedded = reopened.embedded_files().expect("embedded");
    assert_eq!(embedded.len(), 1, "the embedded file itself stays");
    assert_eq!(
        reopened.embedded_file_data(&embedded[0]).expect("data"),
        b"new data"
    );
    assert!(
        MutableDocument::new(Document::open(&saved[..]).expect("reopen"))
            .remove_page_attachment(0, "page.txt")
            .is_err(),
        "removing a missing page association is refused"
    );
}

#[test]
fn remove_attachment_clears_catalog_and_page_af_and_keeps_other_names() {
    let bytes = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /Names << /Dests << /x 3 0 R >> /EmbeddedFiles 4 0 R >> /AF [5 0 R] >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /AF [5 0 R 6 0 R] >>".into(),
        "<< /Names [(a.txt) 5 0 R (keep.txt) 6 0 R] >>".into(),
        "<< /Type /Filespec /F (a.txt) /UF (a.txt) /EF << /F 7 0 R >> >>".into(),
        "<< /Type /Filespec /F (keep.txt) /UF (keep.txt) /EF << /F 8 0 R >> >>".into(),
        "<< /Length 1 >>\nstream\na\nendstream".into(),
        "<< /Length 4 >>\nstream\nkeep\nendstream".into(),
    ]);
    let mut edit = MutableDocument::new(Document::open(&bytes[..]).expect("opens"));
    edit.remove_attachment("a.txt").expect("remove a");
    let saved = edit.save_incremental().expect("save");
    let reopened = Document::open(&saved[..]).expect("reopens");
    let embedded = reopened.embedded_files().expect("embedded");
    assert_eq!(embedded.len(), 1);
    assert_eq!(embedded[0].name, "keep.txt");
    assert_eq!(
        reopened.embedded_file_data(&embedded[0]).expect("keep"),
        b"keep"
    );
    let associated = reopened.associated_files().expect("associated");
    assert_eq!(associated.len(), 1);
    assert_eq!(associated[0].0, Some(0));
    assert_eq!(associated[0].1.filename.as_deref(), Some("keep.txt"));
    let catalog = reopened.catalog().expect("catalog");
    let Object::Dictionary(catalog) = catalog else {
        panic!("catalog is a dictionary");
    };
    assert_eq!(catalog.get(b"AF"), None, "the catalog /AF array is pruned");
    let Some(Object::Dictionary(names)) = catalog.get(b"Names").cloned() else {
        panic!("/Names exists for the other name tree");
    };
    assert!(names.get(b"Dests").is_some(), "unrelated name trees stay");
    assert!(names.get(b"EmbeddedFiles").is_some());
    let page_id = reopened
        .pages()
        .expect("pages")
        .first()
        .and_then(|page| page.id)
        .expect("indirect page");
    let Object::Dictionary(page) = reopened.get_object(page_id).expect("page") else {
        panic!("page is a dictionary");
    };
    let Some(Object::Array(af)) = page.get(b"AF") else {
        panic!("page /AF remains with the kept entry");
    };
    assert_eq!(af.len(), 1);
}

#[test]
fn attachment_authoring_rejects_invalid_names_duplicates_and_malformed_trees() {
    let mut edit = MutableDocument::new(opened());
    for bad in [
        "",
        "/",
        "dir/file.txt",
        "dir\\file.txt",
        ".",
        "..",
        "bad\0name",
    ] {
        assert!(edit.attach_file(bad, b"x", None).is_err(), "name {bad:?}");
        assert!(
            edit.attach_file_to_page(0, bad, b"x", None, None).is_err(),
            "page name {bad:?}"
        );
        assert!(edit.update_attachment(bad, b"x", None, None).is_err());
        assert!(edit.remove_attachment(bad).is_err());
        assert!(edit.remove_page_attachment(0, bad).is_err());
    }
    assert!(
        edit.update_attachment("missing.txt", b"x", None, None)
            .is_err()
    );
    assert!(edit.remove_attachment("missing.txt").is_err());
    assert!(edit.remove_page_attachment(0, "missing.txt").is_err());
    assert!(
        edit.attach_file_to_page(9, "out.txt", b"x", None, None)
            .is_err()
    );
    assert!(edit.remove_page_attachment(9, "out.txt").is_err());
    assert!(edit.attach_file("ok.txt", b"one", None).is_ok());
    assert!(
        edit.attach_file("ok.txt", b"two", None).is_err(),
        "duplicate tree name"
    );
    assert!(edit.attach_file("dir/ok.txt", b"x", None).is_err());

    let malformed = [
        "<< /Type /Catalog /Pages 2 0 R /Names << /EmbeddedFiles (oops) >> >>",
        "<< /Type /Catalog /Pages 2 0 R /Names << /EmbeddedFiles << /Names [(a.txt) 4 0 R (odd)] >> >>",
        "<< /Type /Catalog /Pages 2 0 R /Names << /EmbeddedFiles << /Names [(a.txt) 4] >> >>",
        "<< /Type /Catalog /Pages 2 0 R /Names << /EmbeddedFiles << /Kids 4 >> >>",
    ];
    for catalog in malformed {
        let bytes = pdf(&[
            catalog.to_owned(),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>".into(),
            "<< /Type /Filespec /F (a.txt) >>".into(),
        ]);
        let mut edit = MutableDocument::new(Document::open(&bytes[..]).expect("opens"));
        assert!(
            matches!(
                edit.attach_file("new.txt", b"x", None),
                Err(Error::Malformed { .. })
            ),
            "malformed tree refused: {catalog}"
        );
        assert!(edit.update_attachment("a.txt", b"x", None, None).is_err());
        assert!(edit.remove_attachment("a.txt").is_err());
    }

    let full_af = "4 0 R ".repeat(4096);
    let bytes = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /AF [{full_af}] >>"),
        "<< /Type /Filespec /F (a.txt) >>".into(),
    ]);
    let mut edit = MutableDocument::new(Document::open(&bytes[..]).expect("opens"));
    assert!(matches!(
        edit.attach_file_to_page(0, "new.txt", b"x", None, None),
        Err(Error::TooMany {
            what: "/AF entries",
            limit: 4096
        })
    ));

    let bytes = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /AF 4 >>".into(),
        "<< /Type /Filespec /F (a.txt) >>".into(),
    ]);
    let mut edit = MutableDocument::new(Document::open(&bytes[..]).expect("opens"));
    assert!(
        edit.attach_file_to_page(0, "new.txt", b"x", None, None)
            .is_err(),
        "malformed /AF is refused"
    );
}
