//! PDF/A font-embedding clauses shared by all profile parts.
//!
//! Simple fonts must carry `/FontFile`, `/FontFile2` or `/FontFile3` in their
//! descriptor. Composite `/Type0` fonts carry their descriptor on the
//! descendant CIDFont in `/DescendantFonts`, so checking the Type 0 dictionary
//! itself reports an embedded composite font as unembedded. Type 3 fonts are
//! defined by their embedded `/CharProcs` and are exempt from the descriptor
//! test.

use pdf2::{Dictionary, Document, Object};
use std::collections::BTreeSet;

use crate::validate::Finding;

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

fn clause(part: &[u8]) -> &'static str {
    match part {
        b"1" => "6.3.4",
        b"2" | b"3" => "6.2.11.4.1",
        _ => "6.2.10.4.1",
    }
}

/// Check that every font used on a page has its program embedded, using the
/// clause numbering of `part` (`b"1"`..`b"4"`).
pub(crate) fn fonts_embedded(document: &Document, part: &[u8]) -> Vec<Finding> {
    let Ok(pages) = document.pages() else {
        return Vec::new();
    };
    let clause = clause(part);
    let mut findings = Vec::new();
    let mut seen = BTreeSet::new();
    for page in &pages {
        let Some(resources) = &page.resources else {
            continue;
        };
        let Some(fonts) = resources.get(b"Font") else {
            continue;
        };
        let Some(fonts) = resolve_dict(document, fonts) else {
            continue;
        };
        for (name, font) in fonts.iter() {
            if !seen.insert(name.to_vec()) {
                continue;
            }
            let Some(font) = resolve_dict(document, font) else {
                continue;
            };
            if font_has_embedded_program(document, &font) {
                continue;
            }
            let name = String::from_utf8_lossy(name);
            let subtype = font
                .get(b"Subtype")
                .and_then(|value| resolve_name(document, value));
            let detail = if subtype.as_deref() == Some(b"Type0") {
                format!(
                    "composite font `/{name}` has no embedded program in its descendant CIDFont (/FontFile, /FontFile2 or /FontFile3)"
                )
            } else {
                format!(
                    "font `/{name}` has no embedded program (/FontFile, /FontFile2 or /FontFile3)"
                )
            };
            findings.push(Finding {
                check: "pdfa-font",
                clause,
                detail,
            });
        }
    }
    findings
}

fn font_has_embedded_program(document: &Document, font: &Dictionary) -> bool {
    let subtype = font
        .get(b"Subtype")
        .and_then(|value| resolve_name(document, value));
    if subtype.as_deref() == Some(b"Type3") {
        return true;
    }
    if subtype.as_deref() == Some(b"Type0") {
        let Some(descendants) = font.get(b"DescendantFonts") else {
            return false;
        };
        let Some(descendants) = resolve(document, descendants) else {
            return false;
        };
        let Object::Array(items) = descendants else {
            return false;
        };
        if items.is_empty() {
            return false;
        }
        return items.iter().take(MAX_DESCENDANTS).all(|item| {
            resolve_dict(document, item)
                .is_some_and(|descendant| descriptor_has_program(document, &descendant))
        });
    }
    descriptor_has_program(document, font)
}

fn descriptor_has_program(document: &Document, font: &Dictionary) -> bool {
    let Some(descriptor) = font.get(b"FontDescriptor") else {
        return false;
    };
    let Some(descriptor) = resolve_dict(document, descriptor) else {
        return false;
    };
    let keys: [&[u8]; 3] = [b"FontFile", b"FontFile2", b"FontFile3"];
    keys.iter().any(|key| match descriptor.get(key) {
        Some(Object::Reference(id)) => matches!(document.get_object(*id), Ok(Object::Stream(_))),
        Some(Object::Stream(_)) => true,
        _ => false,
    })
}
