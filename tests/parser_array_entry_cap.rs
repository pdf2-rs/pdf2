//! Array entries are bounded before a direct or compressed object can grow a
//! vector without limit. The generic outer bound must not preempt lower
//! domain-specific limits such as `/Kids`.

use pdf2::{Document, Error, Object};

const LIMIT: usize = pdf2::DEFAULT_OBJECT_LIMIT;

fn array_with_entries(entries: usize) -> String {
    let mut array = String::from("[");
    for index in 0..entries {
        if index != 0 {
            array.push(' ');
        }
        array.push('0');
    }
    array.push(']');
    array
}

fn pdf_with_objects(objects: &[String]) -> Vec<u8> {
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

fn xref_row(kind: u8, field_two: u32, field_three: u16) -> [u8; 7] {
    let mut row = [0_u8; 7];
    row[0] = kind;
    row[1..5].copy_from_slice(&field_two.to_be_bytes());
    row[5..7].copy_from_slice(&field_three.to_be_bytes());
    row
}

/// Object 2 is an array inside Flate-compressed `/ObjStm` 3. The cross-
/// reference stream makes that compressed member reachable through the normal
/// public document lookup rather than calling the parser directly.
fn pdf_with_compressed_array(array: &str) -> Vec<u8> {
    let mut out = b"%PDF-2.0\n".to_vec();
    let catalog_offset = out.len() as u32;
    out.extend_from_slice(b"1 0 obj\n<< /Type /Catalog >>\nendobj\n");

    let header = b"2 0\n";
    let mut payload = header.to_vec();
    payload.extend_from_slice(array.as_bytes());
    let compressed = miniz_oxide::deflate::compress_to_vec_zlib(&payload, 6);
    let object_stream_offset = out.len() as u32;
    out.extend_from_slice(
        format!(
            "3 0 obj\n<< /Type /ObjStm /N 1 /First {} /Filter /FlateDecode /Length {} >>\nstream\n",
            header.len(),
            compressed.len()
        )
        .as_bytes(),
    );
    out.extend_from_slice(&compressed);
    out.extend_from_slice(b"\nendstream\nendobj\n");

    let xref_offset = out.len() as u32;
    let mut rows = Vec::with_capacity(5 * 7);
    rows.extend_from_slice(&xref_row(0, 0, 65_535));
    rows.extend_from_slice(&xref_row(1, catalog_offset, 0));
    rows.extend_from_slice(&xref_row(2, 3, 0));
    rows.extend_from_slice(&xref_row(1, object_stream_offset, 0));
    rows.extend_from_slice(&xref_row(1, xref_offset, 0));
    out.extend_from_slice(
        format!(
            "4 0 obj\n<< /Type /XRef /Size 5 /W [1 4 2] /Root 1 0 R /Length {} >>\nstream\n",
            rows.len()
        )
        .as_bytes(),
    );
    out.extend_from_slice(&rows);
    out.extend_from_slice(b"\nendstream\nendobj\n");
    out.extend_from_slice(format!("startxref\n{xref_offset}\n%%EOF\n").as_bytes());
    out
}

fn assert_array_cap(error: Error) {
    assert!(
        matches!(
            error,
            Error::TooMany {
                what: "array entries",
                limit
            } if limit == LIMIT
        ),
        "{error:?}"
    );
}

#[test]
fn a_direct_array_past_the_entry_ceiling_is_refused() {
    let error =
        pdf2::parse_object(array_with_entries(LIMIT + 1).as_bytes()).expect_err("over the ceiling");
    assert_array_cap(error);
}

#[test]
fn an_array_at_the_entry_ceiling_still_parses() {
    let object = pdf2::parse_object(array_with_entries(LIMIT).as_bytes()).expect("at the ceiling");
    assert!(matches!(object, Object::Array(items) if items.len() == LIMIT));
}

#[test]
fn a_kids_array_keeps_its_lower_domain_specific_cap() {
    let kids = vec!["3 0 R"; pdf2::DEFAULT_PAGE_LIMIT + 1].join(" ");
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        format!("<< /Type /Pages /Kids [{kids}] /Count 1 >>"),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>".to_owned(),
    ];
    let document = Document::open(pdf_with_objects(&objects)).expect("opens");
    assert!(matches!(
        document.page_count(),
        Err(Error::TooMany {
            what: "/Kids entries",
            limit
        }) if limit == pdf2::DEFAULT_PAGE_LIMIT
    ));
}

#[test]
fn a_compressed_object_stream_array_past_the_ceiling_is_refused_end_to_end() {
    let pdf = pdf_with_compressed_array(&array_with_entries(LIMIT + 1));
    assert!(
        pdf.len() < 16 * 1024,
        "compressed input is {} bytes",
        pdf.len()
    );
    let document = Document::open(pdf).expect("open only reads the cross-reference stream");
    let error = document
        .get_object_by_number(2)
        .expect_err("the compressed array is over the ceiling");
    assert_array_cap(error);
}
