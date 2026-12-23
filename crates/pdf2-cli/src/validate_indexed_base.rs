//! PDF/A Indexed colour-space base clauses (ISO 19005-1 §6.2.3.3; ISO
//! 19005-2/3/4 §6.2.4.5).
//!
//! An Indexed colour space's base shall be a device, CIE-based, Separation or
//! DeviceN colour space — not another Indexed or a Pattern colour space — and
//! a device base colour space follows the part's uncalibrated device-colour
//! rule: it needs the matching Default colour space or a PDF/A OutputIntent
//! whose destination profile is in the same family.

use pdf2::{Dictionary, Document, Object, ObjectId};
use std::collections::BTreeSet;

use crate::validate::Finding;

const MAX_RESOURCE_DEPTH: usize = 16;
const MAX_RESOURCE_DICTIONARIES: usize = 1024;
const MAX_OUTPUT_INTENTS: usize = 64;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Space {
    Rgb,
    Cmyk,
    Gray,
}

#[derive(Clone, Copy, Default)]
struct Intents {
    rgb: bool,
    cmyk: bool,
    gray: bool,
    any: bool,
    unknown: bool,
}

#[derive(Clone, Copy, Default)]
struct Defaults {
    rgb: bool,
    cmyk: bool,
    gray: bool,
}

fn clause(part: &[u8]) -> &'static str {
    if part == b"1" { "6.2.3.3" } else { "6.2.4.5" }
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

fn profile_space(document: &Document, stream: &pdf2::Stream) -> Option<Space> {
    if let Some(value) = stream.dict().get(b"N")
        && let Some(Object::Integer(components)) = resolve(document, value)
    {
        return match components {
            1 => Some(Space::Gray),
            3 => Some(Space::Rgb),
            4 => Some(Space::Cmyk),
            _ => None,
        };
    }
    let bytes = document.decode_stream(stream).ok()?;
    if bytes.len() >= 40 && &bytes[36..40] == b"acsp" {
        return match &bytes[16..20] {
            b"GRAY" => Some(Space::Gray),
            b"RGB " => Some(Space::Rgb),
            b"CMYK" => Some(Space::Cmyk),
            _ => None,
        };
    }
    None
}

fn output_intents(document: &Document) -> Intents {
    let mut intents = Intents::default();
    let Ok(catalog) = document.catalog() else {
        return intents;
    };
    let Some(catalog) = catalog.as_dict() else {
        return intents;
    };
    let Some(Object::Array(entries)) = catalog.get(b"OutputIntents") else {
        return intents;
    };
    for entry in entries.iter().take(MAX_OUTPUT_INTENTS) {
        let Some(intent) = resolve_dict(document, entry) else {
            continue;
        };
        intents.any = true;
        let Some(profile) = intent
            .get(b"DestOutputProfile")
            .and_then(|value| resolve(document, value))
        else {
            continue;
        };
        let Object::Stream(stream) = profile else {
            continue;
        };
        match profile_space(document, &stream) {
            Some(Space::Rgb) => intents.rgb = true,
            Some(Space::Cmyk) => intents.cmyk = true,
            Some(Space::Gray) => intents.gray = true,
            None => intents.unknown = true,
        }
    }
    intents
}

fn resource_defaults(document: &Document, resources: Option<&Dictionary>) -> Defaults {
    let Some(resources) = resources else {
        return Defaults::default();
    };
    let Some(Object::Dictionary(spaces)) = resources
        .get(b"ColorSpace")
        .and_then(|value| resolve(document, value))
    else {
        return Defaults::default();
    };
    let present = |key: &[u8]| {
        spaces
            .get(key)
            .is_some_and(|value| !matches!(resolve(document, value), None | Some(Object::Null)))
    };
    Defaults {
        rgb: present(b"DefaultRGB"),
        cmyk: present(b"DefaultCMYK"),
        gray: present(b"DefaultGray"),
    }
}

struct Checker<'a> {
    document: &'a Document,
    part: &'a [u8],
    intents: Intents,
    findings: Vec<Finding>,
    seen_objects: BTreeSet<ObjectId>,
    budget: usize,
}

impl Checker<'_> {
    fn push(&mut self, detail: String) {
        self.findings.push(Finding {
            check: "pdfa-indexed-base",
            clause: clause(self.part),
            detail,
        });
    }

    fn allowed(&self, space: Space, defaults: Defaults) -> bool {
        match space {
            Space::Rgb => defaults.rgb || self.intents.rgb || self.intents.unknown,
            Space::Cmyk => defaults.cmyk || self.intents.cmyk || self.intents.unknown,
            Space::Gray => {
                defaults.gray || self.intents.any || self.intents.gray || self.intents.unknown
            }
        }
    }

    fn check_space(&mut self, value: &Object, where_: &str, defaults: Defaults) {
        let Some(Object::Array(items)) = resolve(self.document, value) else {
            return;
        };
        let Some(first) = items
            .first()
            .and_then(|item| resolve_name(self.document, item))
        else {
            return;
        };
        if first != b"Indexed" {
            return;
        }
        let Some(base) = items.get(1).and_then(|item| resolve(self.document, item)) else {
            return;
        };
        let base_name = match &base {
            Object::Name(name) => Some(name.clone()),
            Object::Array(base_items) => base_items
                .first()
                .and_then(|item| resolve_name(self.document, item)),
            _ => None,
        };
        match base_name.as_deref() {
            Some(b"Indexed") => self.push(format!(
                "{where_} is an Indexed colour space whose base is another Indexed colour space; {} forbids an Indexed base",
                label(self.part)
            )),
            Some(b"Pattern") => self.push(format!(
                "{where_} is an Indexed colour space whose base is a Pattern colour space; {} forbids a Pattern base",
                label(self.part)
            )),
            Some(b"DeviceRGB") if !self.allowed(Space::Rgb, defaults) => self.push(format!(
                "{where_} is an Indexed colour space with a DeviceRGB base and no RGB output intent or DefaultRGB colour space; {} requires a calibrated base",
                label(self.part)
            )),
            Some(b"DeviceCMYK") if !self.allowed(Space::Cmyk, defaults) => self.push(format!(
                "{where_} is an Indexed colour space with a DeviceCMYK base and no CMYK output intent or DefaultCMYK colour space; {} requires a calibrated base",
                label(self.part)
            )),
            Some(b"DeviceGray") if !self.allowed(Space::Gray, defaults) => self.push(format!(
                "{where_} is an Indexed colour space with a DeviceGray base and no output intent or DefaultGray colour space; {} requires a calibrated base",
                label(self.part)
            )),
            _ => {}
        }
    }

    fn resources(&mut self, resources: &Dictionary, depth: usize) {
        if depth > MAX_RESOURCE_DEPTH || self.budget == 0 {
            return;
        }
        self.budget -= 1;
        let defaults = resource_defaults(self.document, Some(resources));
        if let Some(spaces) = resources
            .get(b"ColorSpace")
            .and_then(|value| resolve_dict(self.document, value))
        {
            for (name, value) in spaces.iter() {
                if self.budget == 0 {
                    break;
                }
                if let Object::Reference(id) = value
                    && !self.seen_objects.insert(*id)
                {
                    continue;
                }
                self.budget -= 1;
                self.check_space(
                    value,
                    &format!("resource colour space `/{}`", String::from_utf8_lossy(name)),
                    defaults,
                );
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
                let Some(shading) = resolve_dict(self.document, value) else {
                    continue;
                };
                if let Some(color_space) = shading.get(b"ColorSpace") {
                    self.check_space(
                        color_space,
                        &format!("shading `/{}`", String::from_utf8_lossy(name)),
                        defaults,
                    );
                }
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
                if let Object::Reference(id) = value
                    && !self.seen_objects.insert(*id)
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
                match subtype.as_deref() {
                    Some(b"Image") => {
                        if let Some(color_space) = stream.dict().get(b"ColorSpace") {
                            self.check_space(
                                color_space,
                                &format!("Image XObject `/{}`", String::from_utf8_lossy(name)),
                                defaults,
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
    }
}

/// Run the Indexed base clause for the PDF/A part named by `part`.
pub(crate) fn indexed_base_rules(document: &Document, part: &[u8]) -> Vec<Finding> {
    let Ok(pages) = document.pages() else {
        return Vec::new();
    };
    let mut checker = Checker {
        document,
        part,
        intents: output_intents(document),
        findings: Vec::new(),
        seen_objects: BTreeSet::new(),
        budget: MAX_RESOURCE_DICTIONARIES,
    };
    for page in &pages {
        if let Some(resources) = page.resources.as_ref() {
            checker.resources(resources, 0);
        }
    }
    checker.findings
}
