use alloc::collections::BTreeMap;

use super::{
    XrefEntry, find_last, header_version, parse_xref_section, read_xref_chain,
    register_object_stream_contents, startxref_offset,
};

/// A minimal classic-xref PDF built with correct offsets.
fn minimal_pdf() -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(b"%PDF-2.0\n");
    let first = out.len();
    out.extend_from_slice(b"1 0 obj\n<< /Type /Catalog >>\nendobj\n");
    let xref = out.len();
    out.extend_from_slice(b"xref\n0 2\n");
    out.extend_from_slice(b"0000000000 65535 f \n");
    out.extend_from_slice(format!("{first:010} 00000 n \n").as_bytes());
    out.extend_from_slice(b"trailer\n<< /Size 2 /Root 1 0 R >>\n");
    out.extend_from_slice(format!("startxref\n{xref}\n%%EOF\n").as_bytes());
    out
}

#[test]
fn header_versions_are_sniffed() {
    assert_eq!(header_version(b"%PDF-2.0\nrest").expect("header"), "2.0");
    assert_eq!(
        header_version(b"junk%PDF-2.0\r\nrest").expect("header"),
        "2.0",
        "the header may sit within the first 1024 bytes"
    );
    assert_eq!(
        header_version(b"%PDF-1.7\n").expect("1.x header"),
        "1.7",
        "PDF 1.x is the format of almost every real file"
    );
    assert_eq!(header_version(b"%PDF-1.4\r\n").expect("1.x header"), "1.4");
    assert!(header_version(b"%PDF-3.0\n").is_err());
    assert!(header_version(b"%PDF-2.\n").is_err());
    assert!(header_version(b"%PDF-x.0\n").is_err());
    assert!(header_version(b"no header at all").is_err());
    assert!(header_version(b"").is_err());
}

#[test]
fn startxref_is_found_after_the_tables() {
    let pdf = minimal_pdf();
    let offset = startxref_offset(&pdf).expect("startxref");
    assert!(pdf[offset..].starts_with(b"xref"));
    assert!(startxref_offset(b"%PDF-2.0\n%%EOF").is_err());
    assert!(startxref_offset(b"%PDF-2.0\nstartxref\n999999\n%%EOF").is_err());
}

#[test]
fn cross_reference_sections_parse_subsections() {
    let pdf = minimal_pdf();
    let offset = startxref_offset(&pdf).expect("startxref");
    let (entries, trailer) = parse_xref_section(&pdf, offset).expect("section");
    assert_eq!(entries.len(), 2);
    assert_eq!(trailer.get(b"Size"), Some(&crate::Object::Integer(2)));
    let (merged, newest) = read_xref_chain(&pdf).expect("chain");
    assert_eq!(merged.len(), 2);
    assert_eq!(newest.get(b"Size"), Some(&crate::Object::Integer(2)));
}

fn dict_of(entries: &[(&str, crate::Object)]) -> crate::Dictionary {
    let mut dict = crate::Dictionary::new();
    for (name, value) in entries {
        dict.insert(name.as_bytes(), value.clone());
    }
    dict
}

#[test]
fn xref_stream_widths_and_index_have_spec_defaults() {
    let dict = dict_of(&[
        ("Size", crate::Object::Integer(7)),
        (
            "W",
            crate::Object::array([
                crate::Object::Integer(1),
                crate::Object::Integer(4),
                crate::Object::Integer(2),
            ]),
        ),
    ]);
    assert_eq!(
        crate::xref_stream::xref_widths(&dict).expect("widths"),
        [1, 4, 2]
    );
    assert_eq!(
        crate::xref_stream::xref_index(&dict).expect("default index"),
        vec![(0, 7)],
        "/Index defaults to one subsection covering 0..Size"
    );

    let dict = dict_of(&[
        (
            "W",
            crate::Object::array([
                crate::Object::Integer(1),
                crate::Object::Integer(4),
                crate::Object::Integer(2),
            ]),
        ),
        (
            "Index",
            crate::Object::array([
                crate::Object::Integer(4),
                crate::Object::Integer(1),
                crate::Object::Integer(7),
                crate::Object::Integer(1),
            ]),
        ),
    ]);
    assert_eq!(
        crate::xref_stream::xref_index(&dict).expect("explicit index"),
        vec![(4, 1), (7, 1)]
    );

    let bad = dict_of(&[("Size", crate::Object::Integer(1))]);
    assert!(
        crate::xref_stream::xref_widths(&bad).is_err(),
        "/W is required"
    );
    let bad = dict_of(&[
        ("Size", crate::Object::Integer(1)),
        ("W", crate::Object::array([crate::Object::Integer(9)])),
    ]);
    assert!(
        crate::xref_stream::xref_widths(&bad).is_err(),
        "/W larger than 8 bytes"
    );
    let bad = dict_of(&[
        ("Size", crate::Object::Integer(1)),
        ("W", crate::Object::array([crate::Object::Integer(0)])),
    ]);
    assert!(
        crate::xref_stream::xref_widths(&bad).is_err(),
        "/W must not be all zero"
    );
}

#[test]
fn zero_width_fields_take_their_defaults() {
    // `w0 = 0` means "type 1" and `w2 = 0` means "generation 0".
    let row = [0x00, 0x00, 0x01];
    let mut cursor = 0;
    assert_eq!(
        crate::xref_stream::read_xref_field(&row, &mut cursor, 0, 1).expect("default"),
        1
    );
    assert_eq!(cursor, 0, "a zero-width field consumes nothing");
    assert_eq!(
        crate::xref_stream::read_xref_field(&row, &mut cursor, 2, 0).expect("value"),
        0x0000
    );
    assert_eq!(
        crate::xref_stream::read_xref_field(&row, &mut cursor, 1, 0).expect("value"),
        1
    );
    assert_eq!(cursor, 3);
    // Reading past the row is an error, not a panic.
    assert!(crate::xref_stream::read_xref_field(&row, &mut cursor, 2, 0).is_err());
}

#[test]
fn cross_reference_streams_map_all_three_entry_types() {
    // Three rows of /W [1 2 1]: free, in-use, compressed.
    let mut data =
        b"%PDF-2.0\n7 0 obj\n<< /Type /XRef /Size 3 /Length 12 /W [1 2 1] >>\nstream\n".to_vec();
    let offset = 9;
    data.extend_from_slice(&[0, 0, 0, 0]);
    data.extend_from_slice(&[1, 0x03, 0xE7, 5]);
    data.extend_from_slice(&[2, 0x00, 0x07, 3]);
    data.extend_from_slice(b"\nendstream\nendobj\n");
    let (entries, dict) = crate::xref_stream::parse_xref_stream(&data, offset).expect("section");
    assert_eq!(dict.get(b"Size"), Some(&crate::Object::Integer(3)));
    assert_eq!(
        entries.get(&0),
        Some(&super::XrefEntry::Free { generation: 0 })
    );
    assert_eq!(
        entries.get(&1),
        Some(&super::XrefEntry::InUse {
            offset: 999,
            generation: 5
        })
    );
    assert_eq!(
        entries.get(&2),
        Some(&super::XrefEntry::Compressed {
            stream: 7,
            index: 3
        })
    );
}

#[test]
fn unknown_cross_reference_stream_entry_types_are_free() {
    // Four rows of /W [1 2 1]: free, in-use, compressed, unknown type 3.
    let mut data =
        b"%PDF-2.0\n7 0 obj\n<< /Type /XRef /Size 4 /Length 16 /W [1 2 1] >>\nstream\n".to_vec();
    let offset = 9;
    data.extend_from_slice(&[0, 0, 0, 0]);
    data.extend_from_slice(&[1, 0x03, 0xE7, 5]);
    data.extend_from_slice(&[2, 0x00, 0x07, 3]);
    data.extend_from_slice(&[3, 0x03, 0xE7, 0]);
    data.extend_from_slice(b"\nendstream\nendobj\n");
    let (entries, _) = crate::xref_stream::parse_xref_stream(&data, offset).expect("section");
    assert_eq!(
        entries.get(&0),
        Some(&super::XrefEntry::Free { generation: 0 })
    );
    assert_eq!(
        entries.get(&1),
        Some(&super::XrefEntry::InUse {
            offset: 999,
            generation: 5
        })
    );
    assert_eq!(
        entries.get(&2),
        Some(&super::XrefEntry::Compressed {
            stream: 7,
            index: 3
        })
    );
    assert_eq!(
        entries.get(&3),
        Some(&super::XrefEntry::Free { generation: 0 }),
        "an unknown type denotes the null object (Table 18)"
    );
}

#[test]
fn a_cross_reference_stream_without_type_is_rejected() {
    let mut data = b"7 0 obj\n<< /Size 3 /Length 4 /W [1 2 1] >>\nstream\n".to_vec();
    let offset = 9;
    data.extend_from_slice(&[0, 0, 0, 0]);
    data.extend_from_slice(b"\nendstream\nendobj\n");
    assert!(crate::xref_stream::parse_xref_stream(&data, offset).is_err());
}

#[test]
fn object_stream_headers_parse_directly_only_when_canonical() {
    let mut data = b"3 0 5 10 ".to_vec();
    let first = data.len();
    data.extend_from_slice(b"<< /A 1 >> << /B 2 >>");
    assert_eq!(
        super::parse_object_stream_header(&data, first, 2),
        Some(vec![(3, 0), (5, 10)])
    );

    let mut commented = b"3 0 5 10 % note\n".to_vec();
    let first = commented.len();
    commented.extend_from_slice(b"<< >>");
    assert_eq!(
        super::parse_object_stream_header(&commented, first, 2),
        None,
        "a comment takes the token parser, which skips it"
    );

    let mut numeric = b"3 0 ".to_vec();
    let first = numeric.len();
    numeric.extend_from_slice(b"5 10 ");
    assert_eq!(
        super::parse_object_stream_header(&numeric, first, 1),
        None,
        "a numeric body token could continue the last header integer"
    );
}

#[test]
fn find_last_returns_the_final_match() {
    assert_eq!(find_last(b"abab", b"ab"), Some(2));
    assert_eq!(find_last(b"abab", b"zz"), None);
    assert_eq!(find_last(b"a", b"ab"), None);
}

/// A classic-xref PDF whose object 5 is a page with a sizable direct value.
fn generation_pdf(generation: u16, xref_generation: u16) -> Vec<u8> {
    let mut out = b"%PDF-2.0\n".to_vec();
    let catalog = out.len();
    out.extend_from_slice(b"1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n");
    let pages = out.len();
    out.extend_from_slice(b"2 0 obj\n<< /Type /Pages /Kids [5 0 R] /Count 1 >>\nendobj\n");
    let page = out.len();
    let note = "a".repeat(4096);
    out.extend_from_slice(
        format!(
            "5 {generation} obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Contents ({note}) >>\nendobj\n"
        )
        .as_bytes(),
    );
    let xref = out.len();
    out.extend_from_slice(b"xref\n0 6\n");
    out.extend_from_slice(b"0000000000 65535 f \n");
    out.extend_from_slice(format!("{catalog:010} 00000 n \n").as_bytes());
    out.extend_from_slice(format!("{pages:010} 00000 n \n").as_bytes());
    out.extend_from_slice(b"0000000000 00000 f \n");
    out.extend_from_slice(b"0000000000 00000 f \n");
    out.extend_from_slice(format!("{page:010} {xref_generation:05} n \n").as_bytes());
    out.extend_from_slice(b"trailer\n<< /Size 6 /Root 1 0 R >>\n");
    out.extend_from_slice(format!("startxref\n{xref}\n%%EOF\n").as_bytes());
    out
}

#[test]
fn stale_generations_share_one_cache_entry() {
    for (generation, xref_generation) in [(0, 0), (2, 2)] {
        let document =
            super::Document::open(generation_pdf(generation, xref_generation)).expect("opens");
        let current = document
            .get_object(crate::ObjectId::new(5, xref_generation))
            .expect("current generation");
        let stale_zero = document
            .get_object(crate::ObjectId::new(5, 0))
            .expect("zero generation");
        let stale_one = document
            .get_object(crate::ObjectId::new(5, 1))
            .expect("stale generation");
        assert_eq!(current, stale_zero);
        assert_eq!(current, stale_one);
        let crate::Object::Dictionary(dict) = &current else {
            panic!("object 5 is a page dictionary");
        };
        let Some(crate::Object::String(note)) = dict.get(b"Contents") else {
            panic!("the direct value is a string");
        };
        assert_eq!(note.as_bytes().len(), 4096);
        let cache = document.cache.borrow();
        assert_eq!(cache.len(), 1, "stale generations share one entry");
        assert!(cache.contains_key(&crate::ObjectId::new(5, xref_generation)));
    }
}

fn append_object(
    data: &mut Vec<u8>,
    xref: &mut BTreeMap<u32, XrefEntry>,
    number: u32,
    body: &[u8],
) {
    let offset = data.len();
    data.extend_from_slice(format!("{number} 0 obj\n").as_bytes());
    data.extend_from_slice(body);
    data.extend_from_slice(b"\nendobj\n");
    xref.insert(
        number,
        XrefEntry::InUse {
            offset,
            generation: 0,
        },
    );
}

fn append_objstm(
    data: &mut Vec<u8>,
    xref: &mut BTreeMap<u32, XrefEntry>,
    number: u32,
    count: i64,
    first: i64,
    decoded: &[u8],
) {
    let payload = miniz_oxide::deflate::compress_to_vec_zlib(decoded, 6);
    let mut body = format!(
        "<< /Type /ObjStm /N {count} /First {first} /Filter /FlateDecode /Length {} >>\nstream\n",
        payload.len()
    )
    .into_bytes();
    body.extend_from_slice(&payload);
    body.extend_from_slice(b"\nendstream");
    append_object(data, xref, number, &body);
}

fn object_stream_payload(number: u32, body: &str) -> (i64, Vec<u8>) {
    let header = format!("{number} 0 ");
    let first = header.len() as i64;
    let mut decoded = header.into_bytes();
    decoded.extend_from_slice(body.as_bytes());
    (first, decoded)
}

#[test]
fn recovery_decode_budget_is_shared_across_object_streams() {
    let mut data = Vec::new();
    let mut xref = BTreeMap::new();
    append_object(&mut data, &mut xref, 1, b"<< /Type /Catalog >>");
    let body = "x".repeat(19);
    let (first, payload) = object_stream_payload(10, &body);
    let budget = payload.len() * 2 + payload.len() / 2;
    append_objstm(&mut data, &mut xref, 2, 1, first, &payload);
    let (first, payload) = object_stream_payload(11, &body);
    append_objstm(&mut data, &mut xref, 3, 1, first, &payload);
    let (first, payload) = object_stream_payload(12, &body);
    append_objstm(&mut data, &mut xref, 4, 1, first, &payload);

    let trailer = register_object_stream_contents(&data, &mut xref, budget).expect("trailer");
    assert_eq!(
        xref.get(&10),
        Some(&XrefEntry::Compressed {
            stream: 2,
            index: 0
        })
    );
    assert_eq!(
        xref.get(&11),
        Some(&XrefEntry::Compressed {
            stream: 3,
            index: 0
        })
    );
    assert_eq!(
        xref.get(&12),
        None,
        "the third stream would exceed the shared recovery budget"
    );
    assert_eq!(
        trailer.get(b"Root"),
        Some(&crate::Object::Reference(crate::ObjectId::new(1, 0)))
    );
}

#[test]
fn recovery_skips_zero_count_object_streams_before_decoding() {
    let mut data = Vec::new();
    let mut xref = BTreeMap::new();
    append_object(&mut data, &mut xref, 1, b"<< /Type /Catalog >>");
    let zero_stream = vec![b'x'; 48];
    append_objstm(&mut data, &mut xref, 2, 0, 0, &zero_stream);
    let (first, payload) = object_stream_payload(10, &"x".repeat(19));
    append_objstm(&mut data, &mut xref, 3, 1, first, &payload);

    let trailer = register_object_stream_contents(&data, &mut xref, 60).expect("trailer");
    assert_eq!(
        xref.get(&10),
        Some(&XrefEntry::Compressed {
            stream: 3,
            index: 0
        }),
        "/N 0 must not consume the recovery decode budget"
    );
    assert_eq!(
        trailer.get(b"Root"),
        Some(&crate::Object::Reference(crate::ObjectId::new(1, 0)))
    );
}

#[test]
fn recovery_skips_impossible_first_before_decoding() {
    let mut data = Vec::new();
    let mut xref = BTreeMap::new();
    append_object(&mut data, &mut xref, 1, b"<< /Type /Catalog >>");
    let body = "x".repeat(19);
    let (_, payload) = object_stream_payload(10, &body);
    append_objstm(&mut data, &mut xref, 2, 1, 1000, &payload);
    let (first, payload) = object_stream_payload(11, &body);
    append_objstm(&mut data, &mut xref, 3, 1, first, &payload);
    let (first, payload) = object_stream_payload(12, &body);
    append_objstm(&mut data, &mut xref, 4, 1, first, &payload);

    let trailer = register_object_stream_contents(&data, &mut xref, 50).expect("trailer");
    assert_eq!(xref.get(&10), None);
    assert_eq!(
        xref.get(&11),
        Some(&XrefEntry::Compressed {
            stream: 3,
            index: 0
        })
    );
    assert_eq!(
        xref.get(&12),
        Some(&XrefEntry::Compressed {
            stream: 4,
            index: 0
        }),
        "the impossible /First stream must not consume the decode budget"
    );
    assert_eq!(
        trailer.get(b"Root"),
        Some(&crate::Object::Reference(crate::ObjectId::new(1, 0)))
    );
}
