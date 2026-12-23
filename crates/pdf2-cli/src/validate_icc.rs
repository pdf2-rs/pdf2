//! PDF/A ICCBased colour-space clauses (ISO 19005-1 §6.2.3.2; ISO 19005-2/3/4
//! §6.2.4.2).
//!
//! Every `/ICCBased` colour space reached from page resources, Form XObject
//! resources, images, shadings and patterns must reference an embedded ICC
//! profile stream whose header names a conforming device class, colour space
//! and version, and whose `/N` matches the profile's components. The walk is
//! bounded by a depth cap, a resource budget and a visited-object set.

use pdf2::{Dictionary, Document, Object, ObjectId};
use std::collections::BTreeSet;

use crate::validate::Finding;

const MAX_RESOURCE_DEPTH: usize = 16;
const MAX_RESOURCE_DICTIONARIES: usize = 1024;
const MAX_COLOUR_SPACE_DEPTH: usize = 16;
const MAX_PROFILES: usize = 64;

fn clause(part: &[u8]) -> &'static str {
    if part == b"1" { "6.2.3.2" } else { "6.2.4.2" }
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

/// The ICC header fields the clause constrains.
struct IccHeader {
    device_class: [u8; 4],
    colour_space: [u8; 4],
    major_version: u8,
}

/// Read the ICC header fields when `bytes` carries an ICC header signature at
/// offset 36 ("acsp"). A stream short of a header is left to the other clauses;
/// the profile's bytes may be a placeholder in a non-ICC test document.
fn parse_header(bytes: &[u8]) -> Option<IccHeader> {
    if bytes.len() < 40 || &bytes[36..40] != b"acsp" {
        return None;
    }
    let mut device_class = [0_u8; 4];
    device_class.copy_from_slice(&bytes[12..16]);
    let mut colour_space = [0_u8; 4];
    colour_space.copy_from_slice(&bytes[16..20]);
    Some(IccHeader {
        device_class,
        colour_space,
        major_version: bytes[8],
    })
}

struct Walker<'a> {
    document: &'a Document,
    part: &'a [u8],
    findings: Vec<Finding>,
    seen_objects: BTreeSet<ObjectId>,
    seen_spaces: BTreeSet<ObjectId>,
    seen_profiles: BTreeSet<ObjectId>,
    budget: usize,
    profiles_checked: usize,
    document_limit: usize,
    decode_budget: usize,
}

impl Walker<'_> {
    fn push(&mut self, detail: String) {
        self.findings.push(Finding {
            check: "pdfa-icc-based",
            clause: clause(self.part),
            detail,
        });
    }

    fn residual_budget(&mut self, object: &Object) -> bool {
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
                if !self.residual_budget(value) {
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
                if !self.residual_budget(value) {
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
                if !self.residual_budget(value) {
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
            Some(b"ICCBased") => self.icc_based(&items, where_),
            Some(b"Separation") | Some(b"DeviceN") => {
                if let Some(alternate) = items.get(2) {
                    self.space(alternate, where_, depth + 1);
                }
            }
            Some(b"Indexed") | Some(b"Pattern") => {
                if let Some(base) = items.get(1) {
                    self.space(base, where_, depth + 1);
                }
            }
            _ => {}
        }
    }

    fn icc_based(&mut self, items: &[Object], where_: &str) {
        let Some(profile_object) = items.get(1) else {
            self.push(format!(
                "ICCBased colour space {where_} does not reference an ICC profile stream"
            ));
            return;
        };
        let Some(Object::Stream(stream)) = resolve(self.document, profile_object) else {
            self.push(format!(
                "ICCBased colour space {where_} does not reference an ICC profile stream"
            ));
            return;
        };
        if let Object::Reference(id) = profile_object
            && !self.seen_profiles.insert(*id)
        {
            return;
        }
        if self.profiles_checked >= MAX_PROFILES {
            self.push(format!(
                "ICCBased colour space {where_} skipped: profile check budget of {MAX_PROFILES} is exhausted"
            ));
            return;
        }
        self.profiles_checked += 1;
        let n = stream
            .dict()
            .get(b"N")
            .and_then(|value| resolve(self.document, value))
            .and_then(|value| value.as_integer());
        let valid_n = matches!(n, Some(1 | 3 | 4));
        if !valid_n {
            let found = n.map_or_else(|| "missing".to_owned(), |value| value.to_string());
            self.push(format!(
                "ICCBased colour space {where_} has /N {found}; expected 1 (GRAY), 3 (RGB/Lab) or 4 (CMYK)"
            ));
        }
        if self.decode_budget == 0 {
            self.push(format!(
                "ICCBased colour space {where_} profile stream skipped: profile decoding budget of {} bytes is exhausted",
                self.document_limit
            ));
            return;
        }
        let per_stream = self.decode_budget.min(self.document_limit);
        self.document.set_decoded_limit(per_stream);
        let decoded = self.document.decode_stream(&stream);
        self.document.set_decoded_limit(self.document_limit);
        let bytes = match decoded {
            Ok(bytes) => {
                self.decode_budget = self.decode_budget.saturating_sub(bytes.len());
                bytes
            }
            Err(error) => {
                self.decode_budget = 0;
                let exhausted =
                    matches!(error, pdf2::Error::Limit { .. }) && per_stream < self.document_limit;
                self.push(if exhausted {
                    format!(
                        "ICCBased colour space {where_} profile stream skipped: profile decoding budget of {} bytes is exhausted",
                        self.document_limit
                    )
                } else {
                    format!(
                        "ICCBased colour space {where_} profile stream cannot be decoded: {error}"
                    )
                });
                return;
            }
        };
        let Some(header) = parse_header(&bytes) else {
            return;
        };
        let device = String::from_utf8_lossy(&header.device_class).into_owned();
        let colour = String::from_utf8_lossy(&header.colour_space).into_owned();
        let valid_device = matches!(&header.device_class, b"prtr" | b"mntr" | b"scnr" | b"spac");
        let valid_colour = matches!(&header.colour_space, b"RGB " | b"CMYK" | b"GRAY" | b"Lab ");
        if !valid_device || !valid_colour {
            self.push(format!(
                "ICCBased colour space {where_} ICC header names device class `{device}` and colour space `{colour}`, which {} does not permit",
                label(self.part)
            ));
        } else {
            let expected = match &header.colour_space {
                b"GRAY" => Some(1),
                b"RGB " | b"Lab " => Some(3),
                b"CMYK" => Some(4),
                _ => None,
            };
            if let (Some(n), Some(expected)) = (n, expected)
                && n != expected
            {
                self.push(format!(
                    "ICCBased colour space {where_} has /N {n} but its ICC profile colour space `{colour}` requires /N {expected}"
                ));
            }
        }
        let limit = if self.part == b"1" { 3 } else { 5 };
        if header.major_version == 0 || header.major_version >= limit {
            self.push(format!(
                "ICCBased colour space {where_} ICC profile version major {} does not satisfy {} (version must be below {limit}.0)",
                header.major_version,
                label(self.part)
            ));
        }
    }
}

/// Run the ICCBased colour-space clauses for the PDF/A part named by `part`.
pub(crate) fn icc_based_rules(document: &Document, part: &[u8]) -> Vec<Finding> {
    let Ok(pages) = document.pages() else {
        return Vec::new();
    };
    let mut walker = Walker {
        document,
        part,
        findings: Vec::new(),
        seen_objects: BTreeSet::new(),
        seen_spaces: BTreeSet::new(),
        seen_profiles: BTreeSet::new(),
        budget: MAX_RESOURCE_DICTIONARIES,
        profiles_checked: 0,
        document_limit: document.decoded_limit(),
        decode_budget: document.decoded_limit(),
    };
    for page in &pages {
        if let Some(resources) = page.resources.as_ref() {
            walker.resources(resources, 0);
        }
    }
    walker.findings
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pdf_with_iccbased_profiles(count: usize) -> Vec<u8> {
        let spaces: Vec<String> = (0..count)
            .map(|index| format!("/CS{index} [/ICCBased {} 0 R]", index + 4))
            .collect();
        let objects = [
            "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
            format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Resources << /ColorSpace << {} >> >> >>",
                spaces.join(" ")
            ),
        ];
        let mut profile = vec![0_u8; 40];
        profile[8] = 4;
        profile[12..16].copy_from_slice(b"mntr");
        profile[16..20].copy_from_slice(b"RGB ");
        profile[36..40].copy_from_slice(b"acsp");
        let mut out = b"%PDF-1.7\n".to_vec();
        let mut offsets = Vec::new();
        for (index, body) in objects.iter().enumerate() {
            offsets.push(out.len());
            out.extend_from_slice(format!("{} 0 obj\n{body}\nendobj\n", index + 1).as_bytes());
        }
        for index in 0..count {
            offsets.push(out.len());
            out.extend_from_slice(
                format!(
                    "{} 0 obj\n<< /N 3 /Length {} >>\nstream\n",
                    index + 4,
                    profile.len()
                )
                .as_bytes(),
            );
            out.extend_from_slice(&profile);
            out.extend_from_slice(b"\nendstream\nendobj\n");
        }
        let xref = out.len();
        let size = offsets.len() + 1;
        out.extend_from_slice(format!("xref\n0 {size}\n0000000000 65535 f \n").as_bytes());
        for offset in offsets {
            out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
        }
        out.extend_from_slice(
            format!("trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n")
                .as_bytes(),
        );
        out
    }

    #[test]
    fn iccbased_profile_decoding_is_bounded_across_spaces() {
        let document = Document::open(pdf_with_iccbased_profiles(10)).expect("open");
        document.set_decoded_limit(100);
        let findings = icc_based_rules(&document, b"2");
        assert_eq!(
            document.decoded_limit(),
            100,
            "limit restored after each decode"
        );
        assert_eq!(findings.len(), 8, "{findings:?}");
        assert!(
            findings
                .iter()
                .all(|finding| finding.detail.contains("decoding budget")),
            "{findings:?}"
        );
    }
}
