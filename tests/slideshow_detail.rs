//! Slideshow dictionary detail reading and authoring for named alternate
//! presentations (§7.7.4 Table 35, §13.5 Table 308).

use pdf2::{
    Dictionary, Document, Error, MutableDocument, Object, ObjectId, SlideshowDetail,
    SlideshowResource,
};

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
    Document::open(pdf(objects)).expect("opens")
}

fn opened(bytes: &[u8]) -> Document {
    Document::open(bytes).expect("reopens")
}

fn base_objects() -> Vec<String> {
    vec![
        "<< /Type /Catalog /Pages 2 0 R /Names << /AlternatePresentations << /Names [(alpha) 4 0 R (beta) 5 0 R] >> /Dests << /Names [(d) [3 0 R /Fit]] >> >> >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>".into(),
        "<< /Type /SlideShow /Subtype /Embedded /Resources << /Names [(b.bin) 7 0 R (a.svg) 6 0 R] >> /StartResource (a.svg) /Extra 42 >>".into(),
        "<< /Type /SlideShow /Subtype /Embedded /Resources << /Names [(old.svg) 6 0 R] >> /StartResource (old.svg) /Vendor (kept) >>".into(),
        "<< /Type /Filespec /F (a.svg) >>".into(),
        "<< /Type /Filespec /F (b.bin) >>".into(),
    ]
}

fn slideshow_dictionary(document: &Document, id: ObjectId) -> Dictionary {
    match document.get_object(id).expect("object") {
        Object::Dictionary(dict) => dict,
        _ => panic!("slideshow is not a dictionary"),
    }
}

fn entry(name: &str, resource_ref: ObjectId) -> SlideshowResource {
    SlideshowResource {
        name: name.into(),
        resource_ref,
    }
}

#[test]
fn reads_sorted_slideshow_detail_and_missing_names() {
    let document = open(&base_objects());
    let detail = document
        .slideshow_detail("alpha")
        .expect("reads alpha")
        .expect("alpha exists");
    assert_eq!(
        detail,
        SlideshowDetail {
            resources: vec![
                entry("a.svg", ObjectId::new(6, 0)),
                entry("b.bin", ObjectId::new(7, 0)),
            ],
            start_resource: "a.svg".into(),
        }
    );
    assert_eq!(document.slideshow_detail("missing").expect("lookup"), None);

    let absent = open(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>".into(),
    ]);
    assert_eq!(absent.slideshow_detail("alpha").expect("absent"), None);
}

#[test]
fn set_and_clear_preserve_unrelated_keys_and_other_presentations() {
    let bytes = pdf(&base_objects());
    let mut edit = MutableDocument::new(opened(&bytes));
    edit.set_slideshow_detail(
        "alpha",
        &SlideshowDetail {
            resources: vec![
                entry("new.txt", ObjectId::new(6, 0)),
                entry("cover.svg", ObjectId::new(7, 0)),
            ],
            start_resource: "cover.svg".into(),
        },
    )
    .expect("set");
    let saved = edit.save_incremental().expect("save");
    assert!(saved.starts_with(&bytes));
    let reopened = opened(&saved[..]);
    assert_eq!(
        reopened
            .slideshow_detail("alpha")
            .expect("reads")
            .expect("exists"),
        SlideshowDetail {
            resources: vec![
                entry("cover.svg", ObjectId::new(7, 0)),
                entry("new.txt", ObjectId::new(6, 0)),
            ],
            start_resource: "cover.svg".into(),
        }
    );
    let alpha = slideshow_dictionary(&reopened, ObjectId::new(4, 0));
    assert_eq!(alpha.get(b"Extra"), Some(&Object::Integer(42)));
    assert_eq!(alpha.get(b"Type"), Some(&Object::name("SlideShow")));
    assert_eq!(alpha.get(b"Subtype"), Some(&Object::name("Embedded")));
    assert_eq!(
        reopened
            .slideshow_detail("beta")
            .expect("reads beta")
            .expect("beta exists")
            .start_resource,
        "old.svg"
    );
    assert_eq!(reopened.named_destinations().expect("dests").len(), 1);

    let mut edit = MutableDocument::new(opened(&saved[..]));
    edit.clear_slideshow_detail("alpha").expect("clear");
    let saved = edit.save_incremental().expect("save clear");
    let reopened = opened(&saved[..]);
    let alpha = slideshow_dictionary(&reopened, ObjectId::new(4, 0));
    assert_eq!(alpha.len(), 1, "only the unrelated key stays");
    assert_eq!(alpha.get(b"Extra"), Some(&Object::Integer(42)));
    let beta = slideshow_dictionary(&reopened, ObjectId::new(5, 0));
    assert_eq!(beta.get(b"Vendor"), Some(&Object::string("kept")));
    assert_eq!(reopened.named_destinations().expect("dests").len(), 1);

    let mut edit = MutableDocument::new(opened(&saved[..]));
    edit.set_slideshow_detail(
        "alpha",
        &SlideshowDetail {
            resources: vec![entry("again.svg", ObjectId::new(6, 0))],
            start_resource: "again.svg".into(),
        },
    )
    .expect("set after clear");
    let reopened = opened(&edit.save_incremental().expect("save again")[..]);
    let detail = reopened
        .slideshow_detail("alpha")
        .expect("reads")
        .expect("exists");
    assert_eq!(detail.start_resource, "again.svg");
    assert_eq!(
        slideshow_dictionary(&reopened, ObjectId::new(4, 0)).get(b"Extra"),
        Some(&Object::Integer(42))
    );
}

#[test]
fn rejects_invalid_details_and_names_before_changing() {
    let bytes = pdf(&base_objects());
    let mut edit = MutableDocument::new(opened(&bytes));
    let valid = SlideshowDetail {
        resources: vec![entry("r.svg", ObjectId::new(6, 0))],
        start_resource: "r.svg".into(),
    };
    assert!(edit.set_slideshow_detail("missing", &valid).is_err());
    assert!(edit.clear_slideshow_detail("missing").is_err());
    assert!(
        edit.set_slideshow_detail(
            "alpha",
            &SlideshowDetail {
                resources: Vec::new(),
                start_resource: "r.svg".into(),
            },
        )
        .is_err()
    );
    assert!(
        edit.set_slideshow_detail(
            "alpha",
            &SlideshowDetail {
                resources: vec![entry("", ObjectId::new(6, 0))],
                start_resource: "".into(),
            },
        )
        .is_err()
    );
    assert!(
        edit.set_slideshow_detail(
            "alpha",
            &SlideshowDetail {
                resources: vec![
                    entry("r.svg", ObjectId::new(6, 0)),
                    entry("r.svg", ObjectId::new(7, 0)),
                ],
                start_resource: "r.svg".into(),
            },
        )
        .is_err()
    );
    assert!(
        edit.set_slideshow_detail(
            "alpha",
            &SlideshowDetail {
                resources: vec![entry("r.svg", ObjectId::new(6, 0))],
                start_resource: "other.svg".into(),
            },
        )
        .is_err()
    );
    let long = "x".repeat(4097);
    assert!(
        edit.set_slideshow_detail(
            "alpha",
            &SlideshowDetail {
                resources: vec![entry(&long, ObjectId::new(6, 0))],
                start_resource: long.clone(),
            },
        )
        .is_err()
    );
    assert!(edit.changes().is_empty());
}

#[test]
fn rejects_malformed_slideshow_dictionaries() {
    let document = |slideshow: &str| {
        open(&[
            "<< /Type /Catalog /Pages 2 0 R /Names << /AlternatePresentations << /Names [(show) 4 0 R] >> >> >>".into(),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>".into(),
            slideshow.into(),
            "<< /Type /Filespec /F (r) >>".into(),
        ])
    };
    for bad in [
        "<< /Type /SlideShow /Subtype /External /Resources << /Names [(r) 5 0 R] >> /StartResource (r) >>",
        "<< /Type /SlideShow /Subtype /Embedded /StartResource (r) >>",
        "<< /Type /SlideShow /Subtype /Embedded /Resources << /Names [(r) 5 0 R] >> >>",
        "<< /Type /SlideShow /Subtype /Embedded /Resources << /Names [(r) 5 0 R] >> /StartResource (missing) >>",
        "<< /Type /SlideShow /Subtype /Embedded /Resources << /Names [(r) 5 0 R] >> /StartResource 5 >>",
        "<< /Type /SlideShow /Subtype /Embedded /Resources << /Names [(r) << /Type /Filespec >>] >> /StartResource (r) >>",
    ] {
        let result = document(bad).slideshow_detail("show");
        assert!(
            matches!(result, Err(Error::Malformed { .. })),
            "expected malformed for {bad}, got {result:?}"
        );
    }
}
