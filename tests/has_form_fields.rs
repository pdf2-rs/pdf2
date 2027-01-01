use pdf2::{Document, Error};

fn pdf(objects: &[&str]) -> Vec<u8> {
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::new();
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

fn open_pdf(objects: &[&str]) -> Document {
    Document::open(pdf(objects)).expect("opens")
}

fn assert_matches_fields(document: &Document) {
    assert_eq!(
        document.has_form_fields().expect("check"),
        !pdf2::fields(document).expect("fields").is_empty()
    );
}

#[test]
fn absent_acroform_has_no_fields() {
    let text = Document::open(include_bytes!("fixtures/text.pdf")).expect("opens");
    assert!(!text.has_form_fields().expect("check"));
    assert_matches_fields(&text);

    for objects in [
        &[
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [] /Count 0 >>",
        ][..],
        &[
            "<< /Type /Catalog /Pages 2 0 R /AcroForm null >>",
            "<< /Type /Pages /Kids [] /Count 0 >>",
        ][..],
        &[
            "<< /Type /Catalog /Pages 2 0 R /AcroForm 3 0 R >>",
            "<< /Type /Pages /Kids [] /Count 0 >>",
            "null",
        ][..],
    ] {
        let document = open_pdf(objects);
        assert!(!document.has_form_fields().expect("check"));
        assert_matches_fields(&document);
    }
}

#[test]
fn empty_or_null_fields_have_no_fields() {
    for objects in [
        &[
            "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [] >> >>",
            "<< /Type /Pages /Kids [] /Count 0 >>",
        ][..],
        &[
            "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields null >> >>",
            "<< /Type /Pages /Kids [] /Count 0 >>",
        ][..],
        &[
            "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields 3 0 R >> >>",
            "<< /Type /Pages /Kids [] /Count 0 >>",
            "null",
        ][..],
        &[
            "<< /Type /Catalog /Pages 2 0 R /AcroForm 3 0 R >>",
            "<< /Type /Pages /Kids [] /Count 0 >>",
            "<< /Fields [] >>",
        ][..],
    ] {
        let document = open_pdf(objects);
        assert!(!document.has_form_fields().expect("check"));
        assert_matches_fields(&document);
    }
}

#[test]
fn present_fields_are_found_through_the_field_tree() {
    let document = Document::open(include_bytes!("fixtures/forms-fill.pdf")).expect("opens");
    assert!(document.has_form_fields().expect("check"));
    assert_matches_fields(&document);

    let nested = open_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /AcroForm 3 0 R >>",
        "<< /Type /Pages /Kids [] /Count 0 >>",
        "<< /Fields [4 0 R] >>",
        "<< /T (group) /FT /Tx /Kids [5 0 R] >>",
        "<< /T (leaf) >>",
    ]);
    assert!(nested.has_form_fields().expect("check"));
    assert_matches_fields(&nested);
}

#[test]
fn malformed_acroform_structures_match_fields_errors() {
    for objects in [
        &[
            "<< /Type /Catalog /Pages 2 0 R /AcroForm 42 >>",
            "<< /Type /Pages /Kids [] /Count 0 >>",
        ][..],
        &[
            "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields 42 >> >>",
            "<< /Type /Pages /Kids [] /Count 0 >>",
        ][..],
        &[
            "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [42] >> >>",
            "<< /Type /Pages /Kids [] /Count 0 >>",
        ][..],
        &[
            "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [<< /T (x) >>] >> >>",
            "<< /Type /Pages /Kids [] /Count 0 >>",
        ][..],
        &[
            "<< /Type /Catalog /Pages 2 0 R /AcroForm 3 0 R >>",
            "<< /Type /Pages /Kids [] /Count 0 >>",
            "<< /Fields [4 0 R] >>",
            "<< /T (loop) /FT /Tx /Kids [4 0 R] >>",
        ][..],
    ] {
        let document = open_pdf(objects);
        let expected = pdf2::fields(&document).expect_err("fields refuse malformed input");
        assert_eq!(
            document
                .has_form_fields()
                .expect_err("check refuses malformed input"),
            expected
        );
    }
}

#[test]
fn oversized_fields_and_kids_arrays_hit_the_same_caps() {
    let mut list = String::from("[");
    for _ in 0..4097 {
        list.push_str("<< /T (x) /FT /Tx >>");
    }
    list.push(']');
    let acro = format!("<< /Fields {list} >>");
    let document = open_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /AcroForm 3 0 R >>",
        "<< /Type /Pages /Kids [] /Count 0 >>",
        acro.as_str(),
    ]);
    assert!(matches!(
        document.has_form_fields(),
        Err(Error::TooMany {
            what: "/AcroForm /Fields entries",
            limit: 4096
        })
    ));
    assert_eq!(
        document.has_form_fields(),
        pdf2::fields(&document).map(|fields| !fields.is_empty())
    );

    let mut kids = String::from("[");
    for _ in 0..4097 {
        kids.push_str("<< /T (x) >> ");
    }
    kids.push(']');
    let field = format!("<< /T (node) /FT /Tx /Kids {kids} >>");
    let document = open_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /AcroForm 3 0 R >>",
        "<< /Type /Pages /Kids [] /Count 0 >>",
        "<< /Fields [4 0 R] >>",
        field.as_str(),
    ]);
    assert!(matches!(
        document.has_form_fields(),
        Err(Error::TooMany {
            what: "/Kids entries",
            limit: 4096
        })
    ));
    assert_eq!(
        document.has_form_fields(),
        pdf2::fields(&document).map(|fields| !fields.is_empty())
    );
}
