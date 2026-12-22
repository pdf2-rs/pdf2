use pdf2::{Document, Error};

fn extraction_error(content: &[u8]) -> Error {
    let document = Document::open(include_bytes!("fixtures/text.pdf")).expect("open");
    document
        .extract_text_from(content, None)
        .expect_err("deep stack refused")
}

#[test]
fn deep_content_operand_stacks_are_refused() {
    let err = extraction_error("1 ".repeat(4097).as_bytes());
    assert!(
        matches!(err, Error::TooMany { what, limit } if what.contains("content operands") && limit == 4096),
        "{err:?}"
    );
}

#[test]
fn unbounded_distinct_text_lines_are_refused() {
    // Each new Tm position creates a line; the interpreter scans existing lines
    // on every insertion, so 4097 distinct lines is both quadratic work and
    // unbounded line storage. The 4096-line cap refuses it before it grows.
    let mut content = String::new();
    for y in 0..=4096 {
        content.push_str(&format!("1 0 0 1 0 {y} Tm [-300] TJ\n"));
    }
    let err = extraction_error(content.as_bytes());
    assert!(
        matches!(err, Error::TooMany { what, limit } if what.contains("text lines") && limit == 4096),
        "{err:?}"
    );
}

#[test]
fn deep_ctm_and_marked_content_stacks_are_refused() {
    let q = extraction_error("q ".repeat(257).as_bytes());
    assert!(
        matches!(q, Error::TooMany { what, limit } if what.contains("saved graphics") && limit == 256),
        "{q:?}"
    );
    let bmc = extraction_error("/P BMC ".repeat(257).as_bytes());
    assert!(
        matches!(bmc, Error::TooMany { what, limit } if what.contains("marked-content") && limit == 256),
        "{bmc:?}"
    );
}
