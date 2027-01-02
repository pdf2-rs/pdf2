//! PDF 2.0 interactive-form field flag clause (ISO 32000-2 §12.7.3).
//!
//! `/Ff` is an unsigned 32-bit word whose bit positions are numbered from 1
//! (low-order) to 32 (high-order). Tables 227, 229, 231 and 233 define the
//! flags of each field type — the common flags, button (`/Btn`), text (`/Tx`)
//! and choice (`/Ch`); signature fields (`/Sig`) carry only the common flags —
//! and every undefined bit is reserved and shall be 0. The walk starts at the
//! catalog `/AcroForm /Fields` array, follows `/Kids` and the `/Parent` chain
//! that supplies an inherited `/FT`, and also visits the widget annotations in
//! page `/Annots` the field tree does not name, bounded in depth, visits and
//! total work.

use pdf2::{Dictionary, Document, Object};
use std::collections::BTreeSet;

use crate::validate::Finding;

const CHECK: &str = "pdf2-form-field-flags";
const CLAUSE: &str = "12.7.3";
const MAX_FIELDS: usize = 65_536;
const MAX_FIELD_DEPTH: usize = 32;
const MAX_PARENT_DEPTH: usize = 32;
const MAX_ANNOTATIONS: usize = 4096;

/// Bits 1–3: ReadOnly, Required and NoExport (Table 227).
const COMMON_FLAGS: u32 = 0b111;
/// Button fields (Table 229): NoToggleToOff 15, Radio 16, Pushbutton 17 and
/// RadiosInUnison 26.
const BUTTON_FLAGS: u32 = COMMON_FLAGS | (1 << 14) | (1 << 15) | (1 << 16) | (1 << 25);
/// Text fields (Table 231): Multiline 13, Password 14, FileSelect 21,
/// DoNotSpellCheck 23, DoNotScroll 24, Comb 25 and RichText 26.
const TEXT_FLAGS: u32 = COMMON_FLAGS
    | (1 << 12)
    | (1 << 13)
    | (1 << 20)
    | (1 << 22)
    | (1 << 23)
    | (1 << 24)
    | (1 << 25);
/// Choice fields (Table 233): Combo 18, Edit 19, Sort 20, MultiSelect 22,
/// DoNotSpellCheck 23 and CommitOnSelChange 27.
const CHOICE_FLAGS: u32 =
    COMMON_FLAGS | (1 << 17) | (1 << 18) | (1 << 19) | (1 << 21) | (1 << 22) | (1 << 26);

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

/// The flags Tables 227/229/231/233 define for `field_type`, or `None` for a
/// type this clause does not model.
fn allowed_flags(field_type: &[u8]) -> Option<u32> {
    match field_type {
        b"Btn" => Some(BUTTON_FLAGS),
        b"Tx" => Some(TEXT_FLAGS),
        b"Ch" => Some(CHOICE_FLAGS),
        b"Sig" => Some(COMMON_FLAGS),
        _ => None,
    }
}

struct Walk<'a> {
    document: &'a Document,
    work: usize,
    seen: BTreeSet<pdf2::ObjectId>,
    findings: Vec<Finding>,
}

impl Walk<'_> {
    fn push(&mut self, detail: String) {
        self.findings.push(Finding {
            check: CHECK,
            clause: CLAUSE,
            detail,
        });
    }

    fn fields(&mut self, object: &Object, where_: &str, depth: usize) {
        if depth > MAX_FIELD_DEPTH || self.work == 0 {
            return;
        }
        self.work -= 1;
        let Some(Object::Array(items)) = resolve(self.document, object) else {
            return;
        };
        for (index, item) in items.iter().enumerate() {
            if self.work == 0 {
                break;
            }
            if let Object::Reference(id) = item
                && !self.seen.insert(*id)
            {
                continue;
            }
            let Some(field) =
                resolve(self.document, item).and_then(|object| object.as_dict().cloned())
            else {
                continue;
            };
            let entry = format!("{where_} entry {index}");
            self.check(&field, &entry);
            if let Some(kids) = field.get(b"Kids") {
                let kids_where = format!("{entry} /Kids");
                self.fields(kids, &kids_where, depth + 1);
            }
        }
    }

    fn page_widgets(&mut self) {
        let Ok(pages) = self.document.pages() else {
            return;
        };
        for (page_index, page) in pages.iter().enumerate() {
            let Some(id) = page.id else {
                continue;
            };
            let Ok(Object::Dictionary(dict)) = self.document.get_object(id) else {
                continue;
            };
            let Some(annots) = dict.get(b"Annots") else {
                continue;
            };
            let Some(Object::Array(items)) = resolve(self.document, annots) else {
                continue;
            };
            for (annot_index, item) in items.iter().take(MAX_ANNOTATIONS).enumerate() {
                if self.work == 0 {
                    return;
                }
                if let Object::Reference(id) = item
                    && !self.seen.insert(*id)
                {
                    continue;
                }
                let Some(annot) =
                    resolve(self.document, item).and_then(|object| object.as_dict().cloned())
                else {
                    continue;
                };
                let subtype = annot
                    .get(b"Subtype")
                    .and_then(|value| resolve_name(self.document, value))
                    .unwrap_or_default();
                if subtype != b"Widget" {
                    continue;
                }
                let where_ = format!("page {page_index} annotation {annot_index}");
                self.check(&annot, &where_);
            }
        }
    }

    fn check(&mut self, field: &Dictionary, where_: &str) {
        let Some(value) = field.get(b"Ff") else {
            return;
        };
        let Some(flags) = resolve(self.document, value).and_then(|object| object.as_integer())
        else {
            self.push(format!("{where_}: /Ff is not an integer"));
            return;
        };
        let Ok(flags) = u32::try_from(flags) else {
            self.push(format!(
                "{where_}: /Ff={flags} is outside the unsigned 32-bit field flag range"
            ));
            return;
        };
        let Some(field_type) = effective_field_type(self.document, field) else {
            return;
        };
        let Some(allowed) = allowed_flags(&field_type) else {
            return;
        };
        let reserved = flags & !allowed;
        if reserved == 0 {
            return;
        }
        let mut bits = Vec::new();
        for bit in 0..32u32 {
            if reserved & (1u32 << bit) != 0 {
                bits.push((bit + 1).to_string());
            }
        }
        let bits = bits.join(", ");
        let noun = if bits.contains(',') { "s" } else { "" };
        self.push(format!(
            "{where_}: /Ff={flags} sets reserved bit{noun} {bits}, which field type /{} does not define",
            String::from_utf8_lossy(&field_type)
        ));
    }
}

/// The effective `/FT` of a field dictionary: its own, else the nearest
/// `/Parent` carrying one.
fn effective_field_type(document: &Document, field: &Dictionary) -> Option<Vec<u8>> {
    if let Some(ft) = field
        .get(b"FT")
        .and_then(|value| resolve_name(document, value))
    {
        return Some(ft);
    }
    let mut visited = BTreeSet::new();
    let mut next = field.get(b"Parent").cloned();
    for _ in 0..MAX_PARENT_DEPTH {
        let object = next?;
        if let Object::Reference(id) = object
            && !visited.insert(id)
        {
            return None;
        }
        let parent = resolve_dict(document, &object)?;
        if let Some(ft) = parent
            .get(b"FT")
            .and_then(|value| resolve_name(document, value))
        {
            return Some(ft);
        }
        next = parent.get(b"Parent").cloned();
    }
    None
}

/// Run the form field flag clause.
pub(crate) fn form_field_flag_rules(document: &Document) -> Vec<Finding> {
    let mut walk = Walk {
        document,
        work: MAX_FIELDS,
        seen: BTreeSet::new(),
        findings: Vec::new(),
    };
    if let Ok(catalog) = document.catalog_dict()
        && let Some(acroform) = catalog
            .get(b"AcroForm")
            .and_then(|value| resolve_dict(document, value))
        && let Some(fields) = acroform.get(b"Fields")
    {
        walk.fields(fields, "the AcroForm /Fields array", 0);
    }
    walk.page_widgets();
    walk.findings
}
