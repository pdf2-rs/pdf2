use pdf2::{Document, Error, FieldKind, FieldValue, fields};

fn fixture() -> Document {
    Document::open(std::fs::read("tests/fixtures/forms-fill.pdf").expect("fixture")).expect("opens")
}

#[test]
fn the_field_tree_reads_nested_names_and_inherits_the_type() {
    let document = fixture();
    let fields = fields(&document).expect("fields");
    let names: Vec<&str> = fields.iter().map(|field| field.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "Name.First",
            "Agree",
            "Seal",
            "Bare",
            "Notes",
            "Code",
            "Choice"
        ],
        "document order"
    );

    let first = fields
        .iter()
        .find(|field| field.name == "Name.First")
        .expect("Name.First");
    assert_eq!(first.kind, FieldKind::Text, "the /FT is on the parent");
    assert_eq!(first.value, Some(FieldValue::Text(String::new())));

    let agree = fields
        .iter()
        .find(|field| field.name == "Agree")
        .expect("Agree");
    assert_eq!(agree.kind, FieldKind::Button);
    assert_eq!(
        agree.value,
        Some(FieldValue::Name("Off".into())),
        "the initial /V is /Off"
    );
}

#[test]
fn a_document_without_an_acroform_has_no_fields() {
    let document =
        Document::open(std::fs::read("tests/fixtures/text.pdf").expect("fixture")).expect("opens");
    assert!(fields(&document).expect("fields").is_empty());
}

#[test]
fn a_cyclic_field_tree_is_refused_not_overflowed() {
    // `/Kids` pointing back at the field itself is a cycle; the walk must
    // refuse it at the depth ceiling rather than recurse the stack.
    let mut out = Vec::new();
    out.extend_from_slice(b"%PDF-1.7\n");
    let mut offsets = Vec::new();
    let mut object = |out: &mut Vec<u8>, body: &str| {
        offsets.push(out.len());
        out.extend_from_slice(body.as_bytes());
    };
    object(
        &mut out,
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R /AcroForm 3 0 R >>\nendobj\n",
    );
    object(
        &mut out,
        "2 0 obj\n<< /Type /Pages /Kids [4 0 R] /Count 1 >>\nendobj\n",
    );
    object(&mut out, "3 0 obj\n<< /Fields [5 0 R] >>\nendobj\n");
    object(
        &mut out,
        "4 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>\nendobj\n",
    );
    object(
        &mut out,
        "5 0 obj\n<< /T (loop) /FT /Tx /Kids [5 0 R] >>\nendobj\n",
    );
    let xref = out.len();
    out.extend_from_slice(b"xref\n0 6\n0000000000 65535 f \n");
    for offset in &offsets {
        out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(
        format!("trailer\n<< /Size 6 /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n").as_bytes(),
    );
    let document = Document::open(out).expect("opens");
    let error = fields(&document).expect_err("a cyclic field tree is refused");
    assert!(
        matches!(
            error,
            Error::TooMany {
                what: "form field depth",
                ..
            }
        ),
        "{error:?}"
    );
}
