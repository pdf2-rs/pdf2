//! PDF/A-4 ICCBased profile-identity clause (ISO 19005-4 §6.2.4.2-3): a CMYK
//! destination profile used by an ICCBased colour space shall not be identical
//! to the profile of the PDF/A OutputIntent or the current transparency
//! blending colour space.
//!
//! The resource walk mirrors `validate_icc.rs`: a depth cap, a dictionary
//! budget, visited-object sets and a decoded-byte budget bound every decode.
//! Identical profiles are recognised by the same indirect stream object or by
//! equal decoded profile bytes, bounded by the document's decoded limit.

use pdf2::{Dictionary, Document, Object, ObjectId};
use std::collections::BTreeSet;

use crate::validate::Finding;

const MAX_RESOURCE_DEPTH: usize = 16;
const MAX_RESOURCE_DICTIONARIES: usize = 1024;
const MAX_COLOUR_SPACE_DEPTH: usize = 16;
const MAX_OUTPUT_INTENTS: usize = 64;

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

#[derive(Clone)]
struct Profile {
    id: Option<ObjectId>,
    bytes: Vec<u8>,
    cmyk_destination: bool,
}

impl Profile {
    fn identical(&self, other: &Profile) -> bool {
        (self.id.is_some() && self.id == other.id)
            || (!self.bytes.is_empty() && self.bytes == other.bytes)
    }
}

struct Walker<'a> {
    document: &'a Document,
    findings: Vec<Finding>,
    seen_objects: BTreeSet<ObjectId>,
    seen_spaces: BTreeSet<ObjectId>,
    seen_profiles: BTreeSet<ObjectId>,
    output_profiles: Vec<Profile>,
    budget: usize,
    document_limit: usize,
    decode_budget: usize,
}

impl Walker<'_> {
    fn push(&mut self, detail: String) {
        self.findings.push(Finding {
            check: "pdfa-icc-identity",
            clause: "6.2.4.2",
            detail,
        });
    }

    fn load_profile(&mut self, object: &Object) -> Option<Profile> {
        let id = match object {
            Object::Reference(id) => Some(*id),
            _ => None,
        };
        let Object::Stream(stream) = resolve(self.document, object)? else {
            return None;
        };
        let mut bytes = Vec::new();
        if self.decode_budget > 0 {
            let per_stream = self.decode_budget.min(self.document_limit);
            self.document.set_decoded_limit(per_stream);
            let decoded = self.document.decode_stream(&stream);
            self.document.set_decoded_limit(self.document_limit);
            match decoded {
                Ok(decoded) => {
                    self.decode_budget = self.decode_budget.saturating_sub(decoded.len());
                    bytes = decoded;
                }
                Err(_) => self.decode_budget = 0,
            }
        }
        let cmyk_destination = bytes.len() >= 40
            && &bytes[36..40] == b"acsp"
            && &bytes[12..16] == b"prtr"
            && &bytes[16..20] == b"CMYK";
        Some(Profile {
            id,
            bytes,
            cmyk_destination,
        })
    }

    fn load_output_intents(&mut self) {
        let Ok(catalog) = self.document.catalog_dict() else {
            return;
        };
        let Some(intents) = catalog.get(b"OutputIntents") else {
            return;
        };
        let Some(Object::Array(intents)) = resolve(self.document, intents) else {
            return;
        };
        for intent in intents.iter().take(MAX_OUTPUT_INTENTS) {
            let Some(intent) = resolve_dict(self.document, intent) else {
                continue;
            };
            let Some(profile) = intent.get(b"DestOutputProfile") else {
                continue;
            };
            if let Some(profile) = self.load_profile(profile)
                && profile.cmyk_destination
            {
                self.output_profiles.push(profile);
            }
        }
    }

    fn blending_profile(&mut self, dict: &Dictionary) -> Option<Profile> {
        let group = dict
            .get(b"Group")
            .and_then(|value| resolve_dict(self.document, value))?;
        let is_transparency = group
            .get(b"S")
            .and_then(|value| resolve_name(self.document, value))
            .as_deref()
            == Some(b"Transparency");
        if !is_transparency {
            return None;
        }
        let space = group.get(b"CS")?;
        let resolved = resolve(self.document, space)?;
        let Object::Array(items) = resolved else {
            return None;
        };
        let kind = items
            .first()
            .and_then(|item| resolve_name(self.document, item))?;
        if kind != b"ICCBased" {
            return None;
        }
        let profile = items.get(1)?;
        self.load_profile(profile)
    }

    fn resources(&mut self, resources: &Dictionary, blend: Option<Profile>, depth: usize) {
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
                    blend.clone(),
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
                        if let Some(space) = stream.dict().get(b"ColorSpace") {
                            let where_ = format!(
                                "Image XObject `/{}` /ColorSpace",
                                String::from_utf8_lossy(name)
                            );
                            self.space(space, &where_, blend.clone(), 0);
                        }
                    }
                    Some(b"Form") => {
                        let child_blend = if stream.dict().contains_key(b"Group") {
                            self.blending_profile(stream.dict())
                        } else {
                            blend.clone()
                        };
                        if let Some(child) = stream
                            .dict()
                            .get(b"Resources")
                            .and_then(|value| resolve_dict(self.document, value))
                        {
                            self.resources(&child, child_blend, depth + 1);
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
                if let Object::Reference(id) = value
                    && !self.seen_objects.insert(*id)
                {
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
                    let where_ =
                        format!("Shading `/{}` /ColorSpace", String::from_utf8_lossy(name));
                    self.space(space, &where_, blend.clone(), 0);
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
                if let Object::Reference(id) = value
                    && !self.seen_objects.insert(*id)
                {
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
                        let where_ = format!(
                            "Pattern `/{}` shading /ColorSpace",
                            String::from_utf8_lossy(name)
                        );
                        self.space(space, &where_, blend.clone(), 0);
                    }
                }
            }
        }
    }

    fn space(&mut self, object: &Object, where_: &str, blend: Option<Profile>, depth: usize) {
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
            Some(b"ICCBased") => self.icc_based(&items, where_, blend),
            Some(b"Separation") | Some(b"DeviceN") => {
                if let Some(alternate) = items.get(2) {
                    self.space(alternate, where_, blend, depth + 1);
                }
            }
            Some(b"Indexed") | Some(b"Pattern") => {
                if let Some(base) = items.get(1) {
                    self.space(base, where_, blend, depth + 1);
                }
            }
            _ => {}
        }
    }

    fn icc_based(&mut self, items: &[Object], where_: &str, blend: Option<Profile>) {
        let Some(profile_object) = items.get(1) else {
            return;
        };
        if let Object::Reference(id) = profile_object
            && !self.seen_profiles.insert(*id)
        {
            return;
        }
        let Some(profile) = self.load_profile(profile_object) else {
            return;
        };
        if !profile.cmyk_destination {
            return;
        }
        if self
            .output_profiles
            .iter()
            .any(|output| output.identical(&profile))
        {
            self.push(format!(
                "ICCBased colour space {where_} uses a CMYK destination profile identical to the PDF/A OutputIntent /DestOutputProfile"
            ));
        }
        if let Some(blend) = blend
            && blend.identical(&profile)
        {
            self.push(format!(
                "ICCBased colour space {where_} uses a CMYK destination profile identical to the current transparency blending colour space"
            ));
        }
    }
}

/// Run the PDF/A-4 ICCBased profile-identity clause.
pub(crate) fn icc_identity_rules(document: &Document, part: &[u8]) -> Vec<Finding> {
    if part != b"4" {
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
        seen_profiles: BTreeSet::new(),
        output_profiles: Vec::new(),
        budget: MAX_RESOURCE_DICTIONARIES,
        document_limit: document.decoded_limit(),
        decode_budget: document.decoded_limit(),
    };
    walker.load_output_intents();
    for page in &pages {
        let blend = page
            .id
            .and_then(|id| match document.get_object(id) {
                Ok(Object::Dictionary(dict)) => Some(dict),
                _ => None,
            })
            .and_then(|dict| walker.blending_profile(&dict));
        if let Some(resources) = page.resources.as_ref() {
            walker.resources(resources, blend, 0);
        }
    }
    walker.findings
}
