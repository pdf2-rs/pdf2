use pdf2::{Document, Error, Object};
use std::fmt::Write as _;

const LIMIT: usize = 65_536;

fn oversized_dictionary() -> String {
    let mut dict = String::from("<< /Type /Catalog /Pages 2 0 R ");
    for index in 0..=LIMIT {
        let _ = write!(dict, "/K{index} 0 ");
    }
    dict.push_str(">>");
    dict
}

fn pdf_with_catalog(catalog: &str) -> Vec<u8> {
    let mut out = b"%PDF-2.0\n".to_vec();
    let bodies = [
        catalog.to_owned(),
        "<< /Type /Pages /Kids [] /Count 0 >>".to_owned(),
    ];
    let mut offsets = Vec::new();
    for (index, body) in bodies.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n{body}\nendobj\n", index + 1).as_bytes());
    }
    let xref = out.len();
    out.extend_from_slice(
        format!("xref\n0 {}\n0000000000 65535 f \n", bodies.len() + 1).as_bytes(),
    );
    for offset in &offsets {
        out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
            bodies.len() + 1
        )
        .as_bytes(),
    );
    out
}

#[test]
fn a_dictionary_past_the_entry_ceiling_is_refused() {
    let input = oversized_dictionary();
    let error = pdf2::parse_object(input.as_bytes()).expect_err("over the ceiling");
    assert!(
        matches!(
            error,
            Error::TooMany {
                what: "dictionary entries",
                limit
            } if limit == LIMIT
        ),
        "{error}"
    );
}

#[test]
fn a_catalog_dictionary_past_the_entry_ceiling_is_refused_end_to_end() {
    let pdf = pdf_with_catalog(&oversized_dictionary());
    let document = Document::open(pdf).expect("open only parses the trailer");
    let error = document.catalog().expect_err("over the ceiling");
    assert!(
        matches!(
            error,
            Error::TooMany {
                what: "dictionary entries",
                limit
            } if limit == LIMIT
        ),
        "{error}"
    );
}

#[test]
fn duplicate_keys_past_the_index_threshold_replace_in_place() {
    let mut input = String::from("<< ");
    for index in 0..200 {
        let _ = write!(input, "/K{index} {index} ");
    }
    input.push_str("/K5 999 >>");
    let object = pdf2::parse_object(input.as_bytes()).expect("dictionary");
    let dict = object.as_dict().expect("dictionary");
    assert_eq!(dict.len(), 200, "a duplicate key does not add an entry");
    assert_eq!(
        dict.get(b"K5"),
        Some(&Object::Integer(999)),
        "the later value wins"
    );
    let names: Vec<&[u8]> = dict.iter().map(|(name, _)| name).collect();
    assert_eq!(names[5], b"K5", "the first position is kept");
}
