//! PDF/A Type 3 glyph-procedure and embedded font-program format clauses.
//!
//! ISO 19005-1 §6.3.6, ISO 19005-2/3 §6.2.11.4.2/§6.2.11.5 and ISO 19005-4
//! §6.2.10.4.2/§6.2.10.5: a Type 3 font carries its glyph procedures in
//! `/CharProcs`, which shall be content streams that do not paint colour or
//! images, and every non-Type 3 font's embedded program shall match its font
//! subtype (Type 1, TrueType or a CIDFontType0/CIDFontType2 descendant).
//!
//! Every walk is bounded by resource depth, a visited-XObject set and a work
//! budget; glyph procedures are scanned under a token cap.

use pdf2::{Dictionary, Document, Object, ObjectId, Parser, Token};
use std::collections::BTreeSet;

use crate::validate::Finding;

const MAX_RESOURCE_DEPTH: usize = 16;
const MAX_RESOURCE_DICTIONARIES: usize = 1024;
const MAX_GLYPH_PROCEDURES: usize = 256;
const MAX_GLYPH_TOKENS: usize = 65_536;
const MAX_DESCENDANTS: usize = 64;

fn resolve(document: &Document, object: &Object) -> Option<Object> {
    match object {
        Object::Reference(id) => document.get_object(*id).ok(),
        other => Some(other.clone()),
    }
}

fn resolve_dict(document: &Document, object: &Object) -> Option<Dictionary> {
    match resolve(document, object)? {
        Object::Dictionary(dict) => Some(dict),
        _ => None,
    }
}

fn resolve_name(document: &Document, object: &Object) -> Option<Vec<u8>> {
    match resolve(document, object)? {
        Object::Name(name) => Some(name),
        _ => None,
    }
}

fn label(part: &[u8]) -> &'static str {
    match part {
        b"1" => "PDF/A-1",
        b"2" => "PDF/A-2",
        b"3" => "PDF/A-3",
        _ => "PDF/A-4",
    }
}

fn type3_clause(part: &[u8]) -> &'static str {
    match part {
        b"1" => "6.3.6",
        b"4" => "6.2.10.5",
        _ => "6.2.11.5",
    }
}

fn program_clause(part: &[u8]) -> &'static str {
    match part {
        b"1" => "6.3.4",
        b"4" => "6.2.10.4.2",
        _ => "6.2.11.4.2",
    }
}

/// Whether a Type 3 glyph procedure operator paints colour or an image.
fn forbidden_glyph_operator(operator: &[u8]) -> bool {
    matches!(
        operator,
        b"g" | b"G"
            | b"rg"
            | b"RG"
            | b"k"
            | b"K"
            | b"cs"
            | b"CS"
            | b"sc"
            | b"SC"
            | b"scn"
            | b"SCN"
            | b"sh"
            | b"BI"
    )
}

/// Check every Type 3 font reached from a page or Form XObject resource.
pub(crate) fn type3_rules(document: &Document, part: &[u8]) -> Vec<Finding> {
    let Ok(pages) = document.pages() else {
        return Vec::new();
    };
    let mut walker = FontWalker {
        document,
        part,
        mode: Mode::Type3,
        findings: Vec::new(),
        seen_fonts: BTreeSet::new(),
        seen_xobjects: BTreeSet::new(),
        budget: MAX_RESOURCE_DICTIONARIES,
    };
    for page in &pages {
        if let Some(resources) = &page.resources {
            walker.resources(resources, 0);
        }
    }
    walker.findings
}

/// Check that every embedded font program matches the font subtype it serves.
pub(crate) fn font_program_rules(document: &Document, part: &[u8]) -> Vec<Finding> {
    let Ok(pages) = document.pages() else {
        return Vec::new();
    };
    let mut walker = FontWalker {
        document,
        part,
        mode: Mode::Program,
        findings: Vec::new(),
        seen_fonts: BTreeSet::new(),
        seen_xobjects: BTreeSet::new(),
        budget: MAX_RESOURCE_DICTIONARIES,
    };
    for page in &pages {
        if let Some(resources) = &page.resources {
            walker.resources(resources, 0);
        }
    }
    walker.findings
}

#[derive(Clone, Copy)]
enum Mode {
    Type3,
    Program,
}

struct FontWalker<'a> {
    document: &'a Document,
    part: &'a [u8],
    mode: Mode,
    findings: Vec<Finding>,
    seen_fonts: BTreeSet<ObjectId>,
    seen_xobjects: BTreeSet<ObjectId>,
    budget: usize,
}

impl FontWalker<'_> {
    fn push(&mut self, check: &'static str, clause: &'static str, detail: String) {
        self.findings.push(Finding {
            check,
            clause,
            detail,
        });
    }

    fn resources(&mut self, resources: &Dictionary, depth: usize) {
        if depth > MAX_RESOURCE_DEPTH || self.budget == 0 {
            return;
        }
        self.budget -= 1;
        if let Some(fonts) = resources.get(b"Font")
            && let Some(fonts) = resolve_dict(self.document, fonts)
        {
            for (name, font) in fonts.iter() {
                if let Object::Reference(id) = font
                    && !self.seen_fonts.insert(*id)
                {
                    continue;
                }
                let Some(font) = resolve_dict(self.document, font) else {
                    continue;
                };
                let name = String::from_utf8_lossy(name);
                self.check_font(&font, &name);
            }
        }
        if let Some(xobjects) = resources.get(b"XObject")
            && let Some(xobjects) = resolve_dict(self.document, xobjects)
        {
            for (_, value) in xobjects.iter() {
                if let Object::Reference(id) = value
                    && !self.seen_xobjects.insert(*id)
                {
                    continue;
                }
                let Some(Object::Stream(stream)) = resolve(self.document, value) else {
                    continue;
                };
                let subtype = stream
                    .dict()
                    .get(b"Subtype")
                    .and_then(|value| resolve_name(self.document, value));
                if subtype.as_deref() != Some(b"Form") {
                    continue;
                }
                if let Some(child) = stream.dict().get(b"Resources")
                    && let Some(child) = resolve_dict(self.document, child)
                {
                    self.resources(&child, depth + 1);
                }
            }
        }
    }

    fn check_font(&mut self, font: &Dictionary, name: &str) {
        let subtype = font
            .get(b"Subtype")
            .and_then(|value| resolve_name(self.document, value));
        match (self.mode, subtype.as_deref()) {
            (Mode::Type3, Some(b"Type3")) => self.check_type3(font, name),
            (Mode::Program, Some(b"Type0")) => self.check_composite(font, name),
            (Mode::Program, Some(b"Type1" | b"MMType1")) => {
                self.check_program(font, name, SimpleKind::Type1);
            }
            (Mode::Program, Some(b"TrueType")) => {
                self.check_program(font, name, SimpleKind::TrueType);
            }
            _ => {}
        }
    }

    fn check_type3(&mut self, font: &Dictionary, name: &str) {
        let clause = type3_clause(self.part);
        let mut missing = Vec::new();
        for (key, what) in [
            (&b"CharProcs"[..], "/CharProcs"),
            (b"FontBBox", "/FontBBox"),
            (b"FontMatrix", "/FontMatrix"),
            (b"Encoding", "/Encoding"),
            (b"FirstChar", "/FirstChar"),
            (b"LastChar", "/LastChar"),
            (b"Widths", "/Widths"),
        ] {
            if !font.contains_key(key) {
                missing.push(what);
            }
        }
        if !missing.is_empty() {
            self.push(
                "pdfa-type3-font",
                clause,
                format!(
                    "Type 3 font `/{name}` lacks required {} entr{}: {}",
                    label(self.part),
                    if missing.len() == 1 { "y" } else { "ies" },
                    missing.join(", ")
                ),
            );
        }
        let Some(char_procs) = font
            .get(b"CharProcs")
            .and_then(|value| resolve_dict(self.document, value))
        else {
            return;
        };
        for (glyph, value) in char_procs.iter().take(MAX_GLYPH_PROCEDURES) {
            let glyph = String::from_utf8_lossy(glyph);
            let Some(Object::Stream(stream)) = resolve(self.document, value) else {
                self.push(
                    "pdfa-type3-font",
                    clause,
                    format!(
                        "Type 3 font `/{name}` glyph `{glyph}` /CharProcs entry is not a stream"
                    ),
                );
                continue;
            };
            let Ok(content) = self.document.decode_stream(&stream) else {
                continue;
            };
            if let Some(operator) = first_forbidden_operator(&content) {
                let operator = String::from_utf8_lossy(&operator);
                self.push(
                    "pdfa-type3-font",
                    clause,
                    format!(
                        "Type 3 font `/{name}` glyph `{glyph}` procedure uses `{operator}`; {} forbids colour and image operators in glyph procedures",
                        label(self.part)
                    ),
                );
            }
        }
    }

    fn check_composite(&mut self, font: &Dictionary, name: &str) {
        let Some(descendants) = font
            .get(b"DescendantFonts")
            .and_then(|value| resolve(self.document, value))
        else {
            return;
        };
        let Object::Array(items) = descendants else {
            return;
        };
        for item in items.iter().take(MAX_DESCENDANTS) {
            let Some(descendant) = resolve_dict(self.document, item) else {
                continue;
            };
            let kind = match descendant
                .get(b"Subtype")
                .and_then(|value| resolve_name(self.document, value))
                .as_deref()
            {
                Some(b"CIDFontType0") => Some(SimpleKind::CidType0),
                Some(b"CIDFontType2") => Some(SimpleKind::CidType2),
                _ => None,
            };
            if let Some(kind) = kind {
                self.check_program(&descendant, name, kind);
            }
        }
    }

    fn check_program(&mut self, font: &Dictionary, name: &str, kind: SimpleKind) {
        let Some(descriptor) = font
            .get(b"FontDescriptor")
            .and_then(|value| resolve_dict(self.document, value))
        else {
            return;
        };
        let clause = program_clause(self.part);
        for (key, info) in [
            (b"FontFile".as_slice(), ProgramKind::Type1),
            (b"FontFile2".as_slice(), ProgramKind::TrueType),
        ] {
            if descriptor.contains_key(key) && !kind.permits(info) {
                self.push(
                    "pdfa-font-program",
                    clause,
                    format!(
                        "font `/{name}` is {} but its descriptor embeds /{}; {} requires the program format to match the font subtype",
                        kind.text(),
                        String::from_utf8_lossy(key),
                        label(self.part)
                    ),
                );
            }
        }
        if let Some(font_file3) = descriptor.get(b"FontFile3")
            && let Some(Object::Stream(stream)) = resolve(self.document, font_file3)
        {
            let subtype = stream
                .dict()
                .get(b"Subtype")
                .and_then(|value| resolve_name(self.document, value));
            let info = match subtype.as_deref() {
                Some(b"Type1C") => Some(ProgramKind::Type1C),
                Some(b"CIDFontType0C") => Some(ProgramKind::CidType0C),
                Some(b"OpenType") => Some(ProgramKind::OpenType),
                _ => None,
            };
            if let Some(info) = info
                && !kind.permits(info)
            {
                self.push(
                    "pdfa-font-program",
                    clause,
                    format!(
                        "font `/{name}` is {} but its /FontFile3 program has /Subtype /{}; {} requires the program format to match the font subtype",
                        kind.text(),
                        String::from_utf8_lossy(&subtype.unwrap_or_default()),
                        label(self.part)
                    ),
                );
            }
        }
    }
}

#[derive(Clone, Copy)]
enum SimpleKind {
    Type1,
    TrueType,
    CidType0,
    CidType2,
}

#[derive(Clone, Copy)]
enum ProgramKind {
    Type1,
    Type1C,
    TrueType,
    CidType0C,
    OpenType,
}

impl SimpleKind {
    fn text(self) -> &'static str {
        match self {
            Self::Type1 => "a Type 1 font",
            Self::TrueType => "a TrueType font",
            Self::CidType0 => "a CIDFontType0 descendant",
            Self::CidType2 => "a CIDFontType2 descendant",
        }
    }

    fn permits(self, program: ProgramKind) -> bool {
        match self {
            Self::Type1 => matches!(
                program,
                ProgramKind::Type1 | ProgramKind::Type1C | ProgramKind::OpenType
            ),
            Self::TrueType => matches!(program, ProgramKind::TrueType | ProgramKind::OpenType),
            Self::CidType0 => matches!(program, ProgramKind::CidType0C | ProgramKind::OpenType),
            Self::CidType2 => matches!(program, ProgramKind::TrueType | ProgramKind::OpenType),
        }
    }
}

/// The first colour or image operator in a Type 3 glyph procedure, if any.
fn first_forbidden_operator(content: &[u8]) -> Option<Vec<u8>> {
    let mut parser = Parser::new(content);
    let mut tokens = 0_usize;
    while tokens < MAX_GLYPH_TOKENS {
        tokens += 1;
        let Ok(token) = parser.next_token() else {
            break;
        };
        match token {
            Token::Eof => break,
            Token::Keyword(keyword) => {
                if forbidden_glyph_operator(&keyword) {
                    return Some(keyword);
                }
                if keyword == b"BI" && !crate::inspect_inline::skip_inline_image(&mut parser) {
                    break;
                }
            }
            _ => {}
        }
    }
    None
}
