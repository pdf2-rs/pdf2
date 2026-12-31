//! Rectilinear number-format `/F` validation and round-trip authoring
//! (§12.9.1 Table 268).

use pdf2::{Document, Error, MutableDocument};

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

fn page_with_measure(measure: &str) -> Vec<u8> {
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Measure {measure} >>"),
    ])
}

fn open(bytes: &[u8]) -> Document {
    Document::open(bytes).expect("document opens")
}

fn x_measure(extra: &str) -> String {
    format!("<< /Type /Measure /Subtype /RL /X [<< /U (in) /C 1 {extra} >>] >>")
}

#[test]
fn valid_fraction_names_read_and_author_back() {
    for fraction in ["D", "F", "R", "T"] {
        let document = open(&page_with_measure(&x_measure(&format!("/F /{fraction}"))));
        let measure = document
            .page_rectilinear_measure(0)
            .expect("read measure")
            .expect("rectilinear measure");
        assert_eq!(
            measure.x[0].fraction.as_deref(),
            Some(fraction),
            "valid /F /{fraction} reads"
        );

        let mut edit = MutableDocument::new(open(&page_with_measure(&x_measure(&format!(
            "/F /{fraction}"
        )))));
        edit.set_page_rectilinear_measure(0, Some(&measure))
            .unwrap_or_else(|error| panic!("author /F /{fraction}: {error}"));
        let saved = edit.save_incremental().expect("save incremental");
        let reopened = open(&saved);
        assert_eq!(
            reopened
                .page_rectilinear_measure(0)
                .expect("read authored measure"),
            Some(measure),
            "/F /{fraction} round-trips"
        );
    }
}

#[test]
fn invalid_and_empty_fraction_names_are_refused() {
    for extra in ["/F /Q", "/F /DF", "/F /", "/F (D)"] {
        let document = open(&page_with_measure(&x_measure(extra)));
        let error = document
            .page_rectilinear_measure(0)
            .expect_err("invalid fraction is an error");
        assert!(
            matches!(error, Error::Malformed { .. }),
            "{extra}: {error:?}"
        );
        let expected = if extra == "/F /" {
            "must not be empty"
        } else if extra == "/F (D)" {
            "must be a name"
        } else {
            "must be D, F, R or T"
        };
        assert!(error.to_string().contains(expected), "{extra}: {error}");
    }
}
