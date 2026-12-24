//! PDF/A embedded TrueType `cmap` subtable encoding clause.
//!
//! ISO 19005-1 §6.3.7, ISO 19005-2/3 §6.2.11.6 and ISO 19005-4 §6.2.10.6:
//! a non-symbolic TrueType font's embedded program shall carry a usable
//! non-symbolic `cmap` subtable, and a symbolic font's `cmap` table shall
//! carry either exactly one encoding or the Microsoft Symbol (3,0) subtable
//! (PDF/A-4 permits the Macintosh Roman (1,0) subtable too). The check reads
//! the sfnt table directory and `cmap` encoding records directly; programs
//! without a parsable `cmap` table are left to the table-presence rule.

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
        b"1" => "6.3.7",
        b"4" => "6.2.10.6",
        _ => "6.2.11.6",
    }
}

/// The `(platformID, encodingID)` pairs in an sfnt program's `cmap` table, or
/// `None` when the bytes are not an sfnt, no `cmap` table is present, or its
/// encoding record directory is truncated.
fn sfnt_cmap_records(bytes: &[u8]) -> Option<Vec<(u16, u16)>> {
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
    for index in 0..count {
        let at = 12 + index * 16;
        if &bytes[at..at + 4] != b"cmap" {
            continue;
        }
        let offset =
            u32::from_be_bytes([bytes[at + 8], bytes[at + 9], bytes[at + 10], bytes[at + 11]])
                as usize;
        let length = u32::from_be_bytes([
            bytes[at + 12],
            bytes[at + 13],
            bytes[at + 14],
            bytes[at + 15],
        ]) as usize;
        let end = offset.checked_add(length)?;
        if offset > bytes.len() || end > bytes.len() || length < 4 {
            return None;
        }
        let table = &bytes[offset..end];
        let entries = usize::from(u16::from_be_bytes([table[2], table[3]]));
        if entries == 0 || entries > 4096 || 4 + entries.saturating_mul(8) > table.len() {
            return None;
        }
        let mut records = Vec::with_capacity(entries);
        for record in 0..entries {
            let at = 4 + record * 8;
            records.push((
                u16::from_be_bytes([table[at], table[at + 1]]),
                u16::from_be_bytes([table[at + 2], table[at + 3]]),
            ));
        }
        return Some(records);
    }
    None
}

/// Check every embedded TrueType program reached from a page or Form XObject.
pub(crate) fn truetype_cmap_encoding_rules(document: &Document, part: &[u8]) -> Vec<Finding> {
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
            check: "pdfa-truetype-cmap-encoding",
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
        let Some(flags) = descriptor
            .get(b"Flags")
            .and_then(|value| resolve(self.document, value))
            .and_then(|value| value.as_integer())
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
        let Some(records) = sfnt_cmap_records(&bytes) else {
            return;
        };
        let symbolic = flags & 4 != 0;
        let has = |platform: u16, encoding: u16| records.contains(&(platform, encoding));
        let label = label(self.part);
        match self.part {
            b"1" => {
                if symbolic && records.len() != 1 {
                    self.push(format!(
                        "symbolic TrueType font `/{name}` embeds a cmap table with {} encodings; {label} requires exactly one",
                        records.len()
                    ));
                }
            }
            b"4" => {
                if symbolic {
                    if !has(3, 0) && !has(1, 0) {
                        self.push(format!(
                            "symbolic TrueType font `/{name}` embeds a cmap table without a Microsoft Symbol (3,0) or Macintosh Roman (1,0) subtable; {label} requires one"
                        ));
                    }
                } else if !has(3, 1) && !has(1, 0) {
                    self.push(format!(
                        "non-symbolic TrueType font `/{name}` embeds a cmap table without a Microsoft Unicode (3,1) or Macintosh Roman (1,0) subtable; {label} requires one"
                    ));
                }
            }
            _ => {
                if symbolic {
                    if records.len() != 1 && !has(3, 0) {
                        self.push(format!(
                            "symbolic TrueType font `/{name}` embeds a cmap table with {} encodings and no Microsoft Symbol (3,0) subtable; {label} requires exactly one encoding or a (3,0) subtable",
                            records.len()
                        ));
                    }
                } else if has(3, 0) && records.len() <= 1 {
                    self.push(format!(
                        "non-symbolic TrueType font `/{name}` embeds a cmap table whose only entry is the Microsoft Symbol (3,0) subtable; {label} requires a non-symbolic cmap entry"
                    ));
                }
            }
        }
    }
}
