//! Annotation `/AF` associated files: reading arrays and name trees and
//! authoring attachments atomically through the incremental overlay.

use pdf2::{Document, Error, MutableDocument, Rect};

const TEXT: &[u8] = include_bytes!("fixtures/text.pdf");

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
fn annotation_af_attach_round_trips_and_removes() {
    let mut edit = MutableDocument::new(Document::open(TEXT).expect("open"));
    let annotation_id = edit
        .add_square_annotation(
            0,
            Rect::new(10.0, 10.0, 80.0, 80.0),
            [0.0, 0.0, 1.0],
            None,
            2.0,
        )
        .expect("add square");
    let spec_id = edit
        .attach_file_to_annotation(
            0,
            0,
            "ann.txt",
            b"annotation bytes",
            Some("Annotation file"),
            Some("Data"),
        )
        .expect("attach to annotation");
    let saved = edit.save_incremental().expect("save");
    let reopened = Document::open(&saved[..]).expect("reopen");
    let files = reopened
        .page_annotation_associated_files(0, 0)
        .expect("annotation associated files");
    assert_eq!(files.len(), 1);
    let file = &files[0];
    assert_eq!(file.id, Some(spec_id));
    assert_eq!(file.filename.as_deref(), Some("ann.txt"));
    assert_eq!(file.description.as_deref(), Some("Annotation file"));
    assert_eq!(file.relationship.as_deref(), Some("Data"));
    assert!(file.stream.is_some());
    assert_eq!(
        reopened.associated_file_data(file).expect("decode"),
        b"annotation bytes"
    );
    assert!(
        reopened
            .associated_files()
            .expect("catalog/page")
            .is_empty(),
        "an annotation /AF is not a catalog or page association"
    );
    let embedded = reopened.embedded_files().expect("embedded");
    assert_eq!(embedded.len(), 1);
    assert_eq!(embedded[0].name, "ann.txt");
    assert_eq!(
        reopened
            .embedded_file_data(&embedded[0])
            .expect("embedded data"),
        b"annotation bytes"
    );
    let annotations = reopened.annotations().expect("annotations");
    assert_eq!(annotations[0].1.id, Some(annotation_id));
    assert_eq!(annotations[0].1.subtype, "Square");

    let mut removal = MutableDocument::new(Document::open(&saved[..]).expect("reopen"));
    removal
        .remove_annotation_attachment(0, 0, "ann.txt")
        .expect("remove annotation attachment");
    let saved = removal.save_incremental().expect("save removal");
    let reopened = Document::open(&saved[..]).expect("reopen removed");
    assert!(
        reopened
            .page_annotation_associated_files(0, 0)
            .expect("annotation files")
            .is_empty(),
        "the annotation /AF array is pruned"
    );
    let embedded = reopened.embedded_files().expect("embedded");
    assert_eq!(embedded.len(), 1, "the embedded file itself stays");
    assert_eq!(
        reopened
            .embedded_file_data(&embedded[0])
            .expect("embedded data"),
        b"annotation bytes"
    );
    let annotations = reopened.annotations().expect("annotations");
    assert_eq!(annotations[0].1.subtype, "Square");
    assert!(
        MutableDocument::new(Document::open(&saved[..]).expect("reopen"))
            .remove_annotation_attachment(0, 0, "ann.txt")
            .is_err(),
        "removing a missing annotation association is refused"
    );
}

#[test]
fn annotation_af_reads_and_edits_name_trees() {
    let bytes = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Annots [4 0 R] >>".into(),
        "<< /Type /Annot /Subtype /Square /Rect [10 10 40 40] /AF << /Kids [5 0 R] >> >>".into(),
        "<< /Names [(tree.txt) 6 0 R] >>".into(),
        "<< /Type /Filespec /UF (tree.txt) /Desc (Tree file) /AFRelationship /Source /EF << /F 7 0 R >> >>".into(),
        "<< /Length 9 >>\nstream\ntree data\nendstream".into(),
    ]);
    let document = Document::open(&bytes[..]).expect("open");
    let files = document
        .page_annotation_associated_files(0, 0)
        .expect("name tree files");
    assert_eq!(files.len(), 1);
    assert_eq!(files[0].filename.as_deref(), Some("tree.txt"));
    assert_eq!(files[0].description.as_deref(), Some("Tree file"));
    assert_eq!(files[0].relationship.as_deref(), Some("Source"));
    assert_eq!(
        document
            .associated_file_data(&files[0])
            .expect("decode tree"),
        b"tree data"
    );

    let mut edit = MutableDocument::new(Document::open(&bytes[..]).expect("reopen"));
    edit.attach_file_to_annotation(
        0,
        0,
        "added.txt",
        b"added bytes",
        Some("Added"),
        Some("Data"),
    )
    .expect("attach over name tree");
    let saved = edit.save_incremental().expect("save");
    let reopened = Document::open(&saved[..]).expect("reopen");
    let files = reopened
        .page_annotation_associated_files(0, 0)
        .expect("files after attach");
    assert_eq!(files.len(), 2);
    let names: Vec<Option<&str>> = files.iter().map(|file| file.filename.as_deref()).collect();
    assert_eq!(names, vec![Some("tree.txt"), Some("added.txt")]);
    assert_eq!(
        reopened
            .associated_file_data(&files[1])
            .expect("decode added"),
        b"added bytes"
    );

    let mut removal = MutableDocument::new(Document::open(&bytes[..]).expect("reopen"));
    removal
        .remove_annotation_attachment(0, 0, "tree.txt")
        .expect("remove from name tree");
    let saved = removal.save_incremental().expect("save removal");
    let reopened = Document::open(&saved[..]).expect("reopen removed");
    assert!(
        reopened
            .page_annotation_associated_files(0, 0)
            .expect("files")
            .is_empty()
    );
}

#[test]
fn annotation_af_authoring_refuses_invalid_targets_and_malformed_af_atomically() {
    let mut empty = MutableDocument::new(Document::open(TEXT).expect("open"));
    let before = empty.changes().len();
    assert!(
        empty
            .attach_file_to_annotation(0, 0, "x.txt", b"x", None, None)
            .is_err()
    );
    assert!(empty.remove_annotation_attachment(0, 0, "x.txt").is_err());
    assert_eq!(
        empty.changes().len(),
        before,
        "refusals leave the overlay unchanged"
    );

    let mut edit = MutableDocument::new(Document::open(TEXT).expect("open"));
    edit.add_square_annotation(
        0,
        Rect::new(10.0, 10.0, 80.0, 80.0),
        [0.0, 0.0, 1.0],
        None,
        2.0,
    )
    .expect("add square");
    edit.attach_file_to_annotation(0, 0, "dup.txt", b"one", None, None)
        .expect("attach once");
    let after_first = edit.changes().len();
    assert!(
        edit.attach_file_to_annotation(0, 0, "dup.txt", b"two", None, None)
            .is_err(),
        "duplicate annotation association is refused"
    );
    assert_eq!(
        edit.changes().len(),
        after_first,
        "duplicate refusal is atomic"
    );
    assert!(
        edit.attach_file_to_annotation(9, 0, "far.txt", b"x", None, None)
            .is_err()
    );

    let bytes = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Annots [4 0 R 5 0 R 6 0 R] >>"
            .into(),
        "<< /Type /Annot /Subtype /Square /Rect [0 0 10 10] /AF 7 >>".into(),
        "<< /Type /Annot /Subtype /Square /Rect [0 0 10 10] /AF << /Bogus 1 >> >>".into(),
        "<< /Type /Annot /Rect [0 0 10 10] >>".into(),
        "(not-an-array)".into(),
    ]);
    let document = Document::open(&bytes[..]).expect("open malformed");
    assert!(document.page_annotation_associated_files(0, 0).is_err());
    assert!(document.page_annotation_associated_files(0, 1).is_err());
    assert!(document.page_annotation_associated_files(0, 2).is_err());
    assert!(document.page_annotation_associated_files(0, 3).is_err());
    for annotation in 0..3 {
        let mut edit = MutableDocument::new(Document::open(&bytes[..]).expect("reopen"));
        assert!(
            edit.attach_file_to_annotation(0, annotation, "new.txt", b"x", None, None)
                .is_err()
        );
        assert!(
            edit.remove_annotation_attachment(0, annotation, "new.txt")
                .is_err()
        );
        assert!(
            edit.changes().is_empty(),
            "malformed or non-annotation target {annotation} leaves the overlay unchanged"
        );
    }

    let full_af = "7 0 R ".repeat(4096);
    let bytes = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Annots [4 0 R] >>".into(),
        format!("<< /Type /Annot /Subtype /Square /Rect [0 0 10 10] /AF [{full_af}] >>"),
        "<< /Type /Filespec /UF (a.txt) >>".into(),
        "<< /Type /Filespec /F (a.txt) >>".into(),
        "<< /Type /Filespec /F (a.txt) >>".into(),
    ]);
    let mut edit = MutableDocument::new(Document::open(&bytes[..]).expect("open full"));
    assert!(matches!(
        edit.attach_file_to_annotation(0, 0, "new.txt", b"x", None, None),
        Err(Error::TooMany {
            what: "/AF entries",
            limit: 4096
        })
    ));
    assert!(
        edit.changes().is_empty(),
        "a full /AF array refusal is atomic"
    );
}

#[test]
fn annotation_af_name_tree_bounds_shared_child_entries() {
    let kids = "5 0 R ".repeat(4096);
    let filler = (0..16)
        .map(|index| format!("/F{index} 0"))
        .collect::<Vec<_>>()
        .join(" ");
    let bytes = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Annots [4 0 R] >>".into(),
        format!("<< /Type /Annot /Subtype /Square /Rect [10 10 40 40] /AF << /Kids [{kids}] >> >>"),
        format!("<< /Names [] {filler} >>"),
    ]);
    let document = Document::open(&bytes[..]).expect("open shared name tree");
    assert!(matches!(
        document.page_annotation_associated_files(0, 0),
        Err(Error::TooMany {
            what: "name tree entries",
            limit: 65_536
        })
    ));
    let mut edit = MutableDocument::new(Document::open(&bytes[..]).expect("reopen"));
    assert!(matches!(
        edit.attach_file_to_annotation(0, 0, "new.txt", b"x", None, None),
        Err(Error::TooMany {
            what: "name tree entries",
            limit: 65_536
        })
    ));
    assert!(
        edit.changes().is_empty(),
        "the aggregate cap refusal is atomic"
    );
}

#[test]
fn annotation_af_refuses_direct_pages_and_non_dictionary_annotations() {
    let bytes = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>] /Count 1 >>"
            .into(),
    ]);
    let document = Document::open(&bytes[..]).expect("open direct");
    assert!(document.page_annotation_associated_files(0, 0).is_err());
    let mut edit = MutableDocument::new(Document::open(&bytes[..]).expect("open direct"));
    assert!(
        edit.attach_file_to_annotation(0, 0, "x.txt", b"x", None, None)
            .is_err()
    );
    assert!(edit.remove_annotation_attachment(0, 0, "x.txt").is_err());

    let bytes = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Annots [(oops)] >>".into(),
    ]);
    let mut edit = MutableDocument::new(Document::open(&bytes[..]).expect("open inline"));
    assert!(
        edit.attach_file_to_annotation(0, 0, "x.txt", b"x", None, None)
            .is_err()
    );
    assert!(edit.changes().is_empty());
}
