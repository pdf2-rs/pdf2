//! Page `/StructParents` reads and authoring (§7.7.3.4).

use pdf2::{Document, Error, MutableDocument, Object};

fn pdf(objects: &[&str]) -> Vec<u8> {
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

fn page_pdf(page: &str) -> Vec<u8> {
    let body = format!("{page} >>");
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        &body,
    ])
}

#[test]
fn absent_and_null_struct_parents_are_none() {
    let document = Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /StructParents null >>",
    ]))
    .expect("opens");
    assert_eq!(document.page_struct_parents(0).expect("reads"), None);
    assert_eq!(document.page_struct_parents(1).expect("reads"), None);
}

#[test]
fn struct_parents_reads_non_negative_integer() {
    let document = Document::open(page_pdf(
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /StructParents 12",
    ))
    .expect("opens");
    assert_eq!(document.page_struct_parents(0).expect("reads"), Some(12));
}

#[test]
fn set_and_clear_round_trip_through_incremental_save() {
    let mut edit = MutableDocument::new(
        Document::open(page_pdf(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Tabs /S",
        ))
        .expect("opens"),
    );
    edit.set_page_struct_parents(0, Some(7))
        .expect("sets value");
    let saved = edit.save_incremental().expect("saves");
    let reopened = Document::open(saved).expect("reopens");
    assert_eq!(reopened.page_struct_parents(0).expect("reads"), Some(7));
    let page_id = reopened.page(0).expect("page").id.expect("page id");
    let Object::Dictionary(dict) = reopened.get_object(page_id).expect("page") else {
        panic!("page is a dictionary");
    };
    assert!(dict.get(b"Tabs").is_some(), "unrelated keys preserved");

    let mut edit = MutableDocument::new(reopened);
    edit.set_page_struct_parents(0, None).expect("clears value");
    let saved = edit.save_incremental().expect("saves");
    let reopened = Document::open(saved).expect("reopens");
    assert_eq!(reopened.page_struct_parents(0).expect("reads"), None);
    let page_id = reopened.page(0).expect("page").id.expect("page id");
    let Object::Dictionary(dict) = reopened.get_object(page_id).expect("page") else {
        panic!("page is a dictionary");
    };
    assert!(dict.get(b"Tabs").is_some());
}

#[test]
fn negative_and_non_integer_struct_parents_are_refused() {
    let document = Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R 4 0 R 5 0 R] /Count 3 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /StructParents -1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /StructParents (zero) >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /StructParents 1.5 >>",
    ]))
    .expect("opens");
    for index in 0..3 {
        assert!(matches!(
            document.page_struct_parents(index),
            Err(Error::Malformed { .. })
        ));
    }
    let mut edit = MutableDocument::new(
        Document::open(page_pdf(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100]",
        ))
        .expect("opens"),
    );
    assert!(matches!(
        edit.set_page_struct_parents(0, Some(-1)),
        Err(Error::Malformed { .. })
    ));
    let saved = edit.save_incremental().expect("saves");
    let reopened = Document::open(saved).expect("reopens");
    assert_eq!(reopened.page_struct_parents(0).expect("reads"), None);
}

#[test]
fn out_of_range_page_is_refused() {
    let document = Document::open(page_pdf(
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100]",
    ))
    .expect("opens");
    assert!(document.page_struct_parents(1).is_err());
    let mut edit = MutableDocument::new(document);
    assert!(edit.set_page_struct_parents(1, Some(0)).is_err());
}
