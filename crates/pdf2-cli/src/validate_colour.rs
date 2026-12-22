//! PDF/A device colour-space clauses (ISO 19005-1 §6.2.3.3; ISO 19005-2/3/4
//! §6.2.4.3).
//!
//! The check scans page and Form XObject content streams for device colour
//! operators (`rg`/`RG`, `k`/`K`, `g`/`G` and `cs`/`CS` naming a device space),
//! bounded by a token budget and a visited-XObject set. A use is permitted when
//! the resource scope sets the matching Default colour space, when a PDF/A
//! OutputIntent carries the matching destination profile, or — for PDF/A-4 —
//! when the current transparency blending space is device-independent.

use pdf2::{Dictionary, Document, Object, ObjectId, Parser, Stream, Token};
use std::collections::BTreeSet;

use crate::validate::Finding;

const MAX_OUTPUT_INTENTS: usize = 64;
const MAX_XOBJECT_DEPTH: usize = 16;
const MAX_XOBJECTS: usize = 1024;
const MAX_CONTENT_TOKENS: usize = 1_000_000;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Space {
    Rgb,
    Cmyk,
    Gray,
}

#[derive(Clone, Copy, Default)]
struct Defaults {
    rgb: bool,
    cmyk: bool,
    gray: bool,
}

#[derive(Clone, Copy, Default)]
struct Usage {
    rgb: bool,
    cmyk: bool,
    gray: bool,
}

impl Usage {
    fn mark(&mut self, space: Space) {
        match space {
            Space::Rgb => self.rgb = true,
            Space::Cmyk => self.cmyk = true,
            Space::Gray => self.gray = true,
        }
    }
}

#[derive(Clone, Copy, Default)]
struct Intents {
    rgb: bool,
    cmyk: bool,
    any: bool,
    unknown_profile: bool,
}

fn clause(part: &[u8]) -> &'static str {
    if part == b"1" { "6.2.3.3" } else { "6.2.4.3" }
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

/// The colour space an ICC profile stream describes, from `/N` or the ICC
/// header when `/N` is absent.
fn profile_space(document: &Document, stream: &Stream) -> Option<Space> {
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
            Some(Space::Gray) => {}
            None => intents.unknown_profile = true,
        }
    }
    intents
}

fn resource_defaults(document: &Document, resources: Option<&Dictionary>, part: &[u8]) -> Defaults {
    if part == b"1" {
        return Defaults::default();
    }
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

/// A device-independent colour space's kind when it is one, from a resource
/// colour-space value or a transparency group `/CS`.
fn independent_space(document: &Document, object: &Object) -> Option<Space> {
    match resolve(document, object)? {
        Object::Name(name) => match name.as_slice() {
            b"CalRGB" => Some(Space::Rgb),
            b"CalGray" => Some(Space::Gray),
            _ => None,
        },
        Object::Array(items) => {
            let first = items
                .first()
                .and_then(|item| resolve_name(document, item))?;
            match first.as_slice() {
                b"CalRGB" => Some(Space::Rgb),
                b"CalGray" => Some(Space::Gray),
                b"ICCBased" => {
                    let Object::Stream(stream) =
                        items.get(1).and_then(|item| resolve(document, item))?
                    else {
                        return None;
                    };
                    profile_space(document, &stream)
                }
                _ => None,
            }
        }
        _ => None,
    }
}

fn group_blend_space(document: &Document, dict: &Dictionary) -> Option<Space> {
    let group = dict
        .get(b"Group")
        .and_then(|value| resolve_dict(document, value))?;
    let subtype = group
        .get(b"S")
        .and_then(|value| resolve_name(document, value));
    if subtype.as_deref() != Some(b"Transparency") {
        return None;
    }
    group
        .get(b"CS")
        .and_then(|value| independent_space(document, value))
}

fn selected_space(
    document: &Document,
    resources: Option<&Dictionary>,
    name: &[u8],
) -> Option<Space> {
    match name {
        b"DeviceRGB" => return Some(Space::Rgb),
        b"DeviceCMYK" => return Some(Space::Cmyk),
        b"DeviceGray" => return Some(Space::Gray),
        _ => {}
    }
    let resources = resources?;
    let Object::Dictionary(spaces) = resources
        .get(b"ColorSpace")
        .and_then(|value| resolve(document, value))?
    else {
        return None;
    };
    let value = spaces.get(name)?;
    match resolve(document, value)? {
        Object::Name(name) => match name.as_slice() {
            b"DeviceRGB" => Some(Space::Rgb),
            b"DeviceCMYK" => Some(Space::Cmyk),
            b"DeviceGray" => Some(Space::Gray),
            _ => None,
        },
        _ => None,
    }
}

fn scan_content(
    document: &Document,
    content: &[u8],
    resources: Option<&Dictionary>,
    usage: &mut Usage,
) {
    let mut parser = Parser::new(content);
    let mut last_name: Option<Vec<u8>> = None;
    let mut tokens = 0_usize;
    loop {
        if tokens >= MAX_CONTENT_TOKENS {
            break;
        }
        tokens += 1;
        let Ok(token) = parser.next_token() else {
            break;
        };
        match token {
            Token::Eof => break,
            Token::Name(name) => last_name = Some(name),
            Token::Keyword(keyword) => {
                match keyword.as_slice() {
                    b"BI" => {
                        if !crate::inspect_inline::skip_inline_image(&mut parser) {
                            break;
                        }
                    }
                    b"rg" | b"RG" => usage.mark(Space::Rgb),
                    b"k" | b"K" => usage.mark(Space::Cmyk),
                    b"g" | b"G" => usage.mark(Space::Gray),
                    b"cs" | b"CS" => {
                        if let Some(name) = last_name.as_deref()
                            && let Some(space) = selected_space(document, resources, name)
                        {
                            usage.mark(space);
                        }
                    }
                    _ => {}
                }
                last_name = None;
            }
            _ => last_name = None,
        }
    }
}

struct Checker<'a> {
    document: &'a Document,
    part: &'a [u8],
    intents: Intents,
    findings: Vec<Finding>,
    seen_xobjects: BTreeSet<ObjectId>,
    budget: usize,
}

impl Checker<'_> {
    fn allowed(&self, space: Space, defaults: Defaults, blend: Option<Space>) -> bool {
        match space {
            Space::Rgb => {
                defaults.rgb
                    || self.intents.rgb
                    || self.intents.unknown_profile
                    || (self.part == b"4" && blend == Some(Space::Rgb))
            }
            Space::Cmyk => {
                defaults.cmyk
                    || self.intents.cmyk
                    || self.intents.unknown_profile
                    || (self.part == b"4" && blend == Some(Space::Cmyk))
            }
            Space::Gray => defaults.gray || self.intents.any || self.intents.unknown_profile,
        }
    }

    fn report(&mut self, where_: &str, usage: Usage, defaults: Defaults, blend: Option<Space>) {
        for (space, used, name) in [
            (Space::Rgb, usage.rgb, "DeviceRGB"),
            (Space::Cmyk, usage.cmyk, "DeviceCMYK"),
            (Space::Gray, usage.gray, "DeviceGray"),
        ] {
            if !used || self.allowed(space, defaults, blend) {
                continue;
            }
            let detail = match (self.part, space) {
                (b"1", Space::Rgb) => format!(
                    "{where_} uses {name} without a PDF/A-1 OutputIntent whose /DestOutputProfile is RGB"
                ),
                (b"1", Space::Cmyk) => format!(
                    "{where_} uses {name} without a PDF/A-1 OutputIntent whose /DestOutputProfile is CMYK"
                ),
                (b"1", Space::Gray) => {
                    format!("{where_} uses {name} without a PDF/A-1 OutputIntent")
                }
                (_, Space::Rgb) => format!(
                    "{where_} uses {name} without a DefaultRGB colour space, an RGB output intent or an RGB transparency blending space"
                ),
                (_, Space::Cmyk) => format!(
                    "{where_} uses {name} without a DefaultCMYK colour space, a CMYK output intent or a CMYK transparency blending space"
                ),
                (_, Space::Gray) => format!(
                    "{where_} uses {name} without a DefaultGray colour space or a PDF/A OutputIntent"
                ),
            };
            self.findings.push(Finding {
                check: "pdfa-device-colour",
                clause: clause(self.part),
                detail: format!(
                    "{detail}; {} requires device colours to be calibrated",
                    label(self.part)
                ),
            });
        }
    }

    fn walk_resources(
        &mut self,
        resources: &Dictionary,
        defaults: Defaults,
        blend: Option<Space>,
        depth: usize,
    ) {
        if depth > MAX_XOBJECT_DEPTH || self.budget == 0 {
            return;
        }
        let Some(xobjects) = resources
            .get(b"XObject")
            .and_then(|value| resolve_dict(self.document, value))
        else {
            return;
        };
        for (name, value) in xobjects.iter() {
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
            if subtype.as_deref() != Some(b"Form") {
                continue;
            }
            let child_resources = stream
                .dict()
                .get(b"Resources")
                .and_then(|value| resolve_dict(self.document, value));
            let child_defaults = match &child_resources {
                Some(child) => resource_defaults(self.document, Some(child), self.part),
                None => defaults,
            };
            let child_blend = if self.part == b"4" {
                group_blend_space(self.document, stream.dict()).or(blend)
            } else {
                None
            };
            if let Ok(content) = self.document.decode_stream(&stream) {
                let mut usage = Usage::default();
                scan_content(
                    self.document,
                    &content,
                    child_resources.as_ref().or(Some(resources)),
                    &mut usage,
                );
                self.report(
                    &format!("Form XObject /{}", String::from_utf8_lossy(name)),
                    usage,
                    child_defaults,
                    child_blend,
                );
            }
            if let Some(child) = child_resources {
                self.walk_resources(&child, child_defaults, child_blend, depth + 1);
            }
        }
    }
}

/// Run the device colour-space clause for the PDF/A part named by `part`.
pub(crate) fn device_colour_rules(document: &Document, part: &[u8]) -> Vec<Finding> {
    let Ok(pages) = document.pages() else {
        return Vec::new();
    };
    let mut checker = Checker {
        document,
        part,
        intents: output_intents(document),
        findings: Vec::new(),
        seen_xobjects: BTreeSet::new(),
        budget: MAX_XOBJECTS,
    };
    for (index, page) in pages.iter().enumerate() {
        let page_dict = page.id.and_then(|id| match document.get_object(id) {
            Ok(Object::Dictionary(dict)) => Some(dict),
            _ => None,
        });
        let blend = if part == b"4" {
            page_dict
                .as_ref()
                .and_then(|dict| group_blend_space(document, dict))
        } else {
            None
        };
        let defaults = resource_defaults(document, page.resources.as_ref(), part);
        let mut usage = Usage::default();
        if let Ok(content) = document.page_content(page) {
            scan_content(document, &content, page.resources.as_ref(), &mut usage);
        }
        checker.report(&format!("page {index}"), usage, defaults, blend);
        if let Some(resources) = page.resources.as_ref() {
            checker.walk_resources(resources, defaults, blend, 0);
        }
    }
    checker.findings
}
