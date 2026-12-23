//! PDF/A image device colour-space clauses (ISO 19005-1 §6.2.3.3; ISO
//! 19005-2/3/4 §6.2.4.3).
//!
//! Device colour spaces used by image XObjects and inline images follow the
//! part's uncalibrated device-colour rule: the resource scope's matching
//! Default colour space or a PDF/A OutputIntent whose destination profile is
//! in the same colour family must define them. Image masks carry no colour
//! space and are skipped.

use pdf2::{Dictionary, Document, Object, ObjectId, Parser, Token};
use std::collections::BTreeSet;

use crate::validate::Finding;

const MAX_OUTPUT_INTENTS: usize = 64;
const MAX_RESOURCE_DEPTH: usize = 16;
const MAX_RESOURCE_DICTIONARIES: usize = 1024;
const MAX_CONTENT_TOKENS: usize = 1_000_000;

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

fn device_space(name: &[u8]) -> Option<Space> {
    match name {
        b"DeviceRGB" | b"RGB" => Some(Space::Rgb),
        b"DeviceCMYK" | b"CMYK" => Some(Space::Cmyk),
        b"DeviceGray" | b"G" => Some(Space::Gray),
        _ => None,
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
    fn allowed(&self, space: Space, defaults: Defaults) -> bool {
        match space {
            Space::Rgb => defaults.rgb || self.intents.rgb || self.intents.unknown,
            Space::Cmyk => defaults.cmyk || self.intents.cmyk || self.intents.unknown,
            Space::Gray => {
                defaults.gray || self.intents.any || self.intents.gray || self.intents.unknown
            }
        }
    }

    fn report(&mut self, space: Space, defaults: Defaults, where_: &str) {
        if self.allowed(space, defaults) {
            return;
        }
        let name = match space {
            Space::Rgb => "DeviceRGB",
            Space::Cmyk => "DeviceCMYK",
            Space::Gray => "DeviceGray",
        };
        self.findings.push(Finding {
            check: "pdfa-image-colour",
            clause: clause(self.part),
            detail: format!(
                "{where_} uses {name} without a matching Default colour space or {} OutputIntent",
                label(self.part)
            ),
        });
    }

    fn check_color_space(&mut self, object: &Object, defaults: Defaults, where_: &str) {
        match resolve(self.document, object) {
            Some(Object::Name(name)) => {
                if let Some(space) = device_space(&name) {
                    self.report(space, defaults, where_);
                }
            }
            Some(Object::Array(items)) => {
                if let Some(first) = items
                    .first()
                    .and_then(|item| resolve_name(self.document, item))
                    && let Some(space) = device_space(&first)
                {
                    self.report(space, defaults, where_);
                }
            }
            _ => {}
        }
    }

    fn check_inline_content(&mut self, content: &[u8], defaults: Defaults, where_: &str) {
        let mut parser = Parser::new(content);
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
                Token::Keyword(keyword) if keyword == b"BI" => {
                    if let Some((dict, _)) = crate::inspect_inline::read_inline_image(&mut parser) {
                        if dict.get(b"ImageMask").is_some_and(|value| {
                            matches!(resolve(self.document, value), Some(Object::Boolean(true)))
                        }) {
                            continue;
                        }
                        if let Some(color_space) = dict.get(b"ColorSpace") {
                            self.check_color_space(
                                color_space,
                                defaults,
                                &format!("{where_} inline image"),
                            );
                        }
                    } else {
                        break;
                    }
                }
                _ => {}
            }
        }
    }

    fn resources(&mut self, resources: &Dictionary, depth: usize) {
        if depth > MAX_RESOURCE_DEPTH || self.budget == 0 {
            return;
        }
        self.budget -= 1;
        let defaults = resource_defaults(self.document, Some(resources));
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
            match subtype.as_deref() {
                Some(b"Image") => {
                    let mask = stream.dict().get(b"ImageMask").is_some_and(|value| {
                        matches!(resolve(self.document, value), Some(Object::Boolean(true)))
                    });
                    if !mask && let Some(color_space) = stream.dict().get(b"ColorSpace") {
                        self.check_color_space(
                            color_space,
                            defaults,
                            &format!("Image XObject `/{}`", String::from_utf8_lossy(name)),
                        );
                    }
                }
                Some(b"Form") => {
                    if let Ok(content) = self.document.decode_stream(&stream) {
                        self.check_inline_content(
                            &content,
                            defaults,
                            &format!("Form XObject `/{}`", String::from_utf8_lossy(name)),
                        );
                    }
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

/// Run the image device colour-space clause for the PDF/A part named by
/// `part`.
pub(crate) fn image_colour_rules(document: &Document, part: &[u8]) -> Vec<Finding> {
    let Ok(pages) = document.pages() else {
        return Vec::new();
    };
    let mut checker = Checker {
        document,
        part,
        intents: output_intents(document),
        findings: Vec::new(),
        seen_xobjects: BTreeSet::new(),
        budget: MAX_RESOURCE_DICTIONARIES,
    };
    for (index, page) in pages.iter().enumerate() {
        let defaults = resource_defaults(document, page.resources.as_ref());
        if let Ok(content) = document.page_content(page) {
            checker.check_inline_content(&content, defaults, &format!("page {index}"));
        }
        if let Some(resources) = page.resources.as_ref() {
            checker.resources(resources, 0);
        }
    }
    checker.findings
}
