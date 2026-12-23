//! PDF/A composite-font CIDSystemInfo clauses (ISO 19005-1 §6.3.3.1–§6.3.3.2;
//! ISO 19005-2/3 §6.2.11.3.1–§6.2.11.3.2; ISO 19005-4 §6.2.10.3.1–§6.2.10.3.2).
//!
//! A CIDFont's `/CIDSystemInfo` Supplement shall be greater than or equal to
//! the Supplement of its embedded CMap's `/CIDSystemInfo` when Registry and
//! Ordering agree, and a predefined CMap name (ISO 32000-1 Table 118) fixes
//! the CIDFont's Registry and Ordering family.

use pdf2::{Dictionary, Document, Object, ObjectId};
use std::collections::BTreeSet;

use crate::validate::Finding;

const MAX_RESOURCE_DEPTH: usize = 16;
const MAX_RESOURCE_DICTIONARIES: usize = 1024;
const MAX_DESCENDANTS: usize = 64;

fn clause_general(part: &[u8]) -> &'static str {
    match part {
        b"1" => "6.3.3.1",
        b"2" | b"3" => "6.2.11.3.1",
        _ => "6.2.10.3.1",
    }
}

fn clause_cid(part: &[u8]) -> &'static str {
    match part {
        b"1" => "6.3.3.2",
        b"2" | b"3" => "6.2.11.3.2",
        _ => "6.2.10.3.2",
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

fn resolve_bytes(document: &Document, object: &Object) -> Option<Vec<u8>> {
    match resolve(document, object)? {
        Object::String(text) => Some(text.into_bytes()),
        Object::Name(name) => Some(name),
        _ => None,
    }
}

fn resolve_integer(document: &Document, object: &Object) -> Option<i64> {
    resolve(document, object)?.as_integer()
}

/// The Registry/Ordering family a predefined CMap name in Table 118 belongs
/// to, or `None` for Identity-H/V (which has no CIDSystemInfo family).
fn predefined_family(name: &[u8]) -> Option<&'static [u8]> {
    if matches!(name, b"Identity-H" | b"Identity-V") {
        return None;
    }
    if name.starts_with(b"GB") || name.starts_with(b"UniGB") {
        return Some(b"GB1");
    }
    if name.starts_with(b"CNS")
        || name.starts_with(b"B5")
        || name.starts_with(b"ETen")
        || name.starts_with(b"HKscs")
        || name.starts_with(b"UniCNS")
    {
        return Some(b"CNS1");
    }
    if name.starts_with(b"KSC") || name.starts_with(b"UniKS") {
        return Some(b"Korea1");
    }
    if name.starts_with(b"UniJIS")
        || name.starts_with(b"83pv")
        || name.starts_with(b"90")
        || name.starts_with(b"Add-")
        || name.starts_with(b"EUC")
        || name.starts_with(b"Ext-")
        || matches!(name, b"H" | b"V")
    {
        return Some(b"Japan1");
    }
    None
}

struct CidInfo {
    registry: Option<Vec<u8>>,
    ordering: Option<Vec<u8>>,
    supplement: Option<i64>,
}

fn cid_info(document: &Document, dict: &Dictionary) -> CidInfo {
    let info = dict
        .get(b"CIDSystemInfo")
        .and_then(|value| resolve_dict(document, value));
    let Some(info) = info else {
        return CidInfo {
            registry: None,
            ordering: None,
            supplement: None,
        };
    };
    CidInfo {
        registry: info
            .get(b"Registry")
            .and_then(|value| resolve_bytes(document, value)),
        ordering: info
            .get(b"Ordering")
            .and_then(|value| resolve_bytes(document, value)),
        supplement: info
            .get(b"Supplement")
            .and_then(|value| resolve_integer(document, value)),
    }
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
    fn push(&mut self, clause: &'static str, detail: String) {
        self.findings.push(Finding {
            check: "pdfa-cid-system-info",
            clause,
            detail,
        });
    }

    fn resources(&mut self, resources: &Dictionary, depth: usize) {
        if depth > MAX_RESOURCE_DEPTH || self.budget == 0 {
            return;
        }
        self.budget -= 1;
        if let Some(fonts) = resources
            .get(b"Font")
            .and_then(|value| resolve_dict(self.document, value))
        {
            for (name, value) in fonts.iter() {
                if self.budget == 0 {
                    break;
                }
                if let Object::Reference(id) = value
                    && !self.seen_fonts.insert(*id)
                {
                    continue;
                }
                let Some(font) = resolve_dict(self.document, value) else {
                    continue;
                };
                self.font(&font, name);
            }
        }
        if let Some(xobjects) = resources
            .get(b"XObject")
            .and_then(|value| resolve_dict(self.document, value))
        {
            for (_, value) in xobjects.iter() {
                if self.budget == 0 {
                    break;
                }
                if let Object::Reference(id) = value
                    && !self.seen_xobjects.insert(*id)
                {
                    continue;
                }
                self.budget -= 1;
                let Some(Object::Stream(stream)) = resolve(self.document, value) else {
                    continue;
                };
                let subtype = stream
                    .dict()
                    .get(b"Subtype")
                    .and_then(|value| resolve_name(self.document, value));
                if subtype.as_deref() == Some(b"Form")
                    && let Some(child) = stream
                        .dict()
                        .get(b"Resources")
                        .and_then(|value| resolve_dict(self.document, value))
                {
                    self.resources(&child, depth + 1);
                }
            }
        }
    }

    fn font(&mut self, font: &Dictionary, resource: &[u8]) {
        let subtype = font
            .get(b"Subtype")
            .and_then(|value| resolve_name(self.document, value));
        if subtype.as_deref() != Some(b"Type0") {
            return;
        }
        let name = String::from_utf8_lossy(resource);
        let descendants: Vec<Dictionary> = font
            .get(b"DescendantFonts")
            .and_then(|value| resolve(self.document, value))
            .map(|value| match value {
                Object::Array(items) => items
                    .iter()
                    .take(MAX_DESCENDANTS)
                    .filter_map(|item| resolve_dict(self.document, item))
                    .collect(),
                _ => Vec::new(),
            })
            .unwrap_or_default();
        let encoding = font
            .get(b"Encoding")
            .and_then(|value| resolve(self.document, value));
        match encoding {
            Some(Object::Name(cmap_name)) if predefined_family(&cmap_name).is_some() => {
                let family = predefined_family(&cmap_name).expect("checked");
                for descendant in &descendants {
                    let info = cid_info(self.document, descendant);
                    let (Some(registry), Some(ordering)) = (&info.registry, &info.ordering) else {
                        continue;
                    };
                    if registry != b"Adobe" || ordering != family {
                        self.push(
                            clause_general(self.part),
                            format!(
                                "composite font `/{name}` uses predefined CMap /{} (Adobe-{}), but its CIDFont /CIDSystemInfo is ({}/{}); {} requires matching Registry and Ordering",
                                String::from_utf8_lossy(&cmap_name),
                                String::from_utf8_lossy(family),
                                String::from_utf8_lossy(registry),
                                String::from_utf8_lossy(ordering),
                                label(self.part)
                            ),
                        );
                    }
                }
            }
            Some(Object::Stream(cmap)) => {
                let Some(cmap_info) = cmap
                    .dict()
                    .get(b"CIDSystemInfo")
                    .and_then(|value| resolve_dict(self.document, value))
                else {
                    return;
                };
                let Some(cmap_registry) = cmap_info
                    .get(b"Registry")
                    .and_then(|value| resolve_bytes(self.document, value))
                else {
                    return;
                };
                let Some(cmap_ordering) = cmap_info
                    .get(b"Ordering")
                    .and_then(|value| resolve_bytes(self.document, value))
                else {
                    return;
                };
                let cmap_supplement = cmap_info
                    .get(b"Supplement")
                    .and_then(|value| resolve_integer(self.document, value))
                    .unwrap_or(0);
                for descendant in &descendants {
                    let info = cid_info(self.document, descendant);
                    if info.registry.as_deref() != Some(cmap_registry.as_slice())
                        || info.ordering.as_deref() != Some(cmap_ordering.as_slice())
                    {
                        continue;
                    }
                    let Some(supplement) = info.supplement else {
                        continue;
                    };
                    if supplement < cmap_supplement {
                        self.push(
                            clause_cid(self.part),
                            format!(
                                "composite font `/{name}` CIDFont /CIDSystemInfo Supplement {supplement} is less than its embedded CMap's Supplement {cmap_supplement}; {} requires the CIDFont Supplement to be at least the CMap's",
                                label(self.part)
                            ),
                        );
                    }
                }
            }
            _ => {}
        }
    }
}

/// Run the CIDSystemInfo clauses for the PDF/A part named by `part`.
pub(crate) fn cid_system_info_rules(document: &Document, part: &[u8]) -> Vec<Finding> {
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
        if let Some(resources) = page.resources.as_ref() {
            walker.resources(resources, 0);
        }
    }
    walker.findings
}
