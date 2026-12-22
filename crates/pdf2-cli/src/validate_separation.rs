//! PDF/A Separation and DeviceN colour-space clauses (ISO 19005-2/3/4
//! §6.2.4.4).
//!
//! A DeviceN or NChannel colour space must define every spot colorant it uses
//! in its attributes `/Colorants` dictionary as a Separation space for that
//! colorant, and all Separation spaces with the same name in a file must agree
//! on their alternate colour space and tint transform. The resource walk is
//! bounded by a depth cap, a dictionary budget and visited-object sets; the
//! definition comparison is bounded in depth and steps and cycle-safe.

use pdf2::{Dictionary, Document, Object, ObjectId};
use std::collections::{BTreeMap, BTreeSet};

use crate::validate::Finding;

const MAX_RESOURCE_DEPTH: usize = 16;
const MAX_RESOURCE_DICTIONARIES: usize = 1024;
const MAX_COLOUR_SPACE_DEPTH: usize = 16;
const MAX_COLORANT_NAMES: usize = 64;
const MAX_COMPARE_DEPTH: usize = 32;
const MAX_COMPARE_STEPS: usize = 4096;

const PROCESS_COLORANTS: &[&[u8]] = &[b"Cyan", b"Magenta", b"Yellow", b"Black"];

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

fn separation_named(document: &Document, object: &Object, name: &[u8]) -> bool {
    let Some(Object::Array(items)) = resolve(document, object) else {
        return false;
    };
    let kind = items
        .first()
        .and_then(|value| resolve_name(document, value));
    let colorant = items.get(1).and_then(|value| resolve_name(document, value));
    if kind.as_deref() != Some(b"Separation") || colorant.as_deref() != Some(name) {
        return false;
    }
    let alternate = items
        .get(2)
        .map(|value| resolve(document, value))
        .unwrap_or(None);
    let tint = items
        .get(3)
        .map(|value| resolve(document, value))
        .unwrap_or(None);
    !matches!(alternate, Some(Object::Null) | None) && !matches!(tint, Some(Object::Null) | None)
}

struct Walker<'a> {
    document: &'a Document,
    findings: Vec<Finding>,
    seen_objects: BTreeSet<ObjectId>,
    seen_spaces: BTreeSet<ObjectId>,
    separations: BTreeMap<Vec<u8>, (Object, Object)>,
    reported_missing: BTreeSet<Vec<u8>>,
    pairs: BTreeSet<(ObjectId, ObjectId)>,
    steps: usize,
    budget: usize,
}

impl Walker<'_> {
    fn push(&mut self, detail: String) {
        self.findings.push(Finding {
            check: "pdfa-separation",
            clause: "6.2.4.4",
            detail,
        });
    }

    fn first_visit(&mut self, object: &Object) -> bool {
        if let Object::Reference(id) = object {
            return self.seen_objects.insert(*id);
        }
        true
    }

    fn resources(&mut self, resources: &Dictionary, depth: usize) {
        if depth > MAX_RESOURCE_DEPTH || self.budget == 0 {
            return;
        }
        self.budget -= 1;
        if let Some(spaces) = resources
            .get(b"ColorSpace")
            .and_then(|value| resolve_dict(self.document, value))
        {
            for (name, value) in spaces.iter() {
                if self.budget == 0 {
                    break;
                }
                self.space(
                    value,
                    &format!("resource colour space `/{}`", String::from_utf8_lossy(name)),
                    0,
                );
            }
        }
        if let Some(xobjects) = resources
            .get(b"XObject")
            .and_then(|value| resolve_dict(self.document, value))
        {
            for (name, value) in xobjects.iter() {
                if self.budget == 0 {
                    break;
                }
                if !self.first_visit(value) {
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
                match subtype.as_deref() {
                    Some(b"Image") => {
                        if let Some(space) = stream.dict().get(b"ColorSpace") {
                            self.space(
                                space,
                                &format!(
                                    "Image XObject `/{}` /ColorSpace",
                                    String::from_utf8_lossy(name)
                                ),
                                0,
                            );
                        }
                    }
                    Some(b"Form") => {
                        if let Some(child) = stream
                            .dict()
                            .get(b"Resources")
                            .and_then(|value| resolve_dict(self.document, value))
                        {
                            self.resources(&child, depth + 1);
                        }
                    }
                    _ => {}
                }
            }
        }
        if let Some(shadings) = resources
            .get(b"Shading")
            .and_then(|value| resolve_dict(self.document, value))
        {
            for (name, value) in shadings.iter() {
                if self.budget == 0 {
                    break;
                }
                if !self.first_visit(value) {
                    continue;
                }
                self.budget -= 1;
                let Some(shading) = resolve(self.document, value) else {
                    continue;
                };
                let dict = match &shading {
                    Object::Dictionary(dict) => Some(dict),
                    Object::Stream(stream) => Some(stream.dict()),
                    _ => None,
                };
                if let Some(space) = dict.and_then(|dict| dict.get(b"ColorSpace")) {
                    self.space(
                        space,
                        &format!("Shading `/{}` /ColorSpace", String::from_utf8_lossy(name)),
                        0,
                    );
                }
            }
        }
        if let Some(patterns) = resources
            .get(b"Pattern")
            .and_then(|value| resolve_dict(self.document, value))
        {
            for (name, value) in patterns.iter() {
                if self.budget == 0 {
                    break;
                }
                if !self.first_visit(value) {
                    continue;
                }
                self.budget -= 1;
                let Some(pattern) = resolve(self.document, value) else {
                    continue;
                };
                let dict = match &pattern {
                    Object::Dictionary(dict) => Some(dict.clone()),
                    Object::Stream(stream) => Some(stream.dict().clone()),
                    _ => None,
                };
                let Some(dict) = dict else {
                    continue;
                };
                if let Some(shading) = dict
                    .get(b"Shading")
                    .and_then(|value| resolve(self.document, value))
                {
                    let shading_dict = match &shading {
                        Object::Dictionary(dict) => Some(dict),
                        Object::Stream(stream) => Some(stream.dict()),
                        _ => None,
                    };
                    if let Some(space) = shading_dict.and_then(|dict| dict.get(b"ColorSpace")) {
                        self.space(
                            space,
                            &format!(
                                "Pattern `/{}` shading /ColorSpace",
                                String::from_utf8_lossy(name)
                            ),
                            0,
                        );
                    }
                }
                if let Some(child) = dict
                    .get(b"Resources")
                    .and_then(|value| resolve_dict(self.document, value))
                {
                    self.resources(&child, depth + 1);
                }
            }
        }
    }

    fn space(&mut self, object: &Object, where_: &str, depth: usize) {
        if depth > MAX_COLOUR_SPACE_DEPTH {
            return;
        }
        if let Object::Reference(id) = object
            && !self.seen_spaces.insert(*id)
        {
            return;
        }
        let Some(resolved) = resolve(self.document, object) else {
            return;
        };
        let Object::Array(items) = resolved else {
            return;
        };
        let kind = items
            .first()
            .and_then(|value| resolve_name(self.document, value));
        match kind.as_deref() {
            Some(b"Separation") => self.separation(&items, where_),
            Some(b"DeviceN") => self.devicen(&items, where_),
            _ => {}
        }
        match kind.as_deref() {
            Some(b"Separation") | Some(b"DeviceN") => {
                if let Some(alternate) = items.get(2) {
                    self.space(alternate, where_, depth + 1);
                }
            }
            Some(b"Indexed") => {
                if let Some(base) = items.get(1) {
                    self.space(base, where_, depth + 1);
                }
            }
            _ => {}
        }
    }

    fn separation(&mut self, items: &[Object], where_: &str) {
        let Some(name) = items
            .get(1)
            .and_then(|value| resolve_name(self.document, value))
        else {
            return;
        };
        let (Some(alternate), Some(tint)) = (items.get(2), items.get(3)) else {
            return;
        };
        let alternate = alternate.clone();
        let tint = tint.clone();
        if let Some((old_alternate, old_tint)) = self.separations.get(&name) {
            let old_alternate = old_alternate.clone();
            let old_tint = old_tint.clone();
            if !self.same_definition(&old_alternate, &alternate, 0)
                || !self.same_definition(&old_tint, &tint, 0)
            {
                self.push(format!(
                    "Separation colour space for colorant `/{}` is defined with different alternate colour space or tint transform ({where_})",
                    String::from_utf8_lossy(&name)
                ));
            }
        } else {
            self.separations.insert(name, (alternate, tint));
        }
    }

    fn devicen(&mut self, items: &[Object], where_: &str) {
        let Some(Object::Array(names)) =
            items.get(1).and_then(|value| resolve(self.document, value))
        else {
            return;
        };
        let attributes = items
            .get(4)
            .and_then(|value| resolve_dict(self.document, value));
        let nchannel = attributes
            .as_ref()
            .and_then(|dict| dict.get(b"Subtype"))
            .and_then(|value| resolve_name(self.document, value))
            .as_deref()
            == Some(b"NChannel");
        let process: Vec<Vec<u8>> = if nchannel {
            attributes
                .as_ref()
                .and_then(|dict| dict.get(b"Process"))
                .and_then(|value| resolve_dict(self.document, value))
                .and_then(|process| process.get(b"Components").cloned())
                .and_then(|value| resolve(self.document, &value))
                .map(|value| match value {
                    Object::Array(items) => items
                        .iter()
                        .filter_map(|item| resolve_name(self.document, item))
                        .take(MAX_COLORANT_NAMES)
                        .collect(),
                    _ => Vec::new(),
                })
                .unwrap_or_default()
        } else {
            Vec::new()
        };
        let colorants = attributes
            .as_ref()
            .and_then(|dict| dict.get(b"Colorants"))
            .and_then(|value| resolve_dict(self.document, value));
        if let Some(colorants) = &colorants {
            for (name, value) in colorants.iter() {
                self.space(
                    value,
                    &format!("Colorants entry `/{}`", String::from_utf8_lossy(name)),
                    0,
                );
            }
        }
        for name in names.iter().take(MAX_COLORANT_NAMES) {
            let Some(name) = resolve_name(self.document, name) else {
                continue;
            };
            let process_colorant = PROCESS_COLORANTS.contains(&name.as_slice())
                || process.iter().any(|component| component == &name);
            if name == b"None" || process_colorant {
                continue;
            }
            let defined = colorants
                .as_ref()
                .and_then(|dict| dict.get(&name))
                .is_some_and(|entry| separation_named(self.document, entry, &name));
            if !defined && self.reported_missing.insert(name.clone()) {
                self.push(format!(
                    "DeviceN/NChannel colour space {where_} uses spot colorant `/{}` without a matching /Colorants Separation entry",
                    String::from_utf8_lossy(&name)
                ));
            }
        }
    }

    fn same_definition(&mut self, a: &Object, b: &Object, depth: usize) -> bool {
        if depth > MAX_COMPARE_DEPTH || self.steps == 0 {
            return true;
        }
        if let (Object::Reference(left), Object::Reference(right)) = (a, b) {
            if left == right {
                return true;
            }
            if !self.pairs.insert((*left, *right)) {
                return true;
            }
        }
        self.steps -= 1;
        let Some(left) = resolve(self.document, a) else {
            return true;
        };
        let Some(right) = resolve(self.document, b) else {
            return true;
        };
        match (left, right) {
            (Object::Null, Object::Null) => true,
            (Object::Boolean(left), Object::Boolean(right)) => left == right,
            (Object::Integer(left), Object::Integer(right)) => left == right,
            (Object::Real(left), Object::Real(right)) => left == right,
            (Object::String(left), Object::String(right)) => left == right,
            (Object::Name(left), Object::Name(right)) => left == right,
            (Object::Integer(left), Object::Real(right)) => left as f64 == right,
            (Object::Real(left), Object::Integer(right)) => left == right as f64,
            (Object::Array(left), Object::Array(right)) => {
                if left.len() != right.len() {
                    return false;
                }
                for (left, right) in left.iter().zip(right.iter()) {
                    if !self.same_definition(left, right, depth + 1) {
                        return false;
                    }
                }
                true
            }
            (Object::Dictionary(left), Object::Dictionary(right)) => {
                self.same_dictionary(&left, &right, depth + 1)
            }
            (Object::Stream(left), Object::Stream(right)) => {
                self.same_dictionary(left.dict(), right.dict(), depth + 1)
            }
            _ => false,
        }
    }

    fn same_dictionary(&mut self, left: &Dictionary, right: &Dictionary, depth: usize) -> bool {
        if left.len() != right.len() {
            return false;
        }
        for (key, left_value) in left.iter() {
            if matches!(key, b"Length" | b"Filter" | b"DecodeParms") {
                continue;
            }
            let Some(right_value) = right.get(key) else {
                return false;
            };
            if !self.same_definition(left_value, right_value, depth + 1) {
                return false;
            }
        }
        true
    }
}

/// Run the Separation/DeviceN colour-space clauses for the PDF/A part named by
/// `part` (PDF/A-2/3/4; PDF/A-1 has no such clause).
pub(crate) fn separation_rules(document: &Document, part: &[u8]) -> Vec<Finding> {
    if part == b"1" {
        return Vec::new();
    }
    let Ok(pages) = document.pages() else {
        return Vec::new();
    };
    let mut walker = Walker {
        document,
        findings: Vec::new(),
        seen_objects: BTreeSet::new(),
        seen_spaces: BTreeSet::new(),
        separations: BTreeMap::new(),
        reported_missing: BTreeSet::new(),
        pairs: BTreeSet::new(),
        steps: MAX_COMPARE_STEPS,
        budget: MAX_RESOURCE_DICTIONARIES,
    };
    for page in &pages {
        if let Some(resources) = page.resources.as_ref() {
            walker.resources(resources, 0);
        }
    }
    walker.findings
}
