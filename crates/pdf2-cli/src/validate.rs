//! The structural checks behind `check --strict` (docs/plans/validation.md):
//! seven facts about the file's structure, each reported as a named finding
//! carrying the clause it tested.
//!
//! Every check is a fact, not a heuristic, and every check is bounded: the
//! object walks stop at the document's object limit, the `/Prev` chain at the
//! same 128-section ceiling the library applies when it opens a file, and the
//! page tree at the document's own page limit. The mode never repairs
//! anything (ADR 0006 keeps the only write path); it reports.

use pdf2::{Dictionary, Document, Object, ObjectId};

/// One structural violation: the check's name, the clause it tested, and what
/// was found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    /// The check that produced it: one of `xref`, `size`, `prev`, `length`,
    /// `page-tree`, `objstm`, `encrypt`.
    pub check: &'static str,
    /// The clause the check tested, e.g. `"7.5.4"` (§7.5 of ISO 32000-2).
    pub clause: &'static str,
    /// What was found, without a clause or an opinion.
    pub detail: String,
}

impl Finding {
    fn new(check: &'static str, clause: &'static str, detail: impl Into<String>) -> Self {
        Self {
            check,
            clause,
            detail: detail.into(),
        }
    }
}

/// Run every structural check against an opened document.
///
/// The checks are independent: each one that fails adds its findings and the
/// rest still run, so one report names every defect rather than the first.
/// The document must already be open — a file that does not open is exit code
/// 2, never a finding.
pub fn validate(document: &Document) -> Vec<Finding> {
    let mut findings = Vec::new();
    findings.extend(xref_coherence(document));
    findings.extend(size_coherence(document));
    findings.extend(prev_chain(document));
    findings.extend(stream_extents(document));
    findings.extend(page_tree(document));
    findings.extend(object_streams(document));
    findings.extend(encryption_dictionary(document));
    findings
}

// ---------------------------------------------------------------------------
// xref: every in-use entry resolves to an object whose header matches (§7.5.4)
// ---------------------------------------------------------------------------

/// Walk every live object number and check its entry against the bytes at the
/// offset the cross-reference names: the `n g obj` header must carry the entry's
/// number and generation (§7.5.4). The check reads the header itself rather
/// than fetching the object, so a file whose page tree is intact still reports
/// an entry that points one byte off instead of failing the whole walk.
fn xref_coherence(document: &Document) -> Vec<Finding> {
    let mut findings = Vec::new();
    let data = document.base_bytes();
    for (number, entry) in document.xref() {
        let pdf2::XrefEntry::InUse { offset, generation } = entry else {
            continue;
        };
        if *number < 1 {
            continue;
        }
        let Some(slice) = data.get(*offset..) else {
            findings.push(Finding::new(
                "xref",
                "7.5.4",
                format!(
                    "object {number}'s cross-reference offset {offset} is past the end of the file"
                ),
            ));
            continue;
        };
        match header_at(slice) {
            Ok((found_number, found_generation))
                if found_number == *number && found_generation == *generation => {}
            Ok((found_number, found_generation)) => findings.push(Finding::new(
                "xref",
                "7.5.4",
                format!(
                    "object {number}'s entry names generation {generation} at offset {offset}, \
                     but the bytes there read {found_number} {found_generation} obj"
                ),
            )),
            Err(_) => findings.push(Finding::new(
                "xref",
                "7.5.4",
                format!(
                    "object {number}'s cross-reference offset {offset} does not hold an object header"
                ),
            )),
        }
    }
    findings
}

/// The `n g obj` header at the start of `slice`, as `(number, generation)`.
fn header_at(slice: &[u8]) -> Result<(u32, u16), ()> {
    let mut lexer = pdf2::Lexer::new(slice);
    let number = match lexer.next_token() {
        Ok(pdf2::Token::Integer(value)) if value >= 1 => u32::try_from(value).map_err(|_| ())?,
        _ => return Err(()),
    };
    let generation = match lexer.next_token() {
        Ok(pdf2::Token::Integer(value)) if value >= 0 => u16::try_from(value).map_err(|_| ())?,
        _ => return Err(()),
    };
    match lexer.next_token() {
        Ok(pdf2::Token::Keyword(keyword)) if keyword == b"obj" => Ok((number, generation)),
        _ => Err(()),
    }
}

/// Every object number the cross-reference holds as in use or compressed.
fn live_numbers(document: &Document) -> Vec<u32> {
    let ceiling = document.object_limit().min(u32::MAX as usize);
    let mut numbers: Vec<u32> = document
        .xref()
        .iter()
        .filter(|(number, entry)| {
            **number >= 1
                && usize::try_from(**number).is_ok_and(|number| number <= ceiling)
                && matches!(
                    entry,
                    pdf2::XrefEntry::InUse { .. } | pdf2::XrefEntry::Compressed { .. }
                )
        })
        .map(|(number, _)| *number)
        .collect();
    numbers.sort_unstable();
    numbers
}

// ---------------------------------------------------------------------------
// size: /Size covers every object number (§7.5.5)
// ---------------------------------------------------------------------------

/// `/Size` must be one past the highest object number the cross-reference
/// holds: an entry at or above it means the table and the trailer disagree
/// about how many objects the file has (§7.5.5).
fn size_coherence(document: &Document) -> Vec<Finding> {
    let mut findings = Vec::new();
    let Some(size) = document
        .trailer()
        .get(b"Size")
        .and_then(Object::as_integer)
        .filter(|size| *size > 0)
    else {
        findings.push(Finding::new(
            "size",
            "7.5.5",
            "the trailer has no positive /Size",
        ));
        return findings;
    };
    let highest = document
        .xref()
        .keys()
        .filter(|number| **number >= 1)
        .max()
        .copied()
        .unwrap_or(0);
    if highest >= u32::try_from(size).unwrap_or(u32::MAX) {
        findings.push(Finding::new(
            "size",
            "7.5.5",
            format!(
                "/Size is {size} but object {highest} exists; /Size must exceed every object number"
            ),
        ));
    }
    findings
}

// ---------------------------------------------------------------------------
// prev: the /Prev chain terminates and never loops (§7.5.5)
// ---------------------------------------------------------------------------

/// The same ceiling the library applies when it opens a file: a `/Prev` chain
/// that loops or runs forever is a finding, never a hang.
const MAX_XREF_SECTIONS: usize = 128;

/// Walk the `/Prev` chain from the newest section over the file's bytes. The
/// document keeps only the merged result of the chain, so the chain itself is
/// re-read here: a `/Prev` that points at itself, past the end of the file, or
/// at something that is not an xref section is exactly what this check names.
fn prev_chain(document: &Document) -> Vec<Finding> {
    let data = document.base_bytes();
    let mut findings = Vec::new();
    let Ok(mut offset) = startxref_offset(data) else {
        // The file does not open; exit code 2 owns that, not a finding.
        return findings;
    };
    let mut visited = std::collections::BTreeSet::new();
    for _ in 0..MAX_XREF_SECTIONS {
        if !visited.insert(offset) {
            findings.push(Finding::new(
                "prev",
                "7.5.5",
                format!("the /Prev chain loops back to offset {offset}"),
            ));
            return findings;
        }
        // The library repairs a `startxref` that points inside the table
        // (§7.5.4 NOTE: writers get this wrong in ordinary ways), so the chain
        // walk applies the same repair before calling the section unreadable.
        let Some(section) = section_dictionary(data, offset).or_else(|| {
            let before = &data[..offset.min(data.len())];
            let found = before
                .windows(b"\nxref".len())
                .rposition(|window| window == b"\nxref")
                .map(|position| position + 1)?;
            section_dictionary(data, found)
        }) else {
            findings.push(Finding::new(
                "prev",
                "7.5.5",
                format!("the /Prev chain reaches offset {offset}, which holds no xref section"),
            ));
            return findings;
        };
        match section.get(b"Prev") {
            None => return findings,
            Some(Object::Integer(previous)) if *previous >= 0 => {
                offset = *previous as usize;
                if offset >= data.len() {
                    findings.push(Finding::new(
                        "prev",
                        "7.5.5",
                        format!("/Prev is {previous}, past the end of the file"),
                    ));
                    return findings;
                }
            }
            Some(_) => {
                findings.push(Finding::new(
                    "prev",
                    "7.5.5",
                    "a trailer's /Prev is not an integer",
                ));
                return findings;
            }
        }
    }
    findings.push(Finding::new(
        "prev",
        "7.5.5",
        format!("the /Prev chain runs past {MAX_XREF_SECTIONS} sections"),
    ));
    findings
}

/// The offset the last `startxref` names, re-read from the bytes.
fn startxref_offset(data: &[u8]) -> Result<usize, ()> {
    let at = data
        .windows(b"startxref".len())
        .rposition(|window| window == b"startxref")
        .ok_or(())?;
    let rest = &data[at + b"startxref".len()..];
    let digits_start = rest
        .iter()
        .position(|byte| byte.is_ascii_digit())
        .ok_or(())?;
    let digits_end = digits_start
        + rest[digits_start..]
            .iter()
            .position(|byte| !byte.is_ascii_digit())
            .unwrap_or(rest.len() - digits_start);
    let text = core::str::from_utf8(&rest[digits_start..digits_end]).map_err(|_| ())?;
    text.parse().map_err(|_| ())
}

/// The dictionary of the xref section at `offset`, just far enough to read
/// `/Prev`: a classic table's trailer, or a cross-reference stream's own
/// dictionary. Bounded — the classic walk stops at the first `trailer` keyword
/// or at 4096 tokens.
fn section_dictionary(data: &[u8], offset: usize) -> Option<Dictionary> {
    let slice = data.get(offset..)?;
    let mut lexer = pdf2::Lexer::new(slice);
    let first = lexer.peek().ok()?.clone();
    match first {
        pdf2::Token::Keyword(keyword) if keyword == b"xref" => {
            let _ = lexer.next_token().ok()?;
            for _ in 0..4096 {
                let token = lexer.peek().ok()?.clone();
                match token {
                    pdf2::Token::Keyword(keyword) if keyword == b"trailer" => {
                        let _ = lexer.next_token().ok()?;
                        // The dictionary follows the keyword; a fresh parser
                        // reads exactly one object from there.
                        let rest = &slice[lexer.raw_position()..];
                        let object = pdf2::Parser::new(rest).parse_object().ok()?;
                        return Some(object.as_dict()?.clone());
                    }
                    // A malformed table: the chain check cannot read it.
                    pdf2::Token::Eof => return None,
                    _ => {
                        let _ = lexer.next_token().ok()?;
                        continue;
                    }
                }
            }
            None
        }
        // A cross-reference stream: its dictionary is the section. A `Parser`
        // stops after one object; the free function would demand the whole
        // slice, and the section is followed by the rest of the file.
        pdf2::Token::Integer(_) => {
            let indirect = pdf2::Parser::new(slice).parse_indirect_object().ok()?;
            Some(indirect.object.as_stream()?.dict().clone())
        }
        _ => None,
    }
}

// ---------------------------------------------------------------------------
// length: each stream's /Length reaches its endstream (§7.3.8)
// ---------------------------------------------------------------------------

/// Every stream the object table holds is measured against the file on disk:
/// the payload the dictionary declares (`/Length`, direct or through its
/// reference) must begin at the offset the parser recorded and run to an
/// `endstream` marker (§7.3.8.1). A direct `/Length` that lies is refused by
/// the parser itself, so the fact this check names for it is the one the
/// functional mode already reports; what the check adds is the measurement
/// for the streams that did parse — where the recorded offset and the
/// dictionary must agree with the bytes around them.
fn stream_extents(document: &Document) -> Vec<Finding> {
    let mut findings = Vec::new();
    let data = document.base_bytes();
    for number in live_numbers(document) {
        let id = ObjectId::new(number, 0);
        let Ok(object) = document.get_object(id) else {
            continue; // the xref check owns the failure
        };
        let Some(stream) = object.as_stream() else {
            continue;
        };
        // The offset lives in the document's side table, not on the stream: a
        // stream read from an object stream has no file-absolute payload, and
        // the check skips it rather than measuring against decoded data.
        let Some(offset) = document.stream_payload_offset(number) else {
            continue;
        };
        let declared = match stream.dict().get(b"Length") {
            Some(Object::Integer(value)) if *value >= 0 => *value as usize,
            Some(Object::Reference(reference)) => match document.get_object(*reference) {
                Ok(Object::Integer(value)) if value >= 0 => value as usize,
                _ => {
                    findings.push(Finding::new(
                        "length",
                        "7.3.8",
                        format!(
                            "object {number} stream's /Length is not an integer or a reference to one"
                        ),
                    ));
                    continue;
                }
            },
            _ => {
                findings.push(Finding::new(
                    "length",
                    "7.3.8",
                    format!("object {number} stream has no /Length"),
                ));
                continue;
            }
        };
        let Some(payload) = data.get(offset..) else {
            findings.push(Finding::new(
                "length",
                "7.3.8",
                format!("object {number} stream's payload offset is past the end of the file"),
            ));
            continue;
        };
        if payload.len() < declared {
            findings.push(Finding::new(
                "length",
                "7.3.8",
                format!(
                    "object {number} stream declares /Length {declared} but only {} bytes remain in the file",
                    payload.len()
                ),
            ));
            continue;
        }
        // The payload must be followed by an optional end-of-line and then
        // `endstream` (§7.3.8.1).
        let after = offset + declared;
        let Some(rest) = data.get(after..) else {
            findings.push(Finding::new(
                "length",
                "7.3.8",
                format!(
                    "object {number} stream's /Length {declared} runs past the end of the file"
                ),
            ));
            continue;
        };
        // One end-of-line may precede `endstream`: CR, LF or CRLF (§7.3.8.1).
        let mut skip = 0;
        if rest.first() == Some(&b'\r') {
            skip = 1 + usize::from(rest.get(1) == Some(&b'\n'));
        } else if rest.first() == Some(&b'\n') {
            skip = 1;
        }
        if !rest[skip..].starts_with(b"endstream") {
            findings.push(Finding::new(
                "length",
                "7.3.8",
                format!("object {number} stream's /Length {declared} does not end at endstream"),
            ));
        }
    }
    findings
}

// ---------------------------------------------------------------------------
// page-tree: the walk reaches every leaf once and /Count agrees (§7.7.3)
// ---------------------------------------------------------------------------

/// The tree is walked by the document itself, which already enforces the rules
/// that matter: a cycle, a node that is neither `/Kids` nor `/Type /Page`, and
/// a tree past the page limit all fail the walk rather than hang it. What the
/// check adds is the fact the walker deliberately does not enforce: every page
/// must carry an effective `/MediaBox` (§7.7.3.2), and the leaf count must
/// agree with what the tree declares (§7.7.3.2 says `/Count` is a hint).
fn page_tree(document: &Document) -> Vec<Finding> {
    let mut findings = Vec::new();
    let pages = match document.pages() {
        Ok(pages) => pages,
        Err(_) => return findings, // the walk's own error is a functional failure
    };
    for (index, page) in pages.iter().enumerate() {
        if page.media_box.is_none() {
            findings.push(Finding::new(
                "page-tree",
                "7.7.3",
                format!("page {} has no effective /MediaBox", index + 1),
            ));
        }
    }
    if let (Ok(declared), Ok(counted)) = (document.declared_page_count(), document.page_count())
        && declared != counted as i64
    {
        findings.push(Finding::new(
            "page-tree",
            "7.7.3",
            format!("the page tree declares /Count {declared} but holds {counted} page(s)"),
        ));
    }
    findings
}

// ---------------------------------------------------------------------------
// objstm: /N and /First agree with what the stream holds (§7.6)
// ---------------------------------------------------------------------------

/// An `/ObjStm` must hold exactly `/N` objects: the header pairs number them,
/// and a count above what the stream carries means the cross-reference entries
/// that point into it cannot all resolve (§7.6 is the encryption clause; the
/// object-stream rules live in §7.5.8, which this check's clause cites as the
/// file-structure clause the plan names).
fn object_streams(document: &Document) -> Vec<Finding> {
    let mut findings = Vec::new();
    for number in live_numbers(document) {
        let id = ObjectId::new(number, 0);
        let Ok(object) = document.get_object(id) else {
            continue; // the xref check owns the failure
        };
        let Some(stream) = object.as_stream() else {
            continue;
        };
        let dict = stream.dict();
        if !matches!(dict.get(b"Type"), Some(Object::Name(name)) if name == b"ObjStm") {
            continue;
        }
        let count = match dict.get(b"N").and_then(Object::as_integer) {
            Some(count) if count >= 0 => count as usize,
            _ => {
                findings.push(Finding::new(
                    "objstm",
                    "7.6",
                    format!("object {number} /ObjStm has no non-negative /N"),
                ));
                continue;
            }
        };
        let data = match document.stream_data(id) {
            Ok(data) => data,
            Err(_) => continue, // the functional mode owns an unreadable stream
        };
        let held = count_header_pairs(&data);
        if held != count {
            findings.push(Finding::new(
                "objstm",
                "7.6",
                format!(
                    "object {number} /ObjStm declares /N {count} but its header holds {held} object pairs"
                ),
            ));
        }
    }
    findings
}

/// Count the `(object number, offset)` pairs an object stream's decoded data
/// begins with: the header runs to the first token that is not an integer, and
/// each pair is two integers.
fn count_header_pairs(data: &[u8]) -> usize {
    let mut pairs = 0;
    let mut numbers = 0;
    let mut lexer = pdf2::Lexer::new(data);
    // The loop leaves four ways — a peek error, end of file, a non-integer
    // token, or a failed advance — so it is not a plain `while let`.
    #[allow(clippy::while_let_loop)]
    loop {
        let token = match lexer.peek() {
            Ok(token) => token.clone(),
            Err(_) => break,
        };
        match token {
            pdf2::Token::Integer(_) => {
                numbers += 1;
                if numbers == 2 {
                    pairs += 1;
                    numbers = 0;
                }
            }
            pdf2::Token::Eof => break,
            _ => break,
        }
        if lexer.next_token().is_err() {
            break;
        }
    }
    pairs
}

// ---------------------------------------------------------------------------
// encrypt: the handler resolves and /ID is present when the revision needs it
// ---------------------------------------------------------------------------

/// The encryption dictionary is checked for the two facts that decide whether
/// the file can be read at all: the handler must be one this crate resolves
/// (§7.6.3), and a revision 2–4 file must carry the trailer `/ID` its key is
/// derived from (§7.6.4, Algorithm 2). A dictionary that fails these keeps the
/// document from opening, which is exit code 2; the findings here name what
/// is wrong when the file is still readable around them.
fn encryption_dictionary(document: &Document) -> Vec<Finding> {
    let Some(encrypt) = document.trailer().get(b"Encrypt") else {
        return Vec::new();
    };
    let dict = match encrypt {
        Object::Reference(id) => match document.get_object(*id) {
            Ok(Object::Dictionary(dict)) => dict.clone(),
            _ => {
                return vec![Finding::new(
                    "encrypt",
                    "7.6",
                    "the trailer's /Encrypt is not a dictionary",
                )];
            }
        },
        Object::Dictionary(dict) => dict.clone(),
        _ => {
            return vec![Finding::new(
                "encrypt",
                "7.6",
                "the trailer's /Encrypt is not a reference or a dictionary",
            )];
        }
    };
    let mut findings = Vec::new();
    match dict.get(b"Filter") {
        Some(Object::Name(name)) if name == b"Standard" => {}
        _ => findings.push(Finding::new(
            "encrypt",
            "7.6",
            "the encryption handler is not /Standard, which this crate resolves",
        )),
    }
    let revision = dict.get(b"R").and_then(Object::as_integer).unwrap_or(-1);
    if matches!(revision, 2..=4) {
        let has_id = document
            .trailer()
            .get(b"ID")
            .and_then(|value| match value {
                Object::Array(items) => items.first(),
                _ => None,
            })
            .and_then(Object::as_string)
            .is_some();
        if !has_id {
            findings.push(Finding::new(
                "encrypt",
                "7.6",
                format!(
                    "revision {revision} derives its key from the trailer /ID, which the trailer has none of"
                ),
            ));
        }
    }
    findings
}

// ---------------------------------------------------------------------------
// PDF/A-2b profile conformance (ISO 19005-2), the clauses a reader can check
// from the object model alone. This is the first increment of the `pdfa` module
// docs/plans/validation.md scopes; the font-embedding, colour-space and
// full-metadata clauses, and the veraPDF corpus agreement, are later rounds.
// ---------------------------------------------------------------------------

/// One PDF/A part's identity for the clauses shared across ISO 19005 parts.
#[derive(Clone, Copy)]
struct PdfaProfile {
    /// The profile name used in messages and by `--profile`.
    label: &'static str,
    /// The `pdfaid:part` value the XMP packet must declare.
    part: &'static [u8],
    /// The highest `%PDF-1.n` minor version the part accepts.
    max_minor: u8,
}

const PDFA_1B: PdfaProfile = PdfaProfile {
    label: "PDF/A-1b",
    part: b"1",
    max_minor: 4,
};
const PDFA_2B: PdfaProfile = PdfaProfile {
    label: "PDF/A-2b",
    part: b"2",
    max_minor: 7,
};
const PDFA_3B: PdfaProfile = PdfaProfile {
    label: "PDF/A-3b",
    part: b"3",
    max_minor: 7,
};

/// The clauses shared by PDF/A-1b, PDF/A-2b and PDF/A-3b that the object model
/// alone decides: the header version, encryption, the trailer `/ID`, the
/// output intent, the XMP identification and embedded fonts. PDF/A-4 has its
/// own version and trailer rules (`pdfa4`).
fn pdfa_profile(document: &Document, profile: PdfaProfile) -> Vec<Finding> {
    let mut findings = Vec::new();
    findings.extend(pdfa_version(document, profile));
    findings.extend(pdfa_encryption(document, profile));
    findings.extend(pdfa2b_trailer_id(document));
    findings.extend(pdfa2b_output_intent(document));
    findings.extend(pdfa_identification(document, profile));
    findings.extend(pdfa2b_fonts_embedded(document));
    findings.extend(pdfa2b_no_postscript_xobject(document));
    findings
}

/// Check a document against the structural clauses of PDF/A-2b (ISO 19005-2)
/// that the object model alone decides: the file version, the output intent, and
/// the XMP identification metadata. Each failure is a named finding carrying the
/// clause it tested, the same shape `--strict` uses.
///
/// This is not the whole of PDF/A-2b — font embedding (§6.2.2), colour spaces
/// (§6.2.3) and the full metadata schema need the XMP model and the corpus
/// agreement that follow — but it is the part a reader can verify today, and a
/// file that fails one of these is not PDF/A-2b regardless of the rest.
pub fn pdfa2b(document: &Document) -> Vec<Finding> {
    pdfa_profile(document, PDFA_2B)
}

/// PDF/A-1b (ISO 19005-1) through the shared object-model clauses: a
/// `%PDF-1.0`–`1.4` header, no encryption, a trailer `/ID`, an output intent,
/// XMP identification as part 1 conformance b, embedded fonts and no PostScript
/// XObjects. The PDF/A-1-specific graphics restrictions are recorded in
/// `docs/plans/validation.md` as a later round; this is the profile table and
/// the clauses a reader can decide today.
pub fn pdfa1b(document: &Document) -> Vec<Finding> {
    pdfa_profile(document, PDFA_1B)
}

/// PDF/A-3b (ISO 19005-3) through the shared object-model clauses, allowing
/// PDF 1.7 headers and identifying the packet as part 3 conformance b. The
/// embedded-file allowance is what distinguishes PDF/A-3 from PDF/A-2; the
/// shared checks do not forbid attachments.
pub fn pdfa3b(document: &Document) -> Vec<Finding> {
    pdfa_profile(document, PDFA_3B)
}

/// §6.1.3 rule 6.1.3-1: the file trailer dictionary shall contain the `/ID`
/// keyword whose value is a non-empty array of file identifiers (ISO 32000-1
/// §14.4). The identifiers let a file be matched to references to it; PDF/A
/// requires one, so a missing `/ID`, an empty array, or an array whose entries
/// are empty strings is a finding (the veraPDF corpus case `6-1-3-t01-fail-b`
/// is `/ID [<><>]` — two empty identifiers).
fn pdfa2b_trailer_id(document: &Document) -> Vec<Finding> {
    // Shared by PDF/A-1b, 2b and 3b; the clause number is 6.1.3 in all three.
    // (The `pdfa-` finding prefix is part of the CLI's stable finding shape.)
    let trailer = document.trailer();
    let has_nonempty_id = match trailer.get(b"ID") {
        Some(Object::Array(ids)) => ids.iter().any(|id| match id {
            Object::String(text) => !text.as_bytes().is_empty(),
            _ => false,
        }),
        _ => false,
    };
    if has_nonempty_id {
        return Vec::new();
    }
    vec![Finding::new(
        "pdfa-trailer-id",
        "6.1.3",
        "the trailer has no non-empty /ID file identifier; PDF/A requires one",
    )]
}

/// §6.1.3: the file shall not contain a PostScript XObject (`/Subtype /PS`).
/// A PostScript XObject runs arbitrary PostScript on the viewer, which no
/// preservation guarantee can allow, so PDF/A forbids it outright. The check
/// walks each page's `/Resources` `/XObject` dictionary.
fn pdfa2b_no_postscript_xobject(document: &Document) -> Vec<Finding> {
    let Ok(pages) = document.pages() else {
        return Vec::new();
    };
    let mut findings = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    for (index, page) in pages.iter().enumerate() {
        let Some(resources) = &page.resources else {
            continue;
        };
        let Some(Object::Dictionary(xobjects)) = resources.get(b"XObject") else {
            continue;
        };
        for (name, xobject) in xobjects.iter() {
            if !seen.insert((index, name.to_vec())) {
                continue;
            }
            let resolved = match xobject {
                Object::Reference(id) => document.get_object(*id).ok(),
                other => Some(other.clone()),
            };
            let Some(Object::Stream(stream)) = resolved else {
                continue;
            };
            if stream.dict().get(b"Subtype").and_then(Object::as_name) == Some(b"PS") {
                let name = String::from_utf8_lossy(name);
                findings.push(Finding::new(
                    "pdfa-postscript-xobject",
                    "6.1.3",
                    format!("page {index} has a PostScript XObject `/{name}` (/Subtype /PS), which PDF/A forbids"),
                ));
            }
        }
    }
    findings
}

/// §6.1.2: the file shall not be encrypted. An encrypted PDF/A document cannot
/// be validated the same way on every reader and defeats the preservation
/// guarantee, so PDF/A forbids encryption outright.
fn pdfa_encryption(document: &Document, profile: PdfaProfile) -> Vec<Finding> {
    if document.is_encrypted() {
        return vec![Finding::new(
            "pdfa-encrypted",
            "\u{b6} 6.1.2",
            format!(
                "the document is encrypted; {} forbids encryption",
                profile.label
            ),
        )];
    }
    Vec::new()
}

/// §6.2.2: every font used shall be embedded — its descriptor carries a
/// `/FontFile`, `/FontFile2` or `/FontFile3`. A font without one is drawn from a
/// substitute, so the document's appearance is not preserved, which is what
/// PDF/A exists to prevent. The base-14 fonts are the exception the standard
/// allows when no glyph outside their encoded range is used, but a file that
/// declares a font with no embedded program is reported rather than assumed.
fn pdfa2b_fonts_embedded(document: &Document) -> Vec<Finding> {
    let Ok(pages) = document.pages() else {
        return Vec::new();
    };
    let mut findings = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    for page in &pages {
        let Some(resources) = &page.resources else {
            continue;
        };
        let Some(Object::Dictionary(fonts)) = resources.get(b"Font") else {
            continue;
        };
        for (name, font) in fonts.iter() {
            // Report each unembedded font once, by the resource name that names it.
            if !seen.insert(name.to_vec()) {
                continue;
            }
            let resolved = match font {
                Object::Reference(id) => document.get_object(*id).ok(),
                other => Some(other.clone()),
            };
            let Some(Object::Dictionary(font)) = resolved else {
                continue;
            };
            if !font_has_program(document, &font) {
                let name = String::from_utf8_lossy(name);
                findings.push(Finding::new(
                    "pdfa-font",
                    "6.2.2",
                    format!("font `/{name}` has no embedded program (/FontFile, /FontFile2 or /FontFile3)"),
                ));
            }
        }
    }
    findings
}

/// Whether a font dictionary's descriptor carries an embedded font program: a
/// `/FontFile`, `/FontFile2` or `/FontFile3` key that resolves to a real stream.
/// A key naming a missing or null object is a reference to a program that is not
/// there, so the font is not embedded (the veraPDF corpus case
/// `6-2-11-4-1-t01-fail-a` is exactly this: `/FontFile3 19 0 R` where object 19
/// is `null`).
fn font_has_program(document: &Document, font: &Dictionary) -> bool {
    let Some(descriptor) = font.get(b"FontDescriptor") else {
        return false;
    };
    let resolved = match descriptor {
        Object::Reference(id) => document.get_object(*id).ok(),
        other => Some(other.clone()),
    };
    let Some(Object::Dictionary(descriptor)) = resolved else {
        return false;
    };
    let keys: [&[u8]; 3] = [b"FontFile", b"FontFile2", b"FontFile3"];
    keys.iter().any(|key| match descriptor.get(key) {
        Some(Object::Reference(id)) => matches!(document.get_object(*id), Ok(Object::Stream(_))),
        Some(Object::Stream(_)) => true,
        _ => false,
    })
}

/// §6.1.2: the file header version and position. Rule 6.1.2-1 (ISO 19005-2,
/// confirmed by the veraPDF validation profile) requires the header to be
/// `%PDF-1.n` with a single digit `n` between 0 and 7 — so a 1.4 header is a
/// valid PDF/A-2 header, not only 1.7 — and to begin at byte zero. A 2.x header
/// is not PDF/A-2 (which is PDF 1.7), and a header buried in leading bytes is
/// not at byte zero.
fn pdfa_version(document: &Document, profile: PdfaProfile) -> Vec<Finding> {
    let version = document.version();
    // Rule 6.1.2-1: `%PDF-1.n` with n a single digit within the part's range
    // (1b: 0..=4; 2b/3b: 0..=7).
    let minor = version.split_once('.').map(|(_, minor)| minor);
    let valid = matches!(minor, Some(m) if m.len() == 1 && m.bytes().next().is_some_and(|b| b.is_ascii_digit() && b - b'0' <= profile.max_minor))
        && version.starts_with("1.");
    if !valid {
        return vec![Finding::new(
            "pdfa-version",
            "6.1.2",
            format!(
                "{} requires a %PDF-1.n header (n from 0 to {}), but the file header reads {version}",
                profile.label, profile.max_minor
            ),
        )];
    }
    // Rule 6.1.2-1: the header shall begin at byte zero.
    if !document.base_bytes().starts_with(b"%PDF-") {
        return vec![Finding::new(
            "pdfa-version",
            "6.1.2",
            "the %PDF- header does not begin at byte zero; PDF/A requires it at offset 0",
        )];
    }
    // Rule 6.1.2-1: the header line shall be `%PDF-1.n` followed by a single EOL
    // marker — no trailing whitespace between the version and the EOL (the
    // veraPDF corpus case 6-1-2-t01-fail-e is `%PDF-1.7   \n`).
    if !header_line_is_clean(document.base_bytes(), profile.max_minor) {
        return vec![Finding::new(
            "pdfa-version",
            "6.1.2",
            "the %PDF-1.n header line carries trailing whitespace before its EOL marker; PDF/A allows none",
        )];
    }
    // Rule 6.1.2-2: the header EOL marker shall be immediately followed by a %
    // (25h) and at least four bytes each greater than 127 — the binary comment
    // that marks the file as containing 8-bit data.
    if !has_binary_comment(document.base_bytes()) {
        return vec![Finding::new(
            "pdfa-version",
            "6.1.2",
            "the header lacks the binary comment (a % followed by four bytes above 127) PDF/A requires",
        )];
    }
    Vec::new()
}

/// Whether the `%PDF-1.n` header line ends with its version immediately followed
/// by an EOL marker, with no trailing whitespace between them (rule 6.1.2-1).
fn header_line_is_clean(data: &[u8], max_minor: u8) -> bool {
    // After `%PDF-`, the version is `1.n` (three bytes: digit, dot, digit).
    let after = &data[b"%PDF-".len()..];
    // The version digits and dot run to the first EOL; require exactly `1.n`.
    let eol = after
        .iter()
        .position(|b| *b == b'\r' || *b == b'\n')
        .unwrap_or(after.len());
    // `%PDF-1.n` is 8 bytes total; the version part after `%PDF-` is 3 bytes.
    eol == 3
        && after[..3].first() == Some(&b'1')
        && after.get(1) == Some(&b'.')
        && after
            .get(2)
            .is_some_and(|b| b.is_ascii_digit() && b - b'0' <= max_minor)
}

/// Whether the bytes after the `%PDF-1.n` header line carry the binary comment
/// rule 6.1.2-2 requires: an EOL marker, then `%`, then four bytes > 127.
fn has_binary_comment(data: &[u8]) -> bool {
    // Skip the `%PDF-1.n` line and its EOL marker.
    let mut i = b"%PDF-".len();
    // The version digits and dot, up to the EOL.
    while i < data.len() && !matches!(data[i], b'\r' | b'\n') {
        i += 1;
    }
    // Consume one or two EOL bytes.
    if data.get(i) == Some(&b'\r') {
        i += 1;
    }
    if data.get(i) == Some(&b'\n') {
        i += 1;
    }
    // Then `%` followed by four bytes above 127.
    data.get(i) == Some(&b'%')
        && data
            .get(i + 1..i + 5)
            .is_some_and(|bytes| bytes.iter().all(|b| *b > 127))
}

/// §6.1.3 and §6.2.2: the document catalog shall carry an `/OutputIntents` array
/// naming a colour output condition, and each intent shall reference a
/// `/DestOutputProfile`. A PDF/A file without one cannot be interpreted
/// consistently, so its absence is a finding. The catalog key is the plural
/// `/OutputIntents` (ISO 19005-2 Table 3), not the singular.
fn pdfa2b_output_intent(document: &Document) -> Vec<Finding> {
    let Ok(catalog) = document.catalog() else {
        return vec![Finding::new(
            "pdfa-output-intent",
            "6.1.3",
            "the document catalog cannot be read, so its /OutputIntents cannot be checked",
        )];
    };
    let Some(catalog) = catalog.as_dict() else {
        return Vec::new();
    };
    let Some(Object::Array(intents)) = catalog.get(b"OutputIntents") else {
        return vec![Finding::new(
            "pdfa-output-intent",
            "6.1.3",
            "the catalog has no /OutputIntents array; PDF/A requires one",
        )];
    };
    let mut findings = Vec::new();
    for (index, intent) in intents.iter().enumerate() {
        // An entry is usually an indirect reference to the intent dictionary;
        // resolve it before reading its `/DestOutputProfile`.
        let resolved = match intent {
            Object::Reference(id) => document.get_object(*id).ok(),
            other => Some(other.clone()),
        };
        let Some(intent) = resolved.and_then(|object| object.as_dict().cloned()) else {
            findings.push(Finding::new(
                "pdfa-output-intent",
                "6.2.2",
                format!("output intent {index} is not a dictionary"),
            ));
            continue;
        };
        if intent.get(b"DestOutputProfile").is_none() {
            findings.push(Finding::new(
                "pdfa-output-intent",
                "6.2.2",
                format!("output intent {index} has no /DestOutputProfile"),
            ));
        }
    }
    findings
}

/// §6.2: the file shall carry XMP metadata identifying it as PDF/A, with
/// `pdfaid:part` 2 and `pdfaid:conformance` b. The catalog's `/Metadata` stream
/// holds the XMP packet; a PDF/A file without it does not identify itself, and
/// one whose packet does not declare part 2 / conformance b does not identify
/// itself as PDF/A-2b either.
fn pdfa_identification(document: &Document, profile: PdfaProfile) -> Vec<Finding> {
    let Ok(catalog) = document.catalog() else {
        return Vec::new();
    };
    let Some(catalog) = catalog.as_dict() else {
        return Vec::new();
    };
    let Some(Object::Reference(id)) = catalog.get(b"Metadata") else {
        return vec![Finding::new(
            "pdfa-metadata",
            "6.2",
            "the catalog has no /Metadata stream carrying the XMP identification packet",
        )];
    };
    // The packet must declare `pdfaid:part` 2 and `pdfaid:conformance` b. The
    // full XMP schema is a later round; this reads the packet's bytes and checks
    // the two identification markers, which is what tells a PDF/A-2b file from
    // one that merely carries metadata.
    let packet = match document.stream_bytes(*id) {
        Ok(bytes) => bytes,
        Err(_) => {
            return vec![Finding::new(
                "pdfa-metadata",
                "6.2",
                "the catalog's /Metadata stream cannot be read",
            )];
        }
    };
    let mut findings = Vec::new();
    let part = String::from_utf8_lossy(profile.part);
    if !xmp_marker(&packet, b"pdfaid:part", profile.part) {
        findings.push(Finding::new(
            "pdfa-metadata",
            "6.2",
            format!("the XMP packet does not declare `pdfaid:part` {part}"),
        ));
    }
    if !xmp_marker(&packet, b"pdfaid:conformance", b"b")
        && !xmp_marker(&packet, b"pdfaid:conformance", b"B")
    {
        findings.push(Finding::new(
            "pdfa-metadata",
            "6.2",
            "the XMP packet does not declare `pdfaid:conformance` b",
        ));
    }
    findings
}

/// Whether the XMP packet declares `name` to be `value`, in either of the two
/// forms XMP allows: an element `<name>value</name>`, or an attribute
/// `name="value"` (or `name='value'`) on some element. Both carry the same
/// identification; the veraPDF corpus and most writers use the attribute form
/// (`pdfaid:part="2"`), so matching only the element form missed every real
/// file. The value is compared case-insensitively, so a conformance letter may
/// be `b` or `B`.
fn xmp_marker(packet: &[u8], name: &[u8], value: &[u8]) -> bool {
    xmp_element(packet, name, value) || xmp_attribute(packet, name, value)
}

/// The element form: `<name>value</name>`, the body compared case-insensitively.
fn xmp_element(packet: &[u8], name: &[u8], value: &[u8]) -> bool {
    // The open tag is `<name>`; the body runs to the matching `</name>`.
    let mut open: Vec<u8> = Vec::with_capacity(name.len() + 2);
    open.push(b'<');
    open.extend_from_slice(name);
    open.push(b'>');
    let close: Vec<u8> = [b"</", name, b">"].concat();
    let Some(start) = find_subsequence(packet, &open) else {
        return false;
    };
    let body = &packet[start + open.len()..];
    let Some(end) = find_subsequence(body, &close) else {
        return false;
    };
    body[..end].eq_ignore_ascii_case(value)
}

/// The attribute form: `name="value"` or `name='value'`, the value compared
/// case-insensitively. The name must be a whole attribute, not a suffix of a
/// longer one, so `pdfaid:part` does not match `xmpaid:part`.
fn xmp_attribute(packet: &[u8], name: &[u8], value: &[u8]) -> bool {
    let mut cursor = 0;
    while let Some(found) = find_subsequence(&packet[cursor..], name) {
        let start = cursor + found;
        cursor = start + name.len();
        // The name must begin at a token boundary: the byte before it is not
        // part of an identifier (`:`, `-`, `.`, or an alphanumeric).
        let preceded_by_boundary = match start.checked_sub(1) {
            Some(previous) => {
                let byte = packet[previous];
                !byte.is_ascii_alphanumeric() && byte != b':' && byte != b'-' && byte != b'.'
            }
            None => true,
        };
        if !preceded_by_boundary {
            continue;
        }
        // After the name comes optional whitespace, then `=`, then optional
        // whitespace, then a quoted value.
        let mut index = cursor;
        while index < packet.len() && packet[index] == b' ' {
            index += 1;
        }
        if index >= packet.len() || packet[index] != b'=' {
            continue;
        }
        index += 1;
        while index < packet.len() && packet[index] == b' ' {
            index += 1;
        }
        if index >= packet.len() || (packet[index] != b'"' && packet[index] != b'\'') {
            continue;
        }
        let quote = packet[index];
        index += 1;
        let value_start = index;
        while index < packet.len() && packet[index] != quote {
            index += 1;
        }
        if index >= packet.len() {
            continue;
        }
        if packet[value_start..index].eq_ignore_ascii_case(value) {
            return true;
        }
        cursor = index + 1;
    }
    false
}

/// The first occurrence of `needle` in `haystack`, as a byte offset.
fn find_subsequence(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || needle.len() > haystack.len() {
        return None;
    }
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}

// ---------------------------------------------------------------------------
// PDF/A-4 profile conformance (ISO 19005-4), the clauses a reader can check
// from the object model alone. PDF/A-4 is the first part built on PDF 2.0
// (ISO 32000-2), so its file-structure clauses are renumbered against Part 2:
// the header is `%PDF-2.n`, the trailer rules sit under 6.1.3, and the catalog
// carries a `/Version` key. The font-embedding, colour-space and full-metadata
// clauses, and the veraPDF corpus agreement, are later rounds (docs/plans/
// validation.md).
// ---------------------------------------------------------------------------

/// Check a document against the structural clauses of PDF/A-4 (ISO 19005-4)
/// that the object model alone decides: the file version, the trailer's `/ID`
/// and `/Info` rules, the catalog `/Version` key, and the XMP identification
/// metadata. Each failure is a named finding carrying the clause it tested, the
/// same shape `--strict` uses.
///
/// This is not the whole of PDF/A-4 — the content-stream, colour-space and
/// font-embedding clauses and the full metadata schema need work the corpus
/// agreement follows — but it is the part a reader can verify today, and a file
/// that fails one of these is not PDF/A-4 regardless of the rest.
pub fn pdfa4(document: &Document) -> Vec<Finding> {
    let mut findings = Vec::new();
    findings.extend(pdfa4_version(document));
    findings.extend(pdfa4_encryption(document));
    findings.extend(pdfa4_trailer_id(document));
    findings.extend(pdfa4_no_data_after_eof(document));
    findings.extend(pdfa4_info_dictionary(document));
    findings.extend(pdfa4_catalog_version(document));
    findings.extend(pdfa4_identification(document));
    findings
}

/// §6.1.2-1 (ISO 19005-4): the file header shall begin at byte zero and consist
/// of `%PDF-2.n` followed by a single EOL marker, where `n` is a single digit
/// 0–9. A `%PDF-1.n` header is not PDF/A-4 (which is PDF 2.0), and a header
/// buried in leading bytes is not at byte zero. §6.1.2-2 adds the binary
/// comment: the EOL marker is followed by a `%` and four bytes above 127.
fn pdfa4_version(document: &Document) -> Vec<Finding> {
    let version = document.version();
    // Rule 6.1.2-1: `%PDF-2.n` with n a single digit 0..=9.
    let minor = version.split_once('.').map(|(_, minor)| minor);
    let valid = matches!(minor, Some(m) if m.len() == 1 && m.bytes().next().is_some_and(|b| b.is_ascii_digit()))
        && version.starts_with("2.");
    if !valid {
        return vec![Finding::new(
            "pdfa4-version",
            "6.1.2",
            format!(
                "PDF/A-4 requires a %PDF-2.n header (n from 0 to 9), but the file header reads {version}"
            ),
        )];
    }
    // Rule 6.1.2-1: the header shall begin at byte zero.
    if !document.base_bytes().starts_with(b"%PDF-") {
        return vec![Finding::new(
            "pdfa4-version",
            "6.1.2",
            "the %PDF- header does not begin at byte zero; PDF/A requires it at offset 0",
        )];
    }
    // Rule 6.1.2-1: the header line shall be `%PDF-2.n` followed by a single
    // EOL marker — no trailing whitespace between the version and the EOL.
    if !pdfa4_header_line_is_clean(document.base_bytes()) {
        return vec![Finding::new(
            "pdfa4-version",
            "6.1.2",
            "the %PDF-2.n header line carries trailing whitespace before its EOL marker; PDF/A allows none",
        )];
    }
    // Rule 6.1.2-2: the binary comment — a % followed by four bytes above 127.
    if !has_binary_comment(document.base_bytes()) {
        return vec![Finding::new(
            "pdfa4-version",
            "6.1.2",
            "the header lacks the binary comment (a % followed by four bytes above 127) PDF/A requires",
        )];
    }
    Vec::new()
}

/// Whether the `%PDF-2.n` header line ends with its version immediately
/// followed by an EOL marker, with no trailing whitespace between them
/// (rule 6.1.2-1).
fn pdfa4_header_line_is_clean(data: &[u8]) -> bool {
    // After `%PDF-`, the version is `2.n` (three bytes: digit, dot, digit).
    let after = &data[b"%PDF-".len()..];
    let eol = after
        .iter()
        .position(|b| *b == b'\r' || *b == b'\n')
        .unwrap_or(after.len());
    // `%PDF-2.n` is 8 bytes total; the version part after `%PDF-` is 3 bytes.
    eol == 3
        && after.first() == Some(&b'2')
        && after.get(1) == Some(&b'.')
        && after.get(2).is_some_and(|b| b.is_ascii_digit())
}

/// §6.1.3-2 (ISO 19005-4): the `/Encrypt` key shall not be present in the
/// trailer dictionary, which implicitly disallows encryption and
/// password-protected access.
fn pdfa4_encryption(document: &Document) -> Vec<Finding> {
    if document.is_encrypted() {
        return vec![Finding::new(
            "pdfa4-encrypted",
            "6.1.3",
            "the document is encrypted; PDF/A-4 forbids encryption",
        )];
    }
    Vec::new()
}

/// §6.1.3-1 (ISO 19005-4): file identifiers shall be defined by the `/ID` entry
/// in the trailer dictionary — a non-empty array. A missing `/ID`, an empty
/// array, or an array whose entries are empty strings is a finding.
fn pdfa4_trailer_id(document: &Document) -> Vec<Finding> {
    let trailer = document.trailer();
    let has_nonempty_id = match trailer.get(b"ID") {
        Some(Object::Array(ids)) => ids.iter().any(|id| match id {
            Object::String(text) => !text.as_bytes().is_empty(),
            _ => false,
        }),
        _ => false,
    };
    if has_nonempty_id {
        return Vec::new();
    }
    vec![Finding::new(
        "pdfa4-trailer-id",
        "6.1.3",
        "the trailer has no non-empty /ID file identifier array; PDF/A-4 requires one",
    )]
}

/// §6.1.3-3 (ISO 19005-4): no data shall follow the last end-of-file marker
/// (`%%EOF`). Data after it introduces the risk that the document is not
/// processed correctly, so any non-white-space byte after the last `%%EOF` is a
/// finding.
fn pdfa4_no_data_after_eof(document: &Document) -> Vec<Finding> {
    let data = document.base_bytes();
    let Some(eof) = find_last_eof(data) else {
        // No `%%EOF` at all is a structural failure the parser already reports;
        // the profile clause is about data *after* the marker, so a missing one
        // is not double-reported here.
        return Vec::new();
    };
    // The marker itself runs from `eof` to `eof + 5`; only what follows it counts.
    let trailing = &data[eof + b"%%EOF".len()..];
    let has_data = trailing
        .iter()
        .any(|b| !matches!(b, b' ' | b'\t' | b'\r' | b'\n' | b'\x0c'));
    if has_data {
        return vec![Finding::new(
            "pdfa4-after-eof",
            "6.1.3",
            "data follows the last %%EOF marker; PDF/A-4 forbids it",
        )];
    }
    Vec::new()
}

/// The byte offset of the last `%%EOF` in `data`, or `None` when absent.
fn find_last_eof(data: &[u8]) -> Option<usize> {
    data.windows(b"%%EOF".len())
        .rposition(|window| window == b"%%EOF")
}

/// §6.1.3-4 and §6.1.3-5 (ISO 19005-4): the `/Info` key shall not be present in
/// the trailer unless the catalog carries a `/PieceInfo` entry; and if a
/// document information dictionary is present, it shall only contain a
/// `/ModDate` entry. A trailer `/Info` without a catalog `/PieceInfo`, or an
/// `/Info` dictionary carrying any key besides `/ModDate`, is a finding.
fn pdfa4_info_dictionary(document: &Document) -> Vec<Finding> {
    let mut findings = Vec::new();
    let trailer = document.trailer();
    let Some(info) = trailer.get(b"Info") else {
        // No /Info in the trailer: §6.1.3-4 is satisfied (the key is absent).
        return Vec::new();
    };
    // §6.1.3-4: /Info is allowed only when the catalog has /PieceInfo.
    let catalog_has_piece_info = match document.catalog() {
        Ok(catalog) => catalog
            .as_dict()
            .and_then(|dict| dict.get(b"PieceInfo"))
            .is_some(),
        Err(_) => false,
    };
    if !catalog_has_piece_info {
        findings.push(Finding::new(
            "pdfa4-info",
            "6.1.3",
            "the trailer carries /Info but the catalog has no /PieceInfo; PDF/A-4 forbids this",
        ));
    }
    // §6.1.3-5: if present, the information dictionary shall only contain /ModDate.
    let resolved = match info {
        Object::Reference(id) => document.get_object(*id).ok(),
        other => Some(other.clone()),
    };
    if let Some(Object::Dictionary(info)) = resolved {
        for (key, _) in info.iter() {
            if key != b"ModDate" {
                let name = String::from_utf8_lossy(key);
                findings.push(Finding::new(
                    "pdfa4-info",
                    "6.1.3",
                    format!(
                        "the document information dictionary carries `/{name}` besides /ModDate; PDF/A-4 allows only /ModDate"
                    ),
                ));
            }
        }
    }
    findings
}

/// §6.1.12-1 (ISO 19005-4): if the catalog carries a `/Version` key, its value
/// shall match `2.n` where `n` is a single digit 0–9 — exactly three characters.
fn pdfa4_catalog_version(document: &Document) -> Vec<Finding> {
    let Ok(catalog) = document.catalog() else {
        return Vec::new();
    };
    let Some(catalog) = catalog.as_dict() else {
        return Vec::new();
    };
    let Some(Object::String(value)) = catalog.get(b"Version") else {
        // The key is optional; when absent the rule is satisfied.
        return Vec::new();
    };
    let text = value.as_bytes();
    // Exactly three characters: `2`, `.`, and one digit 0–9.
    let valid = text.len() == 3 && text[0] == b'2' && text[1] == b'.' && text[2].is_ascii_digit();
    if !valid {
        return vec![Finding::new(
            "pdfa4-catalog-version",
            "6.1.12",
            format!(
                "the catalog's /Version reads `{}`, but PDF/A-4 requires it to match 2.n (n a single digit 0–9)",
                String::from_utf8_lossy(text)
            ),
        )];
    }
    Vec::new()
}

/// §6.2 (ISO 19005-4): the file shall carry XMP metadata identifying it as
/// PDF/A-4, with `pdfaid:part` 4. The catalog's `/Metadata` stream holds the
/// XMP packet; a PDF/A-4 file without one does not identify itself, and one
/// whose packet does not declare part 4 does not identify itself as PDF/A-4.
fn pdfa4_identification(document: &Document) -> Vec<Finding> {
    let Ok(catalog) = document.catalog() else {
        return Vec::new();
    };
    let Some(catalog) = catalog.as_dict() else {
        return Vec::new();
    };
    let Some(Object::Reference(id)) = catalog.get(b"Metadata") else {
        return vec![Finding::new(
            "pdfa4-metadata",
            "6.2",
            "the catalog has no /Metadata stream carrying the XMP identification packet",
        )];
    };
    let packet = match document.stream_bytes(*id) {
        Ok(bytes) => bytes,
        Err(_) => {
            return vec![Finding::new(
                "pdfa4-metadata",
                "6.2",
                "the catalog's /Metadata stream cannot be read",
            )];
        }
    };
    if xmp_marker(&packet, b"pdfaid:part", b"4") {
        return Vec::new();
    }
    vec![Finding::new(
        "pdfa4-metadata",
        "6.2",
        "the XMP packet does not declare `pdfaid:part` 4",
    )]
}
