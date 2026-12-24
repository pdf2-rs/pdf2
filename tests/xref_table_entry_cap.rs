//! A classic cross-reference subsection count is bounded by the object limit
//! before its entry table is reserved; a padded file must not size a table
//! from a count the entries cannot fill.

use pdf2::{DEFAULT_OBJECT_LIMIT, Document, Error};

#[test]
fn a_classic_xref_subsection_past_the_object_limit_is_refused_before_reserving() {
    // The declared count is one past the object ceiling. A comment pads the
    // file past the count so the old `count <= data.len()` check accepts it;
    // no `n g obj` header is present, so recovery cannot hide the refusal.
    let count = DEFAULT_OBJECT_LIMIT + 1;
    let padding = "x".repeat(count + 64);
    let mut out = b"%PDF-2.0\n".to_vec();
    out.extend_from_slice(format!("xref\n0 {count}\n%{padding}\n").as_bytes());
    let xref = 9usize;
    out.extend_from_slice(
        format!("trailer\n<< /Size 2 /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n").as_bytes(),
    );
    assert!(out.len() > count);
    let error = Document::open(out).expect_err("over the cross-reference entry cap");
    assert!(
        matches!(
            error,
            Error::TooMany {
                what: "cross-reference entries",
                limit
            } if limit == DEFAULT_OBJECT_LIMIT
        ),
        "{error:?}"
    );
}
