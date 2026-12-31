//! Entry cap on movie dictionaries when setters add an absent key (§13.4
//! Table 306).

use pdf2::{Document, Error, MoviePoster, MutableDocument, ObjectId};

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

fn full_movie_dictionary_pdf() -> Vec<u8> {
    let mut dict = String::from("<< /F (movie.mov)");
    for index in 0..4095 {
        dict.push_str(&format!(" /K{index} 0"));
    }
    dict.push_str(" >>");
    build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] >>".into(),
        dict,
    ])
}

#[test]
fn setters_refuse_absent_key_past_entry_cap_without_changing_dictionary() {
    let movie = ObjectId::new(4, 0);
    let mut edit =
        MutableDocument::new(Document::open(full_movie_dictionary_pdf()).expect("opens"));
    let expected = Err(Error::TooMany {
        what: "a movie dictionary's entries",
        limit: 4096,
    });
    assert_eq!(edit.set_movie_dictionary_aspect(movie, Some(1.5)), expected);
    assert_eq!(edit.set_movie_dictionary_rotate(movie, Some(90)), expected);
    assert_eq!(
        edit.set_movie_dictionary_poster(movie, Some(&MoviePoster::Boolean(true))),
        expected
    );
    assert!(edit.changes().is_empty(), "refusals leave no change");
}

#[test]
fn setters_add_keys_to_normal_movie_dictionary() {
    let mut edit = MutableDocument::new(Document::open(blank_pdf()).expect("blank pdf opens"));
    let movie = edit
        .add_movie_dictionary("movie.mov", None, None, None)
        .expect("add movie dictionary");
    edit.set_movie_dictionary_aspect(movie, Some(1.5))
        .expect("set aspect");
    edit.set_movie_dictionary_rotate(movie, Some(90))
        .expect("set rotate");
    edit.set_movie_dictionary_poster(movie, Some(&MoviePoster::Boolean(true)))
        .expect("set poster");
    let saved = edit.save_incremental().expect("save");
    let document = Document::open(&saved[..]).expect("reopen");
    let written = document.movie_dictionary(movie).expect("movie dictionary");
    assert_eq!(written.aspect, Some(1.5));
    assert_eq!(written.rotate, 90);
    assert_eq!(written.poster, MoviePoster::Boolean(true));
}
