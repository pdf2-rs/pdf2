//! Reading and authoring movie activation dictionaries (§13.4, Table 307).

use pdf2::{
    Document, Error, MOVIE_ACTIVATION_MAX_ENTRIES, MovieActivation, MovieMode, MovieScale,
    MovieTime, MovieWindowPosition, MutableDocument, ObjectId, PdfString,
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

// Objects: 1 catalog, 2 pages, 3 page, 4 movie annotation with a full
// activation dictionary, unrelated keys and an unknown activation key,
// 5 movie annotation without /A, 6 link annotation, 7 movie annotation with a
// byte-string /Start and scaled /Duration.
fn fixture() -> Vec<u8> {
    build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R 5 0 R 6 0 R 7 0 R] >>"
            .to_owned(),
        "<< /Type /Annot /Subtype /Movie /Rect [0 0 10 10] /T (Clip) /A << /Start 100 /Duration [5 2] /Rate -1.5 /Volume 0.25 /ShowControls false /Mode /Repeat /Synchronous true /FWScale [2 3] /FWPosition [0.25 0.75] /Custom (keep) >> >>".to_owned(),
        "<< /Type /Annot /Subtype /Movie /Rect [0 0 10 10] >>".to_owned(),
        "<< /Type /Annot /Subtype /Link /Rect [0 0 10 10] /A << /S /URI /URI (https://example.invalid) >> >>".to_owned(),
        "<< /Type /Annot /Subtype /Movie /Rect [0 0 10 10] /A << /Start <0000000100000000> /Duration 20 /Mode /Open >> >>".to_owned(),
    ])
}

fn full_activation() -> MovieActivation {
    MovieActivation {
        start: Some(MovieTime::Value(4_294_967_296)),
        duration: Some(MovieTime::Scaled {
            value: 30,
            timescale: 24,
        }),
        rate: Some(-2.0),
        volume: Some(-0.5),
        show_controls: Some(true),
        mode: Some(MovieMode::Palindrome),
        synchronous: Some(false),
        fw_scale: Some(MovieScale {
            numerator: 3,
            denominator: 4,
        }),
        fw_position: Some(MovieWindowPosition {
            horizontal: 0.5,
            vertical: 0.5,
        }),
    }
}

fn read_single(activation: &str) -> Result<Vec<Option<MovieActivation>>, Error> {
    let pdf = build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R] >>".to_owned(),
        format!("<< /Type /Annot /Subtype /Movie /Rect [0 0 10 10] /A {activation} >>"),
    ]);
    Document::open(&pdf[..]).and_then(|doc| doc.page_annotation_movie_activations(0))
}

#[test]
fn reads_movie_activations_aligned_to_annots() {
    let doc = Document::open(&fixture()[..]).expect("opens");
    let activations = doc
        .page_annotation_movie_activations(0)
        .expect("reads activations");
    assert_eq!(activations.len(), 4);
    assert_eq!(
        activations[0],
        Some(MovieActivation {
            start: Some(MovieTime::Value(100)),
            duration: Some(MovieTime::Scaled {
                value: 5,
                timescale: 2,
            }),
            rate: Some(-1.5),
            volume: Some(0.25),
            show_controls: Some(false),
            mode: Some(MovieMode::Repeat),
            synchronous: Some(true),
            fw_scale: Some(MovieScale {
                numerator: 2,
                denominator: 3,
            }),
            fw_position: Some(MovieWindowPosition {
                horizontal: 0.25,
                vertical: 0.75,
            }),
        })
    );
    assert_eq!(activations[1], None);
    assert_eq!(activations[2], None);
    assert_eq!(
        activations[3],
        Some(MovieActivation {
            start: Some(MovieTime::Value(4_294_967_296)),
            duration: Some(MovieTime::Value(20)),
            mode: Some(MovieMode::Open),
            ..MovieActivation::default()
        })
    );
}

#[test]
fn authors_and_clears_movie_activation_round_trip() {
    let fixture = fixture();
    let mut edit = MutableDocument::new(Document::open(&fixture[..]).expect("opens"));
    let activation = full_activation();
    edit.set_page_movie_activation(0, 0, &activation)
        .expect("updates existing activation");
    edit.set_page_movie_activation(0, 1, &activation)
        .expect("adds missing activation");
    let saved = edit.save_incremental().expect("saves");
    let reopened = Document::open(&saved[..]).expect("reopens");
    let activations = reopened
        .page_annotation_movie_activations(0)
        .expect("reads saved activations");
    assert_eq!(activations[0], Some(activation.clone()));
    assert_eq!(activations[1], Some(activation.clone()));
    assert_eq!(activations[2], None);
    assert_eq!(
        activations[3],
        Some(MovieActivation {
            start: Some(MovieTime::Value(4_294_967_296)),
            duration: Some(MovieTime::Value(20)),
            mode: Some(MovieMode::Open),
            ..MovieActivation::default()
        })
    );

    // Unrelated annotation and activation keys were preserved.
    let annotation = reopened
        .get_object(ObjectId::new(4, 0))
        .expect("annotation object");
    let dict = annotation.as_dict().expect("annotation dict");
    assert_eq!(
        dict.get(b"T")
            .and_then(|value| value.as_string())
            .map(PdfString::text_value),
        Some("Clip".to_owned())
    );
    let action = dict
        .get(b"A")
        .and_then(|value| value.as_dict())
        .expect("activation dict");
    assert_eq!(
        action
            .get(b"Custom")
            .and_then(|value| value.as_string())
            .map(PdfString::text_value),
        Some("keep".to_owned())
    );

    // A partial activation clears entries it omits but keeps unrelated keys.
    let mut edit = MutableDocument::new(Document::open(&saved[..]).expect("reopens"));
    let partial = MovieActivation {
        rate: Some(1.25),
        ..MovieActivation::default()
    };
    edit.set_page_movie_activation(0, 0, &partial)
        .expect("replaces activation entries");
    edit.clear_page_movie_activation(0, 1)
        .expect("clears activation");
    let saved = edit.save_incremental().expect("saves");
    let reopened = Document::open(&saved[..]).expect("reopens");
    let activations = reopened
        .page_annotation_movie_activations(0)
        .expect("reads saved activations");
    assert_eq!(activations[0], Some(partial));
    assert_eq!(activations[1], None);
    let annotation = reopened
        .get_object(ObjectId::new(4, 0))
        .expect("annotation object");
    let dict = annotation.as_dict().expect("annotation dict");
    assert!(dict.get(b"A").is_some());
    assert_eq!(
        dict.get(b"T")
            .and_then(|value| value.as_string())
            .map(PdfString::text_value),
        Some("Clip".to_owned())
    );
    let action = dict
        .get(b"A")
        .and_then(|value| value.as_dict())
        .expect("activation dict");
    assert_eq!(
        action
            .get(b"Custom")
            .and_then(|value| value.as_string())
            .map(PdfString::text_value),
        Some("keep".to_owned())
    );
    assert!(action.get(b"Start").is_none());
    assert!(action.get(b"Mode").is_none());

    let cleared = reopened
        .get_object(ObjectId::new(5, 0))
        .expect("annotation object");
    assert!(cleared.as_dict().expect("dict").get(b"A").is_none());
}

#[test]
fn refuses_malformed_movie_activations() {
    let cases = [
        "/Start -1",
        "/Start (short)",
        "/Start <FFFFFFFFFFFFFFFF>",
        "/Start [1 0]",
        "/Start [1]",
        "/Start [1 (x)]",
        "/Duration [1 2 3]",
        "/Rate /fast",
        "/Volume 1.5",
        "/Volume -1.1",
        "/Volume /loud",
        "/ShowControls 1",
        "/Mode /Loop",
        "/Mode (Once)",
        "/Synchronous /yes",
        "/FWScale [0 2]",
        "/FWScale [1]",
        "/FWScale [1.0 2]",
        "/FWScale [-1 2]",
        "/FWPosition [0.5]",
        "/FWPosition [0.5 1.5]",
        "/FWPosition [0.5 /x]",
        "/FWPosition [0.5 0.5 0.5]",
    ];
    for case in cases {
        assert!(
            read_single(&format!("<< {case} >>")).is_err(),
            "{case} should be refused"
        );
    }
    assert!(read_single("42").is_err(), "a non-dictionary /A is refused");
    assert!(read_single("<< >>").is_ok(), "an empty activation is valid");
    for mode in ["Once", "Open", "Repeat", "Palindrome"] {
        assert!(read_single(&format!("<< /Mode /{mode} >>")).is_ok());
    }
}

#[test]
fn refuses_bad_authoring_inputs_without_changing_the_annotation() {
    let fixture = fixture();
    let mut edit = MutableDocument::new(Document::open(&fixture[..]).expect("opens"));
    let before = edit
        .get_object(ObjectId::new(4, 0))
        .expect("annotation object");
    let bad_activations = [
        MovieActivation {
            volume: Some(1.5),
            ..MovieActivation::default()
        },
        MovieActivation {
            volume: Some(-1.5),
            ..MovieActivation::default()
        },
        MovieActivation {
            rate: Some(f64::NAN),
            ..MovieActivation::default()
        },
        MovieActivation {
            rate: Some(f64::INFINITY),
            ..MovieActivation::default()
        },
        MovieActivation {
            start: Some(MovieTime::Value(-1)),
            ..MovieActivation::default()
        },
        MovieActivation {
            duration: Some(MovieTime::Scaled {
                value: 1,
                timescale: 0,
            }),
            ..MovieActivation::default()
        },
        MovieActivation {
            fw_scale: Some(MovieScale {
                numerator: 0,
                denominator: 1,
            }),
            ..MovieActivation::default()
        },
        MovieActivation {
            fw_position: Some(MovieWindowPosition {
                horizontal: 1.5,
                vertical: 0.5,
            }),
            ..MovieActivation::default()
        },
    ];
    for activation in bad_activations {
        assert!(edit.set_page_movie_activation(0, 0, &activation).is_err());
    }
    let valid = MovieActivation::default();
    assert!(edit.set_page_movie_activation(0, 2, &valid).is_err());
    assert!(edit.set_page_movie_activation(0, 99, &valid).is_err());
    assert!(edit.set_page_movie_activation(9, 0, &valid).is_err());
    assert!(edit.clear_page_movie_activation(0, 2).is_err());
    assert!(edit.clear_page_movie_activation(0, 99).is_err());
    let after = edit
        .get_object(ObjectId::new(4, 0))
        .expect("annotation object");
    assert_eq!(before, after);
}

#[test]
fn caps_activation_dictionary_entries() {
    const LIMIT: usize = MOVIE_ACTIVATION_MAX_ENTRIES;
    let entries = (0..=LIMIT)
        .map(|index| format!("/K{index} 0"))
        .collect::<Vec<_>>()
        .join(" ");
    let error = read_single(&format!("<< {entries} >>")).expect_err("over the entry cap");
    assert!(matches!(
        error,
        Error::TooMany { limit, .. } if limit == MOVIE_ACTIVATION_MAX_ENTRIES
    ));

    let entries = (0..LIMIT)
        .map(|index| format!("/K{index} 0"))
        .collect::<Vec<_>>()
        .join(" ");
    let pdf = build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R] >>".to_owned(),
        format!("<< /Type /Annot /Subtype /Movie /Rect [0 0 10 10] /A << {entries} >> >>"),
    ]);
    let mut edit = MutableDocument::new(Document::open(&pdf[..]).expect("opens"));
    let before = edit
        .get_object(ObjectId::new(4, 0))
        .expect("annotation object");
    let activation = MovieActivation {
        rate: Some(1.0),
        ..MovieActivation::default()
    };
    let error = edit
        .set_page_movie_activation(0, 0, &activation)
        .expect_err("adding an entry past the cap is refused");
    assert!(matches!(
        error,
        Error::TooMany { limit, .. } if limit == MOVIE_ACTIVATION_MAX_ENTRIES
    ));
    let after = edit
        .get_object(ObjectId::new(4, 0))
        .expect("annotation object");
    assert_eq!(before, after);
}
