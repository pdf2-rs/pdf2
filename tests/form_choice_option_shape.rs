//! Every `/Opt` entry is a text string or a one/two-string array (12.7.4.4);
//! malformed entries are an error, not silently skipped.

use pdf2::{Document, Error};

fn pdf(objects: &[String]) -> Vec<u8> {
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n{body}\nendobj\n", index + 1).as_bytes());
    }
    let xref = out.len();
    out.extend_from_slice(format!("xref\n0 {}\n", objects.len() + 1).as_bytes());
    out.extend_from_slice(b"0000000000 65535 f \n");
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

fn with_options(options: &str) -> Document {
    Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R] >> >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>".into(),
        format!("<< /T (Choice) /FT /Ch /Opt [{options}] >>"),
    ]))
    .expect("opens")
}

fn choices_error(options: &str) -> Error {
    let document = with_options(options);
    let fields = pdf2::fields(&document).expect("fields");
    fields[0]
        .choices(&document)
        .expect_err("a malformed /Opt entry must be refused")
}

#[test]
fn a_non_string_option_entry_is_refused() {
    let error = choices_error("(alpha) 42");
    assert!(
        matches!(error, Error::Malformed { .. }),
        "expected malformed /Opt error, got {error:?}"
    );
}

#[test]
fn a_non_string_array_option_entry_is_refused() {
    let error = choices_error("[(alpha) 42]");
    assert!(
        matches!(error, Error::Malformed { .. }),
        "expected malformed /Opt error, got {error:?}"
    );
}

#[test]
fn an_option_array_with_more_than_two_strings_is_refused() {
    let error = choices_error("[(alpha) (Alpha display) (extra)]");
    assert!(
        matches!(error, Error::Malformed { .. }),
        "expected malformed /Opt error, got {error:?}"
    );
}

#[test]
fn one_and_two_string_options_still_read() {
    let document = with_options("(alpha) [(beta) (Beta display)]");
    let fields = pdf2::fields(&document).expect("fields");
    let choices = fields[0].choices(&document).expect("choices");
    assert_eq!(choices.len(), 2);
    assert_eq!(choices[0].export, "alpha");
    assert_eq!(choices[0].display, "alpha");
    assert_eq!(choices[1].export, "beta");
    assert_eq!(choices[1].display, "Beta display");
}
