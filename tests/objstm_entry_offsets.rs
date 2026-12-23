use pdf2::{Document, Error, Object};

fn xref_row(kind: u8, field_two: u32, field_three: u16) -> [u8; 7] {
    let mut row = [0_u8; 7];
    row[0] = kind;
    row[1..5].copy_from_slice(&field_two.to_be_bytes());
    row[5..7].copy_from_slice(&field_three.to_be_bytes());
    row
}

/// A PDF whose `/ObjStm` 4 holds two compressed objects, 6 (index 0) and 7
/// (index 1), at the header pairs given above the body.
fn pdf_with_entry_offsets(header: &str, body: &str) -> Vec<u8> {
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::new();
    let mut object = |out: &mut Vec<u8>, body: &[u8]| {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n", offsets.len()).as_bytes());
        out.extend_from_slice(body);
        out.extend_from_slice(b"\nendobj\n");
    };
    object(&mut out, b"<< /Type /Catalog /Pages 2 0 R >>");
    object(&mut out, b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>");
    object(
        &mut out,
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>",
    );
    let data = format!("{header}{body}");
    let objstm = format!(
        "<< /Type /ObjStm /N 2 /First {} /Length {} >>\nstream\n{data}\nendstream",
        header.len(),
        data.len()
    );
    object(&mut out, objstm.as_bytes());
    let xref_offset = out.len() as u32;
    offsets.push(out.len());
    let mut rows = Vec::with_capacity(8 * 7);
    rows.extend_from_slice(&xref_row(0, 0, 65_535));
    for offset in &offsets {
        rows.extend_from_slice(&xref_row(1, *offset as u32, 0));
    }
    rows.extend_from_slice(&xref_row(2, 4, 0));
    rows.extend_from_slice(&xref_row(2, 4, 1));
    out.extend_from_slice(b"5 0 obj\n");
    out.extend_from_slice(
        format!(
            "<< /Type /XRef /Size 8 /W [1 4 2] /Root 1 0 R /Length {} >>\nstream\n",
            rows.len()
        )
        .as_bytes(),
    );
    out.extend_from_slice(&rows);
    out.extend_from_slice(b"\nendstream\nendobj\n");
    out.extend_from_slice(format!("startxref\n{xref_offset}\n%%EOF\n").as_bytes());
    out
}

#[test]
fn objstm_entries_sharing_a_body_offset_are_refused() {
    // Both entries point at offset 0 of a two-byte body. Parsing every entry
    // to the end of the stream let `/N` entries multiply the decoded body by
    // `/N`; the entries must instead own disjoint byte ranges.
    let pdf = pdf_with_entry_offsets("6 0 7 0 ", "42");
    let document = Document::open(pdf).expect("open");
    let error = document
        .get_object_by_number(6)
        .expect_err("aliased entries must not resolve");
    assert!(matches!(error, Error::Malformed { .. }), "{error}");
    assert!(error.to_string().contains("share a body offset"), "{error}");
    assert!(
        document.get_object_by_number(7).is_err(),
        "the aliased sibling is refused too"
    );
}

#[test]
fn objstm_entries_out_of_header_order_still_parse_their_own_ranges() {
    // Object 6 starts at body offset 3 and object 7 at offset 0. Sorting the
    // offsets to bound each slice must not reorder the objects relative to
    // their header indices.
    let pdf = pdf_with_entry_offsets("6 3 7 0 ", "42 99");
    let document = Document::open(pdf).expect("open");
    assert_eq!(
        document.get_object_by_number(6).expect("object 6"),
        Object::Integer(99)
    );
    assert_eq!(
        document.get_object_by_number(7).expect("object 7"),
        Object::Integer(42)
    );
}
