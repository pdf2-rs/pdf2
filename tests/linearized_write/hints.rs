//! Independent Annex F bit reader used by `linearized_write.rs`.

use pdf2::{Document, Object};

use super::{Info, integer, object_length, offset};

struct Bits<'a> {
    data: &'a [u8],
    at: usize,
}

impl Bits<'_> {
    fn get(&mut self, width: u32) -> u64 {
        let mut value = 0u64;
        for _ in 0..width {
            let byte = self.data[self.at / 8];
            value = (value << 1) | u64::from((byte >> (7 - self.at % 8)) & 1);
            self.at += 1;
        }
        value
    }

    fn align(&mut self) {
        self.at = self.at.div_ceil(8) * 8;
    }

    fn column(&mut self, count: usize, width: u32) -> Vec<u64> {
        let values = (0..count).map(|_| self.get(width)).collect();
        self.align();
        values
    }

    fn byte(&self) -> usize {
        self.at / 8
    }
}

pub(super) struct Page {
    pub offset: u64,
    pub length: u64,
    pub objects: u64,
    pub content_offset: u64,
    pub content_length: u64,
    pub shared: Vec<u64>,
}

pub(super) struct Group {
    pub number: u64,
    pub offset: u64,
    pub length: u64,
    pub objects: u64,
}

pub(super) struct Decoded {
    pub pages: Vec<Page>,
    pub groups: Vec<Group>,
    pub first_offset: u64,
    pub logical: Vec<usize>,
}

pub(super) fn adjusted(offset: u64, info: &Info) -> u64 {
    if offset >= info.hint_offset as u64 {
        offset + info.hint_length as u64
    } else {
        offset
    }
}

fn decode(data: &[u8], shared_at: usize, first_page: u32, page_count: usize) -> Decoded {
    let mut bits = Bits { data, at: 0 };
    let min_objects = bits.get(32);
    let first_offset = bits.get(32);
    let object_bits = bits.get(16) as u32;
    let min_length = bits.get(32);
    let length_bits = bits.get(16) as u32;
    let min_content_offset = bits.get(32);
    let content_offset_bits = bits.get(16) as u32;
    let min_content_length = bits.get(32);
    let content_length_bits = bits.get(16) as u32;
    let shared_count_bits = bits.get(16) as u32;
    let id_bits = bits.get(16) as u32;
    let numerator_bits = bits.get(16) as u32;
    let denominator = bits.get(16);
    assert_eq!(denominator, 1);
    assert_eq!(
        numerator_bits, 0,
        "accepted shares use content position zero"
    );

    let object_deltas = bits.column(page_count, object_bits);
    let length_deltas = bits.column(page_count, length_bits);
    let shared_counts = bits.column(page_count, shared_count_bits);
    let shared_total: usize = shared_counts.iter().map(|value| *value as usize).sum();
    assert_eq!(
        shared_total, 0,
        "accepted output has no cross-page shared references"
    );
    let identifiers = bits.column(shared_total, id_bits);
    let numerators = bits.column(shared_total, numerator_bits);
    assert!(numerators.iter().all(|numerator| *numerator == 0));
    let content_offsets = bits.column(page_count, content_offset_bits);
    let content_lengths = bits.column(page_count, content_length_bits);
    assert_eq!(bits.byte(), shared_at, "page table ends at /S");

    let mut pages = Vec::with_capacity(page_count);
    let mut cursor = 0usize;
    for index in 0..page_count {
        let count = shared_counts[index] as usize;
        pages.push(Page {
            offset: 0,
            length: min_length + length_deltas[index],
            objects: min_objects + object_deltas[index],
            content_offset: min_content_offset + content_offsets[index],
            content_length: min_content_length + content_lengths[index],
            shared: identifiers[cursor..cursor + count].to_vec(),
        });
        cursor += count;
    }
    assert_eq!(bits.byte(), shared_at);
    let first_shared_number = bits.get(32);
    let first_shared_offset = bits.get(32);
    let first_groups = bits.get(32) as usize;
    let total_groups = bits.get(32) as usize;
    let group_object_bits = bits.get(16) as u32;
    let min_group_length = bits.get(32);
    let group_length_bits = bits.get(16) as u32;
    let group_lengths = bits.column(total_groups, group_length_bits);
    let signatures = bits.column(total_groups, 1);
    assert!(signatures.iter().all(|flag| *flag == 0));
    let object_counts = bits.column(total_groups, group_object_bits);
    assert_eq!(
        bits.byte(),
        data.len(),
        "shared table ends at stream length"
    );

    let mut groups = Vec::with_capacity(total_groups);
    let mut number = u64::from(first_page);
    let mut group_offset = first_offset;
    for index in 0..total_groups {
        if index == first_groups {
            number = first_shared_number;
            group_offset = first_shared_offset;
        }
        let objects = object_counts[index] + 1;
        let length = min_group_length + group_lengths[index];
        groups.push(Group {
            number,
            offset: group_offset,
            length,
            objects,
        });
        number += objects;
        group_offset += length;
    }
    Decoded {
        pages,
        groups,
        first_offset,
        logical: Vec::new(),
    }
}

pub(super) fn verify(bytes: &[u8], document: &Document, info: &Info) -> Decoded {
    let Object::Stream(stream) = document
        .get_object_by_number(info.hint_number)
        .expect("hint stream")
    else {
        panic!("hint object is not a stream");
    };
    let shared_at = integer(stream.dict(), b"S") as usize;
    let data = document.decode_stream(&stream).expect("hint data");
    let first_logical = info
        .dict
        .get(b"P")
        .and_then(Object::as_integer)
        .unwrap_or(0) as usize;
    let document_pages = document.pages().expect("pages");
    let first_page = document_pages[first_logical].id.expect("first page").number;
    let mut decoded = decode(&data, shared_at, first_page, document_pages.len());
    decoded.logical = core::iter::once(first_logical)
        .chain((0..document_pages.len()).filter(|index| *index != first_logical))
        .collect();

    // Annex F entries start with the linearized first page, followed by every
    // remaining page in physical order. Locations accumulate in that same order.
    decoded.pages[0].offset = decoded.first_offset;
    let mut accumulated = decoded.first_offset + decoded.pages[0].length;
    for page in decoded.pages.iter_mut().skip(1) {
        page.offset = accumulated;
        accumulated += page.length;
    }

    for (entry, page) in decoded.pages.iter().enumerate() {
        let logical = decoded.logical[entry];
        let id = document_pages[logical].id.expect("page id").number;
        assert_eq!(adjusted(page.offset, info), offset(document, id) as u64);
        let expected_length: usize = (id..id + page.objects as u32)
            .map(|number| object_length(bytes, document, number, info.main_xref))
            .sum();
        assert_eq!(
            page.length, expected_length as u64,
            "page entry {entry} length"
        );
        let Object::Dictionary(dict) = document
            .get_object(document_pages[logical].id.expect("id"))
            .expect("page")
        else {
            panic!("page dictionary");
        };
        let check_single = |content: u32| {
            assert_eq!(
                page.content_offset,
                (offset(document, content) - offset(document, id)) as u64
            );
            assert_eq!(
                page.content_length,
                object_length(bytes, document, content, info.main_xref) as u64
            );
        };
        match dict.get(b"Contents") {
            Some(Object::Reference(id)) => {
                match document.get_object(*id).expect("content target") {
                    Object::Null => assert_eq!((page.content_offset, page.content_length), (0, 0)),
                    Object::Stream(_) => check_single(id.number),
                    _ => panic!("accepted non-stream content target"),
                }
            }
            Some(Object::Array(items)) if items.len() > 1 => {
                assert_eq!(page.content_offset, 0, "whole-page multi-stream span");
                assert_eq!(page.content_length, page.length);
            }
            Some(Object::Array(items)) => {
                if let Some(content) = items.first().and_then(Object::as_reference) {
                    check_single(content.number);
                } else {
                    assert_eq!((page.content_offset, page.content_length), (0, 0));
                }
            }
            _ => assert_eq!((page.content_offset, page.content_length), (0, 0)),
        }
        assert!(
            page.shared
                .iter()
                .all(|id| (*id as usize) < decoded.groups.len())
        );
    }
    assert_eq!(
        integer(&info.dict, b"E") as u64,
        adjusted(decoded.pages[0].offset, info) + decoded.pages[0].length
    );
    for group in &decoded.groups {
        assert_eq!(
            adjusted(group.offset, info),
            offset(document, group.number as u32) as u64
        );
        let expected: usize = (group.number..group.number + group.objects)
            .map(|number| object_length(bytes, document, number as u32, info.main_xref))
            .sum();
        assert_eq!(group.length, expected as u64);
    }
    decoded
}
