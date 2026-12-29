//! Annotation `/AS` appearance state reading and authoring (§12.5.2 Table
//! 166, §12.5.5).

use std::path::Path;

use pdf2::{Document, MutableDocument, Object, ObjectId};

fn fixture(name: &str) -> Vec<u8> {
    std::fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures")
            .join(name),
    )
    .expect("fixture")
}

fn build_pdf(objects: &[&str]) -> Vec<u8> {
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

#[test]
fn fixture_appearance_states_read_in_annotation_order() {
    let missing = Document::open(fixture("annotation-missing-state.pdf")).expect("open");
    assert_eq!(
        missing
            .page_annotation_appearance_states(0)
            .expect("states"),
        vec![
            Some("Missing".to_owned()),
            Some("On".to_owned()),
            Some("Off".to_owned()),
        ]
    );

    let defaults = Document::open(fixture("annotation-defaults.pdf")).expect("open");
    assert!(
        defaults
            .page_annotation_appearance_states(0)
            .expect("states")
            .iter()
            .all(Option::is_none)
    );
    assert_eq!(
        defaults
            .page_annotation_appearance_states(4)
            .expect("states"),
        vec![
            None,
            None,
            None,
            None,
            None,
            None,
            Some("Off".to_owned()),
            Some("Off".to_owned()),
        ]
    );
}

#[test]
fn authored_appearance_state_round_trips_and_clears_preserving_keys() {
    let source = fixture("annotation-missing-state.pdf");
    let original = Document::open(source.clone()).expect("open");
    let original_dict = original
        .get_object(ObjectId::new(7, 0))
        .expect("annotation object")
        .as_dict()
        .cloned()
        .expect("annotation dict");
    let rect = original_dict.get(b"Rect").cloned();
    let ap = original_dict.get(b"AP").cloned();

    let mut edit = MutableDocument::new(Document::open(source.clone()).expect("open"));
    edit.set_page_annotation_appearance_state(0, 0, Some("On"))
        .expect("select /On");
    let saved = edit.save_incremental().expect("save");
    let reopened = Document::open(&saved[..]).expect("reopen");
    assert_eq!(
        reopened
            .page_annotation_appearance_states(0)
            .expect("states"),
        vec![
            Some("On".to_owned()),
            Some("On".to_owned()),
            Some("Off".to_owned()),
        ]
    );
    let updated = reopened
        .get_object(ObjectId::new(7, 0))
        .expect("annotation object")
        .as_dict()
        .cloned()
        .expect("annotation dict");
    assert_eq!(updated.get(b"AS"), Some(&Object::name("On")));
    assert_eq!(updated.get(b"Rect"), rect.as_ref());
    assert_eq!(updated.get(b"AP"), ap.as_ref());

    let mut edit = MutableDocument::new(Document::open(&saved[..]).expect("reopen"));
    edit.set_page_annotation_appearance_state(0, 0, Some("Off"))
        .expect("select /Off");
    let saved = edit.save_incremental().expect("save");
    let reopened = Document::open(&saved[..]).expect("reopen");
    assert_eq!(
        reopened
            .page_annotation_appearance_states(0)
            .expect("states")[0]
            .as_deref(),
        Some("Off")
    );

    let mut edit = MutableDocument::new(Document::open(&saved[..]).expect("reopen"));
    edit.set_page_annotation_appearance_state(0, 0, None)
        .expect("clear /AS");
    let saved = edit.save_incremental().expect("save");
    let reopened = Document::open(&saved[..]).expect("reopen");
    assert_eq!(
        reopened
            .page_annotation_appearance_states(0)
            .expect("states")[0],
        None
    );
    let cleared = reopened
        .get_object(ObjectId::new(7, 0))
        .expect("annotation object")
        .as_dict()
        .cloned()
        .expect("annotation dict");
    assert!(cleared.get(b"AS").is_none());
    assert_eq!(cleared.get(b"Rect"), rect.as_ref());
    assert_eq!(cleared.get(b"AP"), ap.as_ref());
}

#[test]
fn unknown_state_and_invalid_names_are_refused_atomically() {
    let source = fixture("annotation-missing-state.pdf");
    let mut edit = MutableDocument::new(Document::open(source).expect("open"));
    let baseline = edit.save_incremental().expect("baseline");
    assert!(
        edit.set_page_annotation_appearance_state(0, 0, Some("Missing"))
            .is_err()
    );
    assert!(
        edit.set_page_annotation_appearance_state(0, 0, Some("Bogus"))
            .is_err()
    );
    assert!(
        edit.set_page_annotation_appearance_state(0, 0, Some(""))
            .is_err()
    );
    assert!(
        edit.set_page_annotation_appearance_state(0, 3, Some("On"))
            .is_err()
    );
    assert_eq!(edit.save_incremental().expect("save"), baseline);
}

#[test]
fn direct_stream_normal_appearance_refuses_setting_but_reads_and_clears() {
    let source = build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R 5 0 R 6 0 R] >>",
        "<< /Type /Annot /Subtype /Square /Rect [10 10 50 50] /AS /Off \
         /AP << /N 7 0 R >> >>",
        "<< /Type /Annot /Subtype /Square /Rect [60 10 100 50] \
         /AP << /N << /On 7 0 R /Off << >> >> >> >>",
        "<< /Type /Annot /Subtype /Square /Rect [110 10 150 50] >>",
        "<< /Length 0 /Type /XObject /Subtype /Form /BBox [0 0 10 10] >>\nstream\nendstream",
    ]);
    let document = Document::open(source.clone()).expect("open");
    assert_eq!(
        document
            .page_annotation_appearance_states(0)
            .expect("states"),
        vec![Some("Off".to_owned()), None, None]
    );

    let mut edit = MutableDocument::new(Document::open(source).expect("open"));
    let baseline = edit.save_incremental().expect("baseline");
    assert!(
        edit.set_page_annotation_appearance_state(0, 0, Some("On"))
            .is_err(),
        "a direct stream /N is not a state dictionary"
    );
    assert!(
        edit.set_page_annotation_appearance_state(0, 1, Some("Off"))
            .is_err(),
        "a state entry that is not a stream is refused"
    );
    assert!(
        edit.set_page_annotation_appearance_state(0, 2, Some("On"))
            .is_err(),
        "an annotation without /AP is refused"
    );
    assert!(
        edit.set_page_annotation_appearance_state(0, 1, Some(""))
            .is_err(),
        "an empty state name is not a name"
    );
    assert!(
        edit.set_page_annotation_appearance_state(0, 3, Some("On"))
            .is_err(),
        "an annotation index past the end is refused"
    );
    assert_eq!(edit.save_incremental().expect("save"), baseline);

    edit.set_page_annotation_appearance_state(0, 1, Some("On"))
        .expect("select the stream state");
    edit.set_page_annotation_appearance_state(0, 0, None)
        .expect("clear /AS on a direct stream /N");
    edit.set_page_annotation_appearance_state(0, 2, None)
        .expect("clear /AS without /AP");
    let saved = edit.save_incremental().expect("save");
    let reopened = Document::open(&saved[..]).expect("reopen");
    assert_eq!(
        reopened
            .page_annotation_appearance_states(0)
            .expect("states"),
        vec![None, Some("On".to_owned()), None]
    );
}

#[test]
fn non_name_as_is_refused_and_null_reads_as_absent() {
    for value in ["(On)", "7", "[ /On ]"] {
        let annotation =
            format!("<< /Type /Annot /Subtype /Square /Rect [10 10 50 50] /AS {value} >>");
        let source = build_pdf(&[
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Annots [4 0 R] >>",
            annotation.as_str(),
        ]);
        let document = Document::open(source).expect("open");
        assert!(
            document.page_annotation_appearance_states(0).is_err(),
            "/AS {value} must be refused"
        );
    }
    let source = build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Annots [4 0 R] >>",
        "<< /Type /Annot /Subtype /Square /Rect [10 10 50 50] /AS null >>",
    ]);
    let document = Document::open(source).expect("open");
    assert_eq!(
        document
            .page_annotation_appearance_states(0)
            .expect("states"),
        vec![None]
    );
}
