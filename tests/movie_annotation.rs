//! Library tests for Movie annotation and movie dictionary reading and
//! authoring (§12.5.6.17 Table 189, §13.4 Table 306).

use pdf2::{
    Dictionary, Document, Error, MovieAnnotation, MovieAnnotationActivation, MovieDictionary,
    MoviePoster, MutableDocument, Object, ObjectId, Rect, Stream,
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

fn blank_pdf() -> Vec<u8> {
    build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] >>".into(),
    ])
}

fn blank_edit() -> MutableDocument {
    MutableDocument::new(Document::open(blank_pdf()).expect("blank pdf opens"))
}

fn object_dict(doc: &Document, id: ObjectId) -> Dictionary {
    doc.get_object(id)
        .expect("object")
        .as_dict()
        .cloned()
        .expect("dictionary")
}

fn stream_dict() -> Dictionary {
    let mut dict = Dictionary::new();
    dict.insert("Type", Object::name("XObject"));
    dict.insert("Subtype", Object::name("Image"));
    dict.insert("Width", Object::Integer(1));
    dict.insert("Height", Object::Integer(1));
    dict
}

fn movie_case(annot: &str, movie: &str, extra: Option<&str>) -> Vec<u8> {
    let mut objects = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Annots [4 0 R] >>".into(),
        annot.into(),
        movie.into(),
    ];
    if let Some(extra) = extra {
        objects.push(extra.into());
    }
    build_pdf(&objects)
}

fn fixture() -> Vec<u8> {
    build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] \
         /Annots [4 0 R 5 0 R 6 0 R] >>"
            .into(),
        "<< /Type /Annot /Subtype /Movie /Rect [10 20 110 90] /Movie 7 0 R \
         /T (Clip) /Contents (Play) /A false /F 4 /NM (unique) /Custom 7 >>"
            .into(),
        "<< /Type /Annot /Subtype /Text /Rect [120 120 140 140] /T (skip) >>".into(),
        "<< /Type /Annot /Subtype /Movie /Rect [150 150 250 220] /Movie 7 0 R \
         /A << /Start 1 >> >>"
            .into(),
        "<< /F (movie.mov) /Aspect 1.5 /Rotate 90 /Poster 8 0 R /Keep 3 >>".into(),
        "<< /Type /XObject /Subtype /Image /Width 1 /Height 1 /Length 1 >>\nstream\nx\nendstream"
            .into(),
    ])
}

#[test]
fn reads_movie_annotations_and_dictionaries() {
    let doc = Document::open(fixture()).expect("opens");
    let movies = doc.movie_annotations(0).expect("movie annotations");
    assert_eq!(movies.len(), 2);
    assert_eq!(movies[0].id, Some(ObjectId::new(4, 0)));
    assert_eq!(movies[0].rect, Rect::new(10.0, 20.0, 110.0, 90.0));
    assert_eq!(movies[0].title.as_deref(), Some("Clip"));
    assert_eq!(movies[0].contents.as_deref(), Some("Play"));
    assert_eq!(movies[0].movie, ObjectId::new(7, 0));
    assert_eq!(
        movies[0].activation,
        MovieAnnotationActivation::Boolean(false)
    );
    assert_eq!(movies[0].flags, 4);
    assert_eq!(movies[1].id, Some(ObjectId::new(6, 0)));
    assert_eq!(movies[1].title, None);
    assert_eq!(movies[1].contents, None);
    let mut activation = Dictionary::new();
    activation.insert("Start", Object::Integer(1));
    assert_eq!(
        movies[1].activation,
        MovieAnnotationActivation::Dictionary(activation)
    );
    assert_eq!(
        doc.movie_dictionary(ObjectId::new(7, 0))
            .expect("movie dictionary"),
        MovieDictionary {
            id: ObjectId::new(7, 0),
            file: "movie.mov".into(),
            aspect: Some(1.5),
            rotate: 90,
            poster: MoviePoster::Stream(ObjectId::new(8, 0)),
        }
    );
}

#[test]
fn authored_movie_annotation_and_dictionary_round_trip() {
    let mut edit = blank_edit();
    let poster = edit.add_object(Object::Stream(Stream::new(stream_dict(), vec![1_u8, 2, 3])));
    let movie = edit
        .add_movie_dictionary(
            "clip.mov",
            Some(1.25),
            Some(-90),
            Some(&MoviePoster::Stream(poster)),
        )
        .expect("add movie dictionary");
    let mut activation = Dictionary::new();
    activation.insert("Start", Object::Integer(2));
    let id = edit
        .add_movie_annotation(
            0,
            Rect::new(10.0, 20.0, 110.0, 90.0),
            movie,
            Some("Clip"),
            Some("Play it"),
            Some(&MovieAnnotationActivation::Dictionary(activation.clone())),
        )
        .expect("add movie annotation");
    let saved = edit.save_incremental().expect("save");
    let document = Document::open(&saved[..]).expect("reopen");
    assert_eq!(
        document.movie_annotations(0).expect("read movies"),
        vec![MovieAnnotation {
            id: Some(id),
            rect: Rect::new(10.0, 20.0, 110.0, 90.0),
            title: Some("Clip".into()),
            contents: Some("Play it".into()),
            movie,
            activation: MovieAnnotationActivation::Dictionary(activation),
            flags: 0,
        }]
    );
    assert_eq!(
        document.movie_dictionary(movie).expect("movie dictionary"),
        MovieDictionary {
            id: movie,
            file: "clip.mov".into(),
            aspect: Some(1.25),
            rotate: -90,
            poster: MoviePoster::Stream(poster),
        }
    );
    let annot = object_dict(&document, id);
    assert_eq!(
        annot.get(b"Subtype").and_then(Object::as_name),
        Some(&b"Movie"[..])
    );
    assert_eq!(annot.get(b"F").and_then(Object::as_integer), Some(0));
    assert_eq!(
        annot.get(b"Movie").and_then(Object::as_reference),
        Some(movie)
    );
    assert!(!annot.contains_key(b"AP"));
}

#[test]
fn movie_setters_round_trip_clear_and_preserve_other_keys() {
    let mut edit = MutableDocument::new(Document::open(fixture()).expect("opens"));
    let replacement = edit
        .add_movie_dictionary("replacement.mov", None, None, None)
        .expect("replacement dictionary");
    edit.set_movie_annotation_title(0, 0, Some("New"))
        .expect("set title");
    edit.set_movie_annotation_contents(0, 0, None)
        .expect("clear contents");
    edit.set_movie_annotation_movie(0, 0, replacement)
        .expect("set movie");
    edit.set_movie_annotation_activation(0, 0, Some(&MovieAnnotationActivation::Boolean(true)))
        .expect("set activation");
    edit.set_movie_dictionary_file(ObjectId::new(7, 0), "changed.mov")
        .expect("set file");
    edit.set_movie_dictionary_aspect(ObjectId::new(7, 0), Some(2.0))
        .expect("set aspect");
    edit.set_movie_dictionary_rotate(ObjectId::new(7, 0), Some(180))
        .expect("set rotate");
    edit.set_movie_dictionary_poster(ObjectId::new(7, 0), Some(&MoviePoster::Boolean(false)))
        .expect("set poster");
    let saved = edit.save_incremental().expect("save");
    let document = Document::open(&saved[..]).expect("reopen");
    let movies = document.movie_annotations(0).expect("read movies");
    assert_eq!(movies[0].title.as_deref(), Some("New"));
    assert_eq!(movies[0].contents, None);
    assert_eq!(movies[0].movie, replacement);
    assert_eq!(movies[0].flags, 4);
    let dictionary = document
        .movie_dictionary(ObjectId::new(7, 0))
        .expect("movie dictionary");
    assert_eq!(dictionary.file, "changed.mov");
    assert_eq!(dictionary.aspect, Some(2.0));
    assert_eq!(dictionary.rotate, 180);
    assert_eq!(dictionary.poster, MoviePoster::Boolean(false));
    assert!(object_dict(&document, ObjectId::new(7, 0)).contains_key(b"Keep"));

    let mut edit = MutableDocument::new(document);
    edit.set_movie_annotation_title(0, 0, None)
        .expect("clear title");
    edit.set_movie_annotation_activation(0, 0, None)
        .expect("clear activation");
    edit.set_movie_dictionary_aspect(ObjectId::new(7, 0), None)
        .expect("clear aspect");
    edit.set_movie_dictionary_rotate(ObjectId::new(7, 0), None)
        .expect("clear rotate");
    edit.set_movie_dictionary_poster(ObjectId::new(7, 0), None)
        .expect("clear poster");
    let saved = edit.save_incremental().expect("save2");
    let document = Document::open(&saved[..]).expect("reopen2");
    let movies = document.movie_annotations(0).expect("read movies");
    assert_eq!(movies[0].title, None);
    assert_eq!(
        movies[0].activation,
        MovieAnnotationActivation::Boolean(true)
    );
    let dictionary = document
        .movie_dictionary(ObjectId::new(7, 0))
        .expect("movie dictionary");
    assert_eq!(dictionary.aspect, None);
    assert_eq!(dictionary.rotate, 0);
    assert_eq!(dictionary.poster, MoviePoster::Boolean(false));
    let annot = object_dict(&document, ObjectId::new(4, 0));
    for key in [b"T".as_slice(), b"Contents", b"A"] {
        assert!(!annot.contains_key(key));
    }
    assert!(annot.contains_key(b"NM"));
    assert!(annot.contains_key(b"Custom"));
    let raw = object_dict(&document, ObjectId::new(7, 0));
    for key in [b"Aspect".as_slice(), b"Rotate", b"Poster"] {
        assert!(!raw.contains_key(key));
    }
}

#[test]
fn malformed_movie_entries_are_rejected() {
    let valid_movie = "<< /F (movie.mov) >>";
    let not_dict = "<< /Type /NotADictionary true >>";
    let cases = [
        ("", valid_movie),
        (" /Movie << /F (a.mov) >>", valid_movie),
        (" /Movie 9 0 R", valid_movie),
        (" /Movie 5 0 R", not_dict),
        (" /Movie 5 0 R /T 7", valid_movie),
        (" /Movie 5 0 R /Contents [1]", valid_movie),
        (" /Movie 5 0 R /A 7", valid_movie),
        (" /Movie 5 0 R /F (yes)", valid_movie),
    ];
    for (suffix, movie) in cases {
        let annot = format!("<< /Type /Annot /Subtype /Movie /Rect [10 20 110 90]{suffix} >>");
        let doc = Document::open(movie_case(&annot, movie, None)).expect("opens");
        assert!(doc.movie_annotations(0).is_err(), "annotation {annot}");
    }
    let annot = "<< /Type /Annot /Subtype /Movie /Rect [10 20 30] /Movie 5 0 R >>";
    let doc = Document::open(movie_case(annot, valid_movie, None)).expect("opens");
    assert!(doc.movie_annotations(0).is_err());

    let annot = "<< /Type /Annot /Subtype /Movie /Rect [10 20 110 90] /Movie 5 0 R >>";
    let dictionary_cases = [
        "/Rotate 90",
        "/F (movie.mov) /Aspect 0",
        "/F (movie.mov) /Aspect -1",
        "/F (movie.mov) /Aspect /Wide",
        "/F (movie.mov) /Aspect [4 2 1]",
        "/F (movie.mov) /Aspect [0 2]",
        "/F (movie.mov) /Rotate 45",
        "/F (movie.mov) /Rotate /90",
        "/F (movie.mov) /Poster 7",
        "/F (movie.mov) /Poster 6 0 R",
        "/F 7",
        "/F ()",
        "/F << >>",
        "/F << /F 7 >>",
        "/F << /UF 7 /F (movie.mov) >>",
    ];
    for dictionary in dictionary_cases {
        let pdf = movie_case(
            annot,
            &format!("<< {dictionary} >>"),
            Some("<< /NotAStream true >>"),
        );
        let doc = Document::open(pdf).expect("opens");
        assert!(doc.movie_annotations(0).is_err(), "dictionary {dictionary}");
    }

    let long = "a".repeat(4097);
    let pdf = movie_case(
        &format!(
            "<< /Type /Annot /Subtype /Movie /Rect [10 20 110 90] /Movie 5 0 R /T ({long}) >>"
        ),
        valid_movie,
        None,
    );
    let doc = Document::open(pdf).expect("opens");
    assert!(matches!(
        doc.movie_annotations(0),
        Err(Error::TooMany { .. })
    ));

    let pdf = movie_case(
        "<< /Type /Annot /Subtype /Movie /Rect [10 20 110 90] /Movie 5 0 R >>",
        "<< /F << /F (plain.mov) /UF (unicode.mov) >> /Aspect [4 2] /Poster true >>",
        None,
    );
    let doc = Document::open(pdf).expect("opens");
    let dictionary = doc.movie_dictionary(ObjectId::new(5, 0)).expect("movie");
    assert_eq!(dictionary.file, "unicode.mov");
    assert_eq!(dictionary.aspect, Some(2.0));
    assert_eq!(dictionary.poster, MoviePoster::Boolean(true));
}

#[test]
fn movie_dictionary_caps_are_enforced() {
    let mut extras = String::new();
    for index in 0..4096 {
        extras.push_str(&format!(" /K{index} 1"));
    }
    let cases = [
        (
            format!("<< /Type /Annot /Subtype /Movie /Rect [10 20 110 90] /Movie 5 0 R{extras} >>"),
            "<< /F (movie.mov) >>".into(),
        ),
        (
            "<< /Type /Annot /Subtype /Movie /Rect [10 20 110 90] /Movie 5 0 R >>".into(),
            format!("<< /F (movie.mov){extras} >>"),
        ),
        (
            format!(
                "<< /Type /Annot /Subtype /Movie /Rect [10 20 110 90] /Movie 5 0 R /A << /Start 1{extras} >> >>"
            ),
            "<< /F (movie.mov) >>".into(),
        ),
        (
            "<< /Type /Annot /Subtype /Movie /Rect [10 20 110 90] /Movie 5 0 R >>".into(),
            format!("<< /F << /F (movie.mov){extras} >> >>"),
        ),
    ];
    for (annot, movie) in cases {
        let doc = Document::open(movie_case(&annot, &movie, None)).expect("opens");
        assert!(matches!(
            doc.movie_annotations(0),
            Err(Error::TooMany { .. })
        ));
    }
}

#[test]
fn invalid_movie_authoring_is_rejected_without_changes() {
    let mut edit = blank_edit();
    let before = edit.changes().len();
    let next = edit.next_object();
    assert!(edit.add_movie_dictionary("", None, None, None).is_err());
    assert!(
        edit.add_movie_dictionary("a.mov", Some(0.0), None, None)
            .is_err()
    );
    assert!(
        edit.add_movie_dictionary("a.mov", None, Some(45), None)
            .is_err()
    );
    let missing_poster = MoviePoster::Stream(ObjectId::new(99, 0));
    assert!(
        edit.add_movie_dictionary("a.mov", None, None, Some(&missing_poster))
            .is_err()
    );
    assert_eq!(edit.changes().len(), before, "refusals add no objects");
    assert_eq!(edit.next_object(), next, "refusals consume no object ids");
    let movie = edit
        .add_movie_dictionary("a.mov", None, None, None)
        .expect("movie dictionary");
    let rect = Rect::new(10.0, 10.0, 20.0, 20.0);
    let before = edit.changes().len();
    let next = edit.next_object();
    let nan_rect = Rect {
        x0: f64::NAN,
        y0: 0.0,
        x1: 10.0,
        y1: 10.0,
    };
    assert!(
        edit.add_movie_annotation(0, nan_rect, movie, None, None, None)
            .is_err()
    );
    let flat = Rect::new(10.0, 10.0, 10.0, 20.0);
    assert!(
        edit.add_movie_annotation(0, flat, movie, None, None, None)
            .is_err()
    );
    assert!(
        edit.add_movie_annotation(0, rect, ObjectId::new(99, 0), None, None, None)
            .is_err()
    );
    let long = "x".repeat(4097);
    assert!(matches!(
        edit.add_movie_annotation(0, rect, movie, Some(&long), None, None),
        Err(Error::TooMany { .. })
    ));
    let mut huge = Dictionary::new();
    for index in 0..4097 {
        huge.insert(format!("K{index}"), Object::Integer(1));
    }
    assert!(matches!(
        edit.add_movie_annotation(
            0,
            rect,
            movie,
            None,
            None,
            Some(&MovieAnnotationActivation::Dictionary(huge)),
        ),
        Err(Error::TooMany { .. })
    ));
    assert!(
        edit.add_movie_annotation(7, rect, movie, None, None, None)
            .is_err()
    );
    assert_eq!(edit.changes().len(), before, "refusals add no objects");
    assert_eq!(edit.next_object(), next, "refusals consume no object ids");

    let mut edit = blank_edit();
    edit.add_highlight_annotation(0, rect, [1.0, 0.0, 0.0], None)
        .expect("highlight");
    let before = edit.changes().len();
    assert!(edit.set_movie_annotation_title(0, 0, Some("T")).is_err());
    assert!(edit.set_movie_annotation_contents(0, 0, Some("C")).is_err());
    let activation = MovieAnnotationActivation::Boolean(false);
    assert!(
        edit.set_movie_annotation_activation(0, 0, Some(&activation))
            .is_err()
    );
    assert!(
        edit.set_movie_annotation_movie(0, 0, ObjectId::new(4, 0))
            .is_err()
    );
    assert_eq!(edit.changes().len(), before, "non-Movie edit refused");
}

#[test]
fn movie_action_target_validates_movie_dictionary_file_spec() {
    let action = "<< /Type /Annot /Subtype /Link /Rect [0 0 10 10] \
         /A << /S /Movie /Annotation 4 0 R >> >>";
    let base = |movie: &str| {
        build_pdf(&[
            "<< /Type /Catalog /Pages 2 0 R >>".into(),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] \
             /Annots [4 0 R 5 0 R 6 0 R] >>"
                .into(),
            "<< /Type /Annot /Subtype /Movie /Rect [0 0 10 10] /Movie 6 0 R >>".into(),
            action.into(),
            movie.into(),
        ])
    };
    let doc = Document::open(base("<< /F (clip.mov) >>")).expect("opens");
    assert!(doc.page_annotation_movie_actions(0).is_ok());
    let doc = Document::open(base("<< /F 7 >>")).expect("opens");
    assert!(matches!(
        doc.page_annotation_movie_actions(0),
        Err(Error::Malformed { .. })
    ));
}
