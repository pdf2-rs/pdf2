//! Page `/DPart` document-part linkage (§7.7.3.3 Table 31, §14.12.3).

use pdf2::{Dictionary, Document, Error, MutableDocument, Object, ObjectId};

fn pdf(objects: &[String]) -> Vec<u8> {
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

fn open(objects: &[String]) -> Document {
    Document::open(pdf(objects)).expect("document opens")
}

fn page_with(extra: &str) -> Vec<u8> {
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /DPartRoot 5 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] {extra} >>"),
        "<< /Type /DPart >>".to_owned(),
        "<< /Type /DPartRoot /DPartRootNode 4 0 R >>".to_owned(),
    ])
}

#[test]
fn page_dpart_reads_indirect_reference_to_dpart_dictionary() {
    let document = open(&[
        "<< /Type /Catalog /Pages 2 0 R /DPartRoot 5 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /DPart 6 0 R >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /DPart 7 0 R >>".to_owned(),
        "<< /Type /DPartRoot /DPartRootNode 6 0 R >>".to_owned(),
        "<< /Type /DPart /DParts [7 0 R] >>".to_owned(),
        "<< /Type 8 0 R /Parent 6 0 R >>".to_owned(),
        "/DPart".to_owned(),
    ]);
    assert_eq!(
        document.page_dpart(0).expect("reads"),
        Some(ObjectId::new(6, 0))
    );
    assert_eq!(
        document.page_dpart(1).expect("reads indirect /Type"),
        Some(ObjectId::new(7, 0))
    );
    let parts = document.document_parts().expect("document parts");
    assert!(
        parts
            .iter()
            .any(|part| part.id == Some(ObjectId::new(6, 0)))
    );
    assert!(
        parts
            .iter()
            .any(|part| part.id == Some(ObjectId::new(7, 0)))
    );
}

#[test]
fn page_dpart_absent_null_and_out_of_range() {
    let absent = Document::open(page_with("")).expect("opens");
    assert_eq!(absent.page_dpart(0).expect("absent"), None);
    assert!(matches!(absent.page_dpart(1), Err(Error::Malformed { .. })));
    let null = Document::open(page_with("/DPart null")).expect("opens");
    assert_eq!(null.page_dpart(0).expect("null"), None);
    let direct = open(&[
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] \
         /DPart 3 0 R >>] /Count 1 >>"
            .to_owned(),
        "<< /Type /DPart >>".to_owned(),
    ]);
    assert_eq!(direct.page_dpart(0).expect("direct page"), None);
}

#[test]
fn page_dpart_rejects_malformed_references_and_targets() {
    let values = [
        "<< /Type /DPart >>",
        "(part)",
        "42",
        "/DPart",
        "[4 0 R]",
        "99 0 R",
        "14 0 R",
        "15 0 R",
        "16 0 R",
        "17 0 R",
        "18 0 R",
    ];
    let mut objects = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        String::new(),
    ];
    let kids: Vec<String> = (0..values.len())
        .map(|index| format!("{} 0 R", index + 3))
        .collect();
    objects[1] = format!(
        "<< /Type /Pages /Kids [{}] /Count {} >>",
        kids.join(" "),
        values.len()
    );
    for value in values {
        objects.push(format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /DPart {value} >>"
        ));
    }
    assert_eq!(objects.len(), 13, "targets start at object 14");
    objects.extend([
        "42".to_owned(),
        "<< /Parent 1 0 R >>".to_owned(),
        "<< /Type /Page >>".to_owned(),
        "<< /Type (DPart) >>".to_owned(),
        "<< /Type 99 0 R >>".to_owned(),
    ]);
    let document = open(&objects);
    for index in 0..values.len() {
        let error = document
            .page_dpart(index)
            .expect_err("malformed /DPart must be refused");
        assert!(
            matches!(error, Error::Malformed { .. }),
            "case {index}: {error:?}"
        );
    }
}

#[test]
fn page_dpart_authoring_round_trips_and_preserves_page_keys() {
    let base = page_with("/Tabs /S /Rotate 90 /CustomKey (keep)");
    let part_id = ObjectId::new(4, 0);
    let mut edit = MutableDocument::new(Document::open(&base[..]).expect("opens"));
    edit.set_page_dpart(0, Some(part_id)).expect("sets /DPart");
    let saved = edit.save_incremental().expect("saves");
    let reopened = Document::open(&saved[..]).expect("reopens");
    assert_eq!(reopened.page_dpart(0).expect("reads"), Some(part_id));
    let page = reopened.page(0).expect("page");
    let page_id = page.id.expect("page id");
    let Object::Dictionary(dict) = reopened.get_object(page_id).expect("page object") else {
        panic!("page is a dictionary");
    };
    assert_eq!(dict.get(b"DPart"), Some(&Object::Reference(part_id)));
    assert_eq!(dict.get(b"Tabs").and_then(Object::as_name), Some(&b"S"[..]));
    assert_eq!(
        dict.get(b"CustomKey")
            .and_then(Object::as_string)
            .map(pdf2::PdfString::text_value),
        Some("keep".to_owned())
    );
    assert_eq!(page.rotate, 90);

    let mut edit = MutableDocument::new(Document::open(&saved[..]).expect("reopens"));
    edit.clear_page_dpart(0).expect("clears /DPart");
    let saved = edit.save_incremental().expect("saves clear");
    let reopened = Document::open(&saved[..]).expect("reopens clear");
    assert_eq!(reopened.page_dpart(0).expect("reads cleared"), None);
    let page = reopened.page(0).expect("page");
    let page_id = page.id.expect("page id");
    let Object::Dictionary(dict) = reopened.get_object(page_id).expect("page object") else {
        panic!("page is a dictionary");
    };
    assert!(dict.get(b"DPart").is_none());
    assert_eq!(dict.get(b"Tabs").and_then(Object::as_name), Some(&b"S"[..]));
    assert_eq!(
        dict.get(b"CustomKey")
            .and_then(Object::as_string)
            .map(pdf2::PdfString::text_value),
        Some("keep".to_owned())
    );
    assert_eq!(page.rotate, 90);
    assert!(
        reopened
            .document_parts()
            .expect("parts")
            .iter()
            .any(|part| part.id == Some(part_id))
    );
}

#[test]
fn page_dpart_clear_absent_is_a_no_op_and_same_edit_target_resolves() {
    let base = page_with("");
    let mut edit = MutableDocument::new(Document::open(&base[..]).expect("opens"));
    edit.clear_page_dpart(0).expect("clear absent");
    edit.set_page_dpart(0, None)
        .expect("clear absent via setter");
    assert!(edit.changes().is_empty(), "clearing absent leaves no edits");

    let mut dict = Dictionary::new();
    dict.insert("Type", Object::name("DPart"));
    let part_id = edit
        .try_add_object(Object::Dictionary(dict))
        .expect("adds part");
    edit.set_page_dpart(0, Some(part_id))
        .expect("sets target added in the same edit");
    let saved = edit.save_incremental().expect("saves");
    let reopened = Document::open(&saved[..]).expect("reopens");
    assert_eq!(reopened.page_dpart(0).expect("reads"), Some(part_id));
}

#[test]
fn page_dpart_set_refuses_invalid_targets_without_changing_the_page() {
    let base = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /DPartRoot 5 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /DPart 6 0 R /Tabs /S >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>".to_owned(),
        "<< /Type /DPartRoot /DPartRootNode 6 0 R >>".to_owned(),
        "<< /Type /DPart >>".to_owned(),
        "<< /Type /Page >>".to_owned(),
        "<< >>".to_owned(),
        "42".to_owned(),
        "<< /Type (DPart) >>".to_owned(),
        "<< /Type 12 0 R >>".to_owned(),
        "/Page".to_owned(),
        "<< /Type 99 0 R >>".to_owned(),
    ]);
    let mut edit = MutableDocument::new(Document::open(&base[..]).expect("opens"));
    for target in [7, 8, 9, 10, 11, 13, 99] {
        let error = edit
            .set_page_dpart(0, Some(ObjectId::new(target, 0)))
            .expect_err("invalid target must be refused");
        assert!(
            matches!(error, Error::Malformed { .. }),
            "target {target}: {error:?}"
        );
        assert!(
            edit.changes().is_empty(),
            "target {target} changed the overlay"
        );
    }
    assert!(
        edit.set_page_dpart(2, Some(ObjectId::new(6, 0))).is_err(),
        "out-of-range page"
    );
    assert!(edit.set_page_dpart(2, None).is_err(), "out-of-range clear");
    assert!(edit.changes().is_empty());
    let saved = edit.save_incremental().expect("saves unchanged");
    let reopened = Document::open(&saved[..]).expect("reopens");
    assert_eq!(
        reopened.page_dpart(0).expect("reads"),
        Some(ObjectId::new(6, 0)),
        "existing /DPart is preserved"
    );
    let page_id = reopened.page(0).expect("page").id.expect("page id");
    let Object::Dictionary(dict) = reopened.get_object(page_id).expect("page object") else {
        panic!("page is a dictionary");
    };
    assert_eq!(dict.get(b"Tabs").and_then(Object::as_name), Some(&b"S"[..]));

    let direct = open(&[
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>] \
         /Count 1 >>"
            .to_owned(),
    ]);
    let mut edit = MutableDocument::new(direct);
    assert!(edit.set_page_dpart(0, Some(ObjectId::new(1, 0))).is_err());
    assert!(edit.clear_page_dpart(0).is_err());
}
