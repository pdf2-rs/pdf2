use pdf2::{Document, Error};

fn pdf(objects: &[String], root: u32) -> Vec<u8> {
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
            "trailer\n<< /Size {} /Root {root} 0 R >>\nstartxref\n{xref}\n%%EOF\n",
            objects.len() + 1
        )
        .as_bytes(),
    );
    out
}

fn oversized_dictionary(prefix: &str) -> String {
    let mut body = String::from("<< ");
    body.push_str(prefix);
    for index in 0..4097 {
        body.push_str(&format!("/K{index} false "));
    }
    body.push_str(">>");
    body
}

fn assert_too_many<T: core::fmt::Debug>(result: pdf2::Result<T>) {
    match result {
        Err(Error::TooMany { .. }) => {}
        other => panic!("expected TooMany, got {other:?}"),
    }
}

#[test]
fn acro_form_entries_are_capped() {
    let form = oversized_dictionary("");
    let bytes = pdf(
        &[
            format!("<< /Type /Catalog /Pages 2 0 R /AcroForm {form} >>"),
            "<< /Type /Pages /Kids [] /Count 0 >>".to_owned(),
        ],
        1,
    );
    let document = Document::open(&bytes[..]).expect("opens");
    assert_too_many(pdf2::fields(&document));
}

#[test]
fn structure_root_entries_are_capped() {
    let root = oversized_dictionary("");
    let bytes = pdf(
        &[
            format!("<< /Type /Catalog /Pages 2 0 R /StructTreeRoot {root} >>"),
            "<< /Type /Pages /Kids [] /Count 0 >>".to_owned(),
        ],
        1,
    );
    let document = Document::open(&bytes[..]).expect("opens");
    assert_too_many(document.structure_tree());
}

#[test]
fn document_part_root_entries_are_capped() {
    let root = oversized_dictionary("/DPartRootNode << >> ");
    let bytes = pdf(
        &[
            format!("<< /Type /Catalog /Pages 2 0 R /DPartRoot {root} >>"),
            "<< /Type /Pages /Kids [] /Count 0 >>".to_owned(),
        ],
        1,
    );
    let document = Document::open(&bytes[..]).expect("opens");
    assert_too_many(document.document_parts());
}
