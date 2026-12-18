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
