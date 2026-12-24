//! PDF/A page-transparency blending-space clause (ISO 19005-2/3 §6.2.10-2,
//! ISO 19005-4 §6.2.9-2).
//!
//! When the document has no PDF/A output intent, every page that uses
//! transparency shall carry a `/Group` dictionary with a `/CS` attribute that
//! supplies the default blending colour space. Transparency detection walks the
//! page's ExtGState and XObject resources with a visited set, depth cap and
//! work budget so a cyclic resource graph terminates.

use pdf2::{Dictionary, Document, Object, ObjectId};
use std::collections::BTreeSet;

use crate::validate::Finding;

const MAX_OUTPUT_INTENTS: usize = 4096;
const MAX_RESOURCE_DEPTH: usize = 16;
const MAX_RESOURCES: usize = 1024;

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
        b"2" => "PDF/A-2",
        b"3" => "PDF/A-3",
        _ => "PDF/A-4",
    }
}

fn intents_have_pdfa(document: &Document, object: &Object) -> bool {
    let Some(Object::Array(items)) = resolve(document, object) else {
        return false;
    };
    items.iter().take(MAX_OUTPUT_INTENTS).any(|item| {
        resolve_dict(document, item).is_some_and(|intent| {
            intent
                .get(b"S")
                .and_then(|value| resolve_name(document, value))
                .as_deref()
                == Some(b"GTS_PDFA1")
        })
    })
}

fn blend_is_opaque(document: &Document, object: &Object) -> bool {
    match resolve(document, object) {
        Some(Object::Name(name)) => matches!(name.as_slice(), b"Normal" | b"Compatible"),
        Some(Object::Array(items)) => {
            !items.is_empty()
                && items.iter().all(|item| {
                    matches!(
                        resolve_name(document, item).as_deref(),
                        Some(b"Normal" | b"Compatible")
                    )
                })
        }
        _ => false,
    }
}

struct Walk<'a> {
    document: &'a Document,
    seen: BTreeSet<ObjectId>,
    budget: usize,
}

impl Walk<'_> {
    fn resources(&mut self, resources: &Dictionary, depth: usize) -> bool {
        if depth > MAX_RESOURCE_DEPTH || self.budget == 0 {
            return false;
        }
        self.budget -= 1;
        if let Some(extgstate) = resources
            .get(b"ExtGState")
            .and_then(|value| resolve_dict(self.document, value))
        {
            for (_, value) in extgstate.iter() {
                if let Object::Reference(id) = value
                    && !self.seen.insert(*id)
                {
                    continue;
                }
                let Some(dict) = resolve_dict(self.document, value) else {
                    continue;
                };
                if let Some(smask) = dict.get(b"SMask")
                    && !matches!(resolve_name(self.document, smask).as_deref(), Some(b"None"))
                {
                    return true;
                }
                for key in [b"CA".as_slice(), b"ca".as_slice()] {
                    if let Some(value) = dict.get(key)
                        && resolve(self.document, value)
                            .and_then(|object| object.as_real())
                            .is_some_and(|value| (value - 1.0).abs() > 1e-9)
                    {
                        return true;
                    }
                }
                if let Some(blend) = dict.get(b"BM")
                    && !blend_is_opaque(self.document, blend)
                {
                    return true;
                }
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
                    && !self.seen.insert(*id)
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
                match subtype.as_deref() {
                    Some(b"Image") if stream.dict().contains_key(b"SMask") => return true,
                    Some(b"Form") => {
                        if let Some(child) = stream
                            .dict()
                            .get(b"Resources")
                            .and_then(|value| resolve_dict(self.document, value))
                            && self.resources(&child, depth + 1)
                        {
                            return true;
                        }
                    }
                    _ => {}
                }
            }
        }
        false
    }
}

fn group_is_transparency(document: &Document, dict: &Dictionary) -> bool {
    dict.get(b"Group")
        .and_then(|value| resolve_dict(document, value))
        .and_then(|group| group.get(b"S").cloned())
        .and_then(|value| resolve_name(document, &value))
        .as_deref()
        == Some(b"Transparency")
}

fn page_has_group_cs(document: &Document, dict: &Dictionary) -> bool {
    dict.get(b"Group")
        .and_then(|value| resolve_dict(document, value))
        .is_some_and(|group| {
            group
                .get(b"CS")
                .is_some_and(|value| !matches!(resolve(document, value), None | Some(Object::Null)))
        })
}

/// Run the page-transparency blending-space clause for `part`.
pub(crate) fn page_transparency_rules(document: &Document, part: &[u8]) -> Vec<Finding> {
    if part == b"1" {
        return Vec::new();
    }
    let clause = if part == b"4" { "6.2.9" } else { "6.2.10" };
    let Ok(catalog) = document.catalog_dict() else {
        return Vec::new();
    };
    if catalog
        .get(b"OutputIntents")
        .is_some_and(|value| intents_have_pdfa(document, value))
    {
        return Vec::new();
    }
    let Ok(pages) = document.pages() else {
        return Vec::new();
    };
    let mut findings = Vec::new();
    for (index, page) in pages.iter().enumerate() {
        let Some(id) = page.id else {
            continue;
        };
        let Ok(Object::Dictionary(dict)) = document.get_object(id) else {
            continue;
        };
        if part == b"4"
            && dict
                .get(b"OutputIntents")
                .is_some_and(|value| intents_have_pdfa(document, value))
        {
            continue;
        }
        let mut transparent = group_is_transparency(document, &dict);
        if !transparent
            && let Some(resources) = dict
                .get(b"Resources")
                .and_then(|value| resolve_dict(document, value))
        {
            let mut walk = Walk {
                document,
                seen: BTreeSet::new(),
                budget: MAX_RESOURCES,
            };
            transparent = walk.resources(&resources, 0);
        }
        if !transparent || page_has_group_cs(document, &dict) {
            continue;
        }
        findings.push(Finding {
            check: "pdfa-page-transparency",
            clause,
            detail: format!(
                "page {index} uses transparency but the document has no PDF/A output intent and the page has no /Group /CS blending colour space, which {} requires",
                label(part)
            ),
        });
    }
    findings
}
