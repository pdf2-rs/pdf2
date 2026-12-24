//! Trailer `/ID` and first-object linearization entries are read on demand and
//! never expand a nested direct array before its shape is validated.

use pdf2::{Document, DocumentId};

fn pdf_with_trailer(objects: &[&str], trailer_keys: &str) -> Vec<u8> {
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
            "trailer\n<< /Size {} {trailer_keys} >>\nstartxref\n{xref}\n%%EOF\n",
            objects.len() + 1
        )
        .as_bytes(),
    );
    out
}

const CATALOG: &str = "<< /Type /Catalog /Pages 3 0 R >>";
const PAGES: &str = "<< /Type /Pages /Kids [4 0 R] /Count 1 >>";
const PAGE: &str = "<< /Type /Page /Parent 3 0 R /MediaBox [0 0 10 10] >>";

fn linearized(first: &str) -> Document {
    Document::open(pdf_with_trailer(
        &[first, CATALOG, PAGES, PAGE],
        "/Root 2 0 R",
    ))
    .expect("opens")
}

#[test]
fn linearization_array_version_is_ignored_not_resolved() {
    let document = linearized("<< /Linearized [99 0 R] /L 4096 >>");
    assert_eq!(document.linearization().expect("linearization"), None);
}

#[test]
fn linearization_scalar_arrays_are_ignored_not_resolved() {
    let document =
        linearized("<< /Linearized 1 /L [99 0 R] /O 3 /E 2048 /N 1 /T 3800 /H [1024 128] >>");
    let linear = document
        .linearization()
        .expect("linearization")
        .expect("present");
    assert_eq!(linear.version, 1);
    assert_eq!(linear.file_length, None);
    assert_eq!(linear.first_page_object, Some(3));
    assert_eq!(linear.hint_offset, Some(1024));
}

#[test]
fn linearization_hint_ignores_trailing_references() {
    let document = linearized("<< /Linearized 1 /L 4096 /H [1024 99 0 R] >>");
    let linear = document
        .linearization()
        .expect("linearization")
        .expect("present");
    assert_eq!(linear.hint_offset, Some(1024));
}

#[test]
fn linearization_hint_ignores_a_nested_first_array() {
    let document = linearized("<< /Linearized 1 /L 4096 /H [[99 0 R] 128] >>");
    let linear = document
        .linearization()
        .expect("linearization")
        .expect("present");
    assert_eq!(linear.hint_offset, None);
}

#[test]
fn trailer_identifier_ignores_a_trailing_nested_array() {
    let objects = [CATALOG, PAGES, PAGE];
    let document = Document::open(pdf_with_trailer(
        &objects,
        "/Root 1 0 R /ID [<00> <01> [99 0 R]]",
    ))
    .expect("opens");
    assert_eq!(
        document.identifier(),
        Some(DocumentId {
            permanent: vec![0],
            changing: vec![1],
        })
    );
}
