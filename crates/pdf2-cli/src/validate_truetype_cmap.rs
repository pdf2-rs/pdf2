//! PDF/A embedded TrueType `cmap` table clause.
//!
//! ISO 19005-1 §6.3.4, ISO 19005-2/3 §6.2.11.4.2 and ISO 19005-4
//! §6.2.10.4.2: an embedded TrueType font program (`/FontFile2`, or
//! `/FontFile2` on a `CIDFontType2` descendant) shall carry a `cmap` table so
//! the codes the PDF maps to glyphs can actually be resolved. The check reads
//! the sfnt table directory directly; a program whose bytes are not an sfnt
//! (the format-mismatch rule reports those) and a program that cannot be
//! decoded are skipped rather than guessed at.

use pdf2::{Dictionary, Document, Object, ObjectId};
use std::collections::BTreeSet;

use crate::validate::Finding;

const MAX_RESOURCE_DEPTH: usize = 16;
const MAX_RESOURCE_DICTIONARIES: usize = 1024;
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

fn clause(part: &[u8]) -> &'static str {
    match part {
        b"1" => "6.3.4",
        b"4" => "6.2.10.4.2",
        _ => "6.2.11.4.2",
    }
}

/// The table tags in an sfnt program's table directory, or `None` when the
/// bytes are too short, not an sfnt version, or the directory is truncated.
fn sfnt_tables(bytes: &[u8]) -> Option<Vec<[u8; 4]>> {
    if bytes.len() < 12 {
        return None;
    }
    let version = &bytes[..4];
    if version != [0, 0x01, 0x00, 0x00] && version != b"true" {
        return None;
    }
    let count = usize::from(u16::from_be_bytes([bytes[4], bytes[5]]));
    if count == 0 || count > 4096 || 12 + count.saturating_mul(16) > bytes.len() {
        return None;
    }
    let mut tags = Vec::with_capacity(count);
    for index in 0..count {
        let at = 12 + index * 16;
        tags.push([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]]);
    }
    Some(tags)
}

/// Check every embedded TrueType program reached from a page or Form XObject.
pub(crate) fn truetype_cmap_rules(document: &Document, part: &[u8]) -> Vec<Finding> {
    let Ok(pages) = document.pages() else {
        return Vec::new();
    };
    let mut walker = Walker {
        document,
        part,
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

struct Walker<'a> {
    document: &'a Document,
    part: &'a [u8],
    findings: Vec<Finding>,
    seen_fonts: BTreeSet<ObjectId>,
    seen_xobjects: BTreeSet<ObjectId>,
    budget: usize,
}

impl Walker<'_> {
    fn push(&mut self, detail: String) {
        self.findings.push(Finding {
            check: "pdfa-truetype-cmap",
            clause: clause(self.part),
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
                self.font(&font, &String::from_utf8_lossy(name));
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

    fn font(&mut self, font: &Dictionary, name: &str) {
        let subtype = font
            .get(b"Subtype")
            .and_then(|value| resolve_name(self.document, value));
        match subtype.as_deref() {
            Some(b"TrueType") => self.descriptor(font, name),
            Some(b"Type0") => {
                let Some(Object::Array(items)) = font
                    .get(b"DescendantFonts")
                    .and_then(|value| resolve(self.document, value))
                else {
                    return;
                };
                for item in items.iter().take(MAX_DESCENDANTS) {
                    let Some(descendant) = resolve_dict(self.document, item) else {
                        continue;
                    };
                    let kind = descendant
                        .get(b"Subtype")
                        .and_then(|value| resolve_name(self.document, value));
                    if kind.as_deref() == Some(b"CIDFontType2") {
                        self.descriptor(&descendant, name);
                    }
                }
            }
            _ => {}
        }
    }

    fn descriptor(&mut self, font: &Dictionary, name: &str) {
        let Some(descriptor) = font
            .get(b"FontDescriptor")
            .and_then(|value| resolve_dict(self.document, value))
        else {
            return;
        };
        let Some(Object::Stream(stream)) = descriptor
            .get(b"FontFile2")
            .and_then(|value| resolve(self.document, value))
        else {
            return;
        };
        let Ok(bytes) = self.document.decode_stream(&stream) else {
            return;
        };
        let Some(tables) = sfnt_tables(&bytes) else {
            return;
        };
        if !tables.iter().any(|tag| tag == b"cmap") {
            self.push(format!(
                "font `/{name}` embeds a TrueType program with no `cmap` table; {} requires an embedded TrueType font program to carry a `cmap` table",
                label(self.part)
            ));
        }
    }
}
