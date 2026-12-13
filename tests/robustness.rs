//! One robustness corpus over every committed fixture (Q10, M10).
//!
//! The claim this file defends is narrow and checkable: **no input, however
//! truncated or mutated, makes the crate panic**. Each fixture is opened from
//! every truncation and from a spread of byte mutations; whenever an input does
//! open, the whole public read API is exercised on it, because the interesting
//! failures are the ones that parse far enough to reach the page tree, the
//! filters or the text interpreter.
//!
//! Sweeps are sampled (`mutation_step`) rather than exhaustive where a single
//! open is expensive: the AES-256 fixture runs a 64-round key stretch on every
//! successful open, so a full sweep would dominate the suite. The file written
//! by this crate's own writer is swept the same way, so the corpus covers what
//! `save()` emits as well as the fixtures.

use pdf2::{Document, Rect};

struct Fixture {
    name: &'static str,
    bytes: &'static [u8],
    /// Mutate every `step`-th byte; 1 means every byte.
    mutation_step: usize,
    /// Replacement byte values, applied one at a time.
    replacements: &'static [u8],
    /// Passwords tried when opening.
    passwords: &'static [&'static [u8]],
}

const FIXTURES: &[Fixture] = &[
    Fixture {
        name: "classic-xref.pdf",
        bytes: include_bytes!("fixtures/classic-xref.pdf"),
        mutation_step: 3,
        replacements: &[0x00, 0xFF, b'X'],
        passwords: &[b""],
    },
    Fixture {
        name: "classic-twin.pdf",
        bytes: include_bytes!("fixtures/classic-twin.pdf"),
        mutation_step: 3,
        replacements: &[0x00, 0xFF, b'X'],
        passwords: &[b""],
    },
    Fixture {
        name: "xref-stream.pdf",
        bytes: include_bytes!("fixtures/xref-stream.pdf"),
        mutation_step: 3,
        replacements: &[0x00, 0xFF, b'X'],
        passwords: &[b""],
    },
    Fixture {
        name: "xref-stream-prev.pdf",
        bytes: include_bytes!("fixtures/xref-stream-prev.pdf"),
        mutation_step: 4,
        replacements: &[0x00, 0xFF, b'X'],
        passwords: &[b""],
    },
    Fixture {
        name: "hybrid-xref.pdf",
        bytes: include_bytes!("fixtures/hybrid-xref.pdf"),
        mutation_step: 4,
        replacements: &[0x00, 0xFF, b'X'],
        passwords: &[b""],
    },
    Fixture {
        name: "page-tree.pdf",
        bytes: include_bytes!("fixtures/page-tree.pdf"),
        mutation_step: 5,
        replacements: &[0x00, 0xFF, b'X'],
        passwords: &[b""],
    },
    Fixture {
        name: "text.pdf",
        bytes: include_bytes!("fixtures/text.pdf"),
        mutation_step: 5,
        replacements: &[0x00, 0xFF, b'X'],
        passwords: &[b""],
    },
    Fixture {
        name: "plain-twin.pdf",
        bytes: include_bytes!("fixtures/plain-twin.pdf"),
        mutation_step: 5,
        replacements: &[0x00, 0xFF, b'X'],
        passwords: &[b""],
    },
    Fixture {
        name: "encrypted-r6.pdf",
        bytes: include_bytes!("fixtures/encrypted-r6.pdf"),
        // One successful open runs the 64-round key stretch, so this sweep is
        // coarse on purpose; `tests/encryption.rs` covers the password paths.
        mutation_step: 97,
        replacements: &[0xFF],
        passwords: &[b"user"],
    },
];

/// The bytes `save()` produces for a small document.
fn written_bytes() -> Vec<u8> {
    let mut document = Document::new();
    document.add_page(
        Rect::new(0.0, 0.0, 612.0, 792.0),
        "BT /F1 24 Tf 72 700 Td (Robustness) Tj ET",
    );
    document.add_page(
        Rect::new(0.0, 0.0, 200.0, 300.0),
        "BT /F1 12 Tf 10 20 Td (two) Tj ET",
    );
    document.save().expect("save")
}

/// Exercise everything a caller can do with a document that did open.
fn exercise(document: &Document) {
    let _ = document.version();
    let _ = document.trailer();
    let _ = document.catalog();
    let _ = document.has_metadata();
    let _ = document.metadata();
    if let Ok(pages) = document.pages() {
        for page in pages.iter().take(4) {
            let _ = document.page_content(page);
            let _ = document.extract_text(page);
        }
    }
    let _ = document.page_count();
    let _ = document.page(0);
    for number in 0..12 {
        if let Ok(object) = document.get_object_by_number(number)
            && let Some(stream) = object.as_stream()
        {
            let _ = document.decode_stream(stream);
        }
    }
}

fn truncations(name: &str, bytes: &[u8], passwords: &[&[u8]]) {
    for end in 0..bytes.len() {
        for password in passwords {
            if let Ok(document) = Document::open_with_password(&bytes[..end], password) {
                exercise(&document);
            }
        }
    }
    let _ = name;
}

fn mutations(name: &str, bytes: &[u8], step: usize, replacements: &[u8], passwords: &[&[u8]]) {
    for offset in (0..bytes.len()).step_by(step) {
        for replacement in replacements {
            let mut mutated = bytes.to_vec();
            mutated[offset] = *replacement;
            for password in passwords {
                if let Ok(document) = Document::open_with_password(mutated.clone(), password) {
                    exercise(&document);
                }
            }
        }
    }
    let _ = name;
}

fn deletions(name: &str, bytes: &[u8], step: usize, passwords: &[&[u8]]) {
    for offset in (0..bytes.len()).step_by(step) {
        let mut damaged = bytes.to_vec();
        damaged.remove(offset);
        for password in passwords {
            if let Ok(document) = Document::open_with_password(damaged.clone(), password) {
                exercise(&document);
            }
        }
    }
    let _ = name;
}

#[test]
fn every_fixture_opens_cleanly() {
    for fixture in FIXTURES {
        for password in fixture.passwords {
            Document::open_with_password(fixture.bytes, password)
                .unwrap_or_else(|error| panic!("{}: {error}", fixture.name));
        }
    }
    let written = written_bytes();
    Document::open(written).expect("written file opens");
}

#[test]
fn every_truncation_is_handled() {
    for fixture in FIXTURES {
        truncations(fixture.name, fixture.bytes, fixture.passwords);
    }
    truncations("written.pdf", &written_bytes(), &[b""]);
}

#[test]
fn every_sampled_mutation_is_handled() {
    for fixture in FIXTURES {
        mutations(
            fixture.name,
            fixture.bytes,
            fixture.mutation_step,
            fixture.replacements,
            fixture.passwords,
        );
    }
    mutations(
        "written.pdf",
        &written_bytes(),
        7,
        &[0x00, 0xFF, b'X'],
        &[b""],
    );
}

#[test]
fn deleting_a_byte_is_handled() {
    for fixture in FIXTURES {
        deletions(
            fixture.name,
            fixture.bytes,
            fixture.mutation_step * 3,
            fixture.passwords,
        );
    }
    deletions("written.pdf", &written_bytes(), 23, &[b""]);
}

#[test]
fn an_error_always_has_a_message() {
    // A caller must be able to log what went wrong, so no error may be empty.
    for fixture in FIXTURES {
        for end in (0..fixture.bytes.len()).step_by(7) {
            if let Err(error) = Document::open(&fixture.bytes[..end]) {
                assert!(
                    !error.to_string().is_empty(),
                    "{} truncated at {end} produced a silent error",
                    fixture.name
                );
                assert!(!format!("{error:?}").is_empty());
            }
        }
    }
}

/// A small, hand-built document with one page and a classic cross-reference
/// table, used to damage the cross-reference in controlled ways.
fn simple_pdf() -> Vec<u8> {
    let mut out = b"%PDF-1.4\n".to_vec();
    let mut offsets = Vec::new();
    for body in [
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] >>",
    ] {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n{body}\nendobj\n", offsets.len()).as_bytes());
    }
    let xref = out.len();
    out.extend_from_slice(b"xref\n0 4\n0000000000 65535 f \n");
    for offset in &offsets {
        out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(b"trailer\n<< /Size 4 /Root 1 0 R >>\n");
    out.extend_from_slice(format!("startxref\n{xref}\n%%EOF\n").as_bytes());
    out
}

/// Objective 5: a damaged `startxref` is recovered by scanning, not refused.
///
/// The objects are intact, so the cross-reference is rebuilt from the bytes and
/// the document opens, reported through [`Document::repaired`].
#[test]
fn a_damaged_startxref_is_recovered_by_scanning() {
    let mut damaged = simple_pdf();
    let at = damaged
        .windows(9)
        .rposition(|window| window == b"startxref")
        .expect("startxref");
    damaged[at..at + 9].copy_from_slice(b"startxrxf");
    let document = Document::open(damaged).expect("recovered by scanning");
    assert!(document.repaired(), "a damaged startxref is recovered");
    assert_eq!(document.pages().expect("pages").len(), 1);
}

/// A missing `startxref` entirely is recovered the same way.
#[test]
fn a_missing_startxref_is_recovered_by_scanning() {
    let mut damaged = simple_pdf();
    let at = damaged
        .windows(9)
        .rposition(|window| window == b"startxref")
        .expect("startxref");
    damaged.drain(at..);
    let document = Document::open(damaged).expect("recovered by scanning");
    assert!(document.repaired(), "a missing startxref is recovered");
    assert_eq!(document.pages().expect("pages").len(), 1);
}

/// A missing `%%EOF` is not fatal: the `startxref` that is present still names
/// a readable section, so the file opens through the normal path.
#[test]
fn a_missing_eof_is_tolerated() {
    let mut damaged = simple_pdf();
    let at = damaged
        .windows(5)
        .rposition(|window| window == b"%%EOF")
        .expect("%%EOF");
    damaged.drain(at..);
    let document = Document::open(damaged).expect("opened without %%EOF");
    assert_eq!(document.pages().expect("pages").len(), 1);
}

/// A page-tree cycle is skipped rather than refused: the pages reachable
/// through the rest of the tree are still readable.
#[test]
fn a_page_tree_cycle_is_skipped_not_refused() {
    // root -> [4, 3]; 4 -> [2] (back to root). Object 3 is a real page,
    // reachable as a sibling of the cyclic node 4.
    let mut out = b"%PDF-1.4\n".to_vec();
    let mut offsets = Vec::new();
    for body in [
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [4 0 R 3 0 R] /Count 2 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] >>",
        "<< /Type /Pages /Kids [2 0 R] /Count 1 >>",
    ] {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n{body}\nendobj\n", offsets.len()).as_bytes());
    }
    let xref = out.len();
    out.extend_from_slice(b"xref\n0 5\n0000000000 65535 f \n");
    for offset in &offsets {
        out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(b"trailer\n<< /Size 5 /Root 1 0 R >>\n");
    out.extend_from_slice(format!("startxref\n{xref}\n%%EOF\n").as_bytes());
    let document = Document::open(out).expect("cycle is skipped, not refused");
    assert_eq!(
        document.pages().expect("pages").len(),
        1,
        "the reachable sibling page survives the cycle"
    );
}

/// A file with no cross-reference at all is recovered from its plain objects.
#[test]
fn a_file_without_a_cross_reference_is_rebuilt() {
    // Only the objects and a trailer, no xref table and no startxref.
    let mut out = b"%PDF-1.4\n".to_vec();
    for (index, body) in [
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] >>",
    ]
    .iter()
    .enumerate()
    {
        out.extend_from_slice(format!("{} 0 obj\n{body}\nendobj\n", index + 1).as_bytes());
    }
    out.extend_from_slice(b"trailer\n<< /Root 1 0 R >>\n");
    let document = Document::open(out).expect("rebuilt from plain objects");
    assert!(
        document.repaired(),
        "a file without a cross-reference is rebuilt"
    );
    assert_eq!(document.pages().expect("pages").len(), 1);
}
