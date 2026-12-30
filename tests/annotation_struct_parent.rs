//! Annotation `/StructParent` reading and authoring through the incremental
//! overlay (§12.5.2 Table 166).

use pdf2::{Document, MutableDocument};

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

fn two_annotations() -> Vec<u8> {
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R 5 0 R] >>",
        "<< /Type /Annot /Subtype /Text /Rect [0 0 10 10] /Subj (keep) /StructParent 3 >>",
        "<< /Type /Annot /Subtype /Square /Rect [20 20 40 40] /Subj (other) >>",
    ])
}

#[test]
fn reads_present_absent_and_null_struct_parents() {
    let document = Document::open(two_annotations()).expect("opens");
    assert_eq!(
        document
            .page_annotation_struct_parents(0)
            .expect("struct parents"),
        vec![Some(3), None]
    );

    let nulls = Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R 5 0 R] >>",
        "<< /Type /Annot /Subtype /Text /Rect [0 0 10 10] /StructParent null >>",
        "<< /Type /Annot /Subtype /Square /Rect [20 20 40 40] >>",
    ]))
    .expect("opens with null");
    assert_eq!(
        nulls
            .page_annotation_struct_parents(0)
            .expect("null struct parent"),
        vec![None, None]
    );
}

#[test]
fn set_and_clear_round_trips_through_incremental_save() {
    let mut edit = MutableDocument::new(Document::open(two_annotations()).expect("opens"));
    edit.set_page_annotation_struct_parent(0, 1, Some(7))
        .expect("set struct parent");
    edit.set_page_annotation_struct_parent(0, 0, None)
        .expect("clear struct parent");
    let saved = edit.save_incremental().expect("save");
    let reopened = Document::open(&saved[..]).expect("reopen");
    assert_eq!(
        reopened
            .page_annotation_struct_parents(0)
            .expect("struct parents after save"),
        vec![None, Some(7)]
    );
    assert_eq!(
        reopened
            .page_annotation_subjects(0)
            .expect("subjects after save"),
        vec![Some("keep".to_string()), Some("other".to_string())],
        "unrelated annotation keys are preserved"
    );

    let mut removal = MutableDocument::new(Document::open(&saved[..]).expect("reopen"));
    removal
        .set_page_annotation_struct_parent(0, 1, None)
        .expect("clear second struct parent");
    let saved = removal.save_incremental().expect("save removal");
    let reopened = Document::open(&saved[..]).expect("reopen removed");
    assert_eq!(
        reopened
            .page_annotation_struct_parents(0)
            .expect("struct parents after removal"),
        vec![None, None]
    );
}

#[test]
fn refuses_malformed_values_and_indexes() {
    let document = Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R] >>",
        "<< /Type /Annot /Subtype /Text /Rect [0 0 10 10] /StructParent -1 >>",
    ]))
    .expect("opens");
    assert!(
        document.page_annotation_struct_parents(0).is_err(),
        "negative /StructParent is refused"
    );

    for value in ["1.5", "/Key", "(3)", "true"] {
        let body =
            format!("<< /Type /Annot /Subtype /Text /Rect [0 0 10 10] /StructParent {value} >>");
        let malformed = Document::open(pdf(&[
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R] >>",
            &body,
        ]))
        .expect("opens malformed");
        assert!(
            malformed.page_annotation_struct_parents(0).is_err(),
            "non-integer /StructParent {value} is refused"
        );
    }

    let mut edit = MutableDocument::new(Document::open(two_annotations()).expect("opens"));
    assert!(
        edit.set_page_annotation_struct_parent(0, 0, Some(-1))
            .is_err(),
        "negative authoring value is refused"
    );
    assert!(
        edit.set_page_annotation_struct_parent(0, 2, Some(1))
            .is_err(),
        "over-range annotation index is refused"
    );
    let baseline = edit.save_incremental().expect("baseline");
    let reopened = Document::open(&baseline[..]).expect("reopen baseline");
    assert_eq!(
        reopened
            .page_annotation_struct_parents(0)
            .expect("baseline struct parents"),
        vec![Some(3), None],
        "refused edits leave annotations untouched"
    );

    let direct = Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R] >>",
        "42",
    ]))
    .expect("opens direct");
    let mut edit = MutableDocument::new(direct);
    assert!(
        edit.set_page_annotation_struct_parent(0, 0, Some(1))
            .is_err(),
        "non-dictionary annotation is refused"
    );
}
