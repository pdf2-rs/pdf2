//! PDF/A object-model graphics clauses: transfer functions, transparency,
//! blend modes, image XObject dictionaries and Form/reference XObjects.
//!
//! The walk starts at each page's resources and follows Form XObject
//! `/Resources` with a visited set and a resource budget, so a self-referential
//! or deeply nested resource graph stops rather than hangs.

use pdf2::{Dictionary, Document, Object, ObjectId};
use std::collections::BTreeSet;

use crate::validate::Finding;

/// Resource dictionaries visited across one validation run.
const MAX_RESOURCE_DICTIONARIES: usize = 1024;
/// Maximum Form XObject resource nesting.
const MAX_RESOURCE_DEPTH: usize = 16;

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

fn resolve_real(document: &Document, object: &Object) -> Option<f64> {
    resolve(document, object)?.as_real()
}

fn is_pdfa1(part: &[u8]) -> bool {
    part == b"1"
}

fn is_pdfa4(part: &[u8]) -> bool {
    part == b"4"
}

fn postscript_clause(part: &[u8]) -> &'static str {
    if is_pdfa1(part) { "6.2.7" } else { "6.2.9" }
}

fn label(part: &[u8]) -> &'static str {
    match part {
        b"1" => "PDF/A-1",
        b"2" => "PDF/A-2",
        b"3" => "PDF/A-3",
        _ => "PDF/A-4",
    }
}

pub(crate) fn blend_name_ok(name: &[u8]) -> bool {
    matches!(
        name,
        b"Normal"
            | b"Compatible"
            | b"Multiply"
            | b"Screen"
            | b"Overlay"
            | b"Darken"
            | b"Lighten"
            | b"ColorDodge"
            | b"ColorBurn"
            | b"HardLight"
            | b"SoftLight"
            | b"Difference"
            | b"Exclusion"
            | b"Hue"
            | b"Saturation"
            | b"Color"
            | b"Luminosity"
    )
}

/// Run the graphics and XObject clauses for the PDF/A part named by `part`
/// (`b"1"`, `b"2"`, `b"3"` or `b"4"`).
pub(crate) fn object_restrictions(document: &Document, part: &[u8]) -> Vec<Finding> {
    let Ok(pages) = document.pages() else {
        return Vec::new();
    };
    let mut walker = Walker {
        document,
        part,
        findings: Vec::new(),
        seen_extgstate: BTreeSet::new(),
        seen_xobject: BTreeSet::new(),
        budget: MAX_RESOURCE_DICTIONARIES,
    };
    for (index, page) in pages.iter().enumerate() {
        if let Some(resources) = &page.resources {
            walker.resources(resources, 0);
        }
        // PDF/A-1 §6.4 forbids a page-level transparency group.
        if is_pdfa1(part)
            && let Some(id) = page.id
            && let Ok(Object::Dictionary(dict)) = document.get_object(id)
            && let Some(group) = dict.get(b"Group")
        {
            walker.check_group(group, &format!("page {index}"));
        }
    }
    walker.findings
}

struct Walker<'a> {
    document: &'a Document,
    part: &'a [u8],
    findings: Vec<Finding>,
    seen_extgstate: BTreeSet<ObjectId>,
    seen_xobject: BTreeSet<ObjectId>,
    budget: usize,
}

impl Walker<'_> {
    fn resources(&mut self, resources: &Dictionary, depth: usize) {
        if depth > MAX_RESOURCE_DEPTH || self.budget == 0 {
            return;
        }
        self.budget -= 1;
        if let Some(extgstate) = resources.get(b"ExtGState")
            && let Some(extgstate) = resolve_dict(self.document, extgstate)
        {
            for (name, value) in extgstate.iter() {
                if let Object::Reference(id) = value
                    && !self.seen_extgstate.insert(*id)
                {
                    continue;
                }
                let Some(dict) = resolve_dict(self.document, value) else {
                    continue;
                };
                let name = String::from_utf8_lossy(name);
                self.extgstate(&dict, &name);
            }
        }
        if let Some(xobjects) = resources.get(b"XObject")
            && let Some(xobjects) = resolve_dict(self.document, xobjects)
        {
            for (name, value) in xobjects.iter() {
                if let Object::Reference(id) = value
                    && !self.seen_xobject.insert(*id)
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
                let name = String::from_utf8_lossy(name);
                match subtype.as_deref() {
                    Some(b"Image") => self.image(stream.dict(), &name),
                    Some(b"Form") => {
                        self.form(stream.dict(), &name);
                        if is_pdfa1(self.part)
                            && let Some(group) = stream.dict().get(b"Group")
                        {
                            self.check_group(group, &format!("Form XObject `/{name}`"));
                        }
                        if let Some(child) = stream.dict().get(b"Resources")
                            && let Some(child) = resolve_dict(self.document, child)
                        {
                            self.resources(&child, depth + 1);
                        }
                    }
                    Some(b"Ref") => self.reference_xobject(&name),
                    Some(b"PS") if !is_pdfa4(self.part) => {
                        self.push(
                            "pdfa-postscript-xobject",
                            postscript_clause(self.part),
                            format!(
                                "XObject `/{name}` is a PostScript XObject (/Subtype /PS), which {} forbids",
                                label(self.part)
                            ),
                        );
                    }
                    _ => {}
                }
            }
        }
    }

    fn push(&mut self, check: &'static str, clause: &'static str, detail: String) {
        self.findings.push(Finding {
            check,
            clause,
            detail,
        });
    }

    fn extgstate(&mut self, dict: &Dictionary, name: &str) {
        let clause = if is_pdfa1(self.part) {
            "6.2.8"
        } else {
            "6.2.5"
        };
        if dict.contains_key(b"TR") {
            self.push(
                "pdfa-extgstate",
                clause,
                format!(
                    "ExtGState `/{name}` carries a /TR transfer function key, which {} forbids",
                    label(self.part)
                ),
            );
        }
        if let Some(tr2) = dict.get(b"TR2") {
            let is_default =
                matches!(resolve_name(self.document, tr2), Some(value) if value == b"Default");
            if !is_default {
                self.push(
                    "pdfa-extgstate",
                    clause,
                    format!("ExtGState `/{name}` has a /TR2 other than /Default"),
                );
            }
        }
        if is_pdfa1(self.part) {
            self.transparency(dict, name);
        } else {
            let key: &[u8] = if is_pdfa4(self.part) { b"HTO" } else { b"HTP" };
            if dict.contains_key(key) {
                let key = String::from_utf8_lossy(key);
                self.push(
                    "pdfa-extgstate",
                    "6.2.5",
                    format!("ExtGState `/{name}` carries the forbidden /{key} key"),
                );
            }
            let clause = if is_pdfa4(self.part) {
                "6.2.9"
            } else {
                "6.2.10"
            };
            if let Some(bm) = dict.get(b"BM") {
                self.check_blend_mode(bm, clause, &format!("ExtGState `/{name}`"));
            }
        }
    }

    fn transparency(&mut self, dict: &Dictionary, name: &str) {
        if let Some(smask) = dict.get(b"SMask") {
            let is_none =
                matches!(resolve_name(self.document, smask), Some(value) if value == b"None");
            if !is_none {
                self.push(
                    "pdfa-transparency",
                    "6.4",
                    format!("ExtGState `/{name}` has an /SMask other than /None; PDF/A-1 forbids soft masks"),
                );
            }
        }
        if let Some(bm) = dict.get(b"BM") {
            let valid = self.bm_values(bm).is_some_and(|names| {
                names
                    .iter()
                    .all(|name| matches!(name.as_slice(), b"Normal" | b"Compatible"))
            });
            if !valid {
                self.push(
                    "pdfa-transparency",
                    "6.4",
                    format!("ExtGState `/{name}` has a /BM other than /Normal or /Compatible; PDF/A-1 forbids transparency blend modes"),
                );
            }
        }
        for (key, label_key) in [(&b"CA"[..], "CA"), (&b"ca"[..], "ca")] {
            if let Some(object) = dict.get(key) {
                let value = resolve_real(self.document, object);
                if !value.is_some_and(|value| (value - 1.0).abs() < 1e-9) {
                    self.push(
                        "pdfa-transparency",
                        "6.4",
                        format!("ExtGState `/{name}` has /{label_key} other than 1.0; PDF/A-1 requires 1.0"),
                    );
                }
            }
        }
    }

    /// The blend-mode names a `/BM` value carries, or `None` when it is not a
    /// name or an array of names.
    fn bm_values(&self, object: &Object) -> Option<Vec<Vec<u8>>> {
        match resolve(self.document, object)? {
            Object::Name(name) => Some(vec![name]),
            Object::Array(items) => {
                let mut names = Vec::with_capacity(items.len());
                for item in &items {
                    match resolve(self.document, item)? {
                        Object::Name(name) => names.push(name),
                        _ => return None,
                    }
                }
                Some(names)
            }
            _ => None,
        }
    }

    fn check_blend_mode(&mut self, object: &Object, clause: &'static str, where_: &str) {
        let valid = self
            .bm_values(object)
            .is_some_and(|names| names.iter().all(|name| blend_name_ok(name)));
        if !valid {
            self.push(
                "pdfa-blend-mode",
                clause,
                format!("{where_} has a /BM value that is not a blend mode defined in ISO 32000"),
            );
        }
    }

    fn check_group(&mut self, group: &Object, where_: &str) {
        let Some(dict) = resolve_dict(self.document, group) else {
            return;
        };
        let Some(s) = dict.get(b"S") else {
            return;
        };
        if resolve_name(self.document, s).as_deref() == Some(b"Transparency") {
            self.push(
                "pdfa-transparency",
                "6.4",
                format!(
                    "{where_} has a transparency /Group (/S /Transparency), which PDF/A-1 forbids"
                ),
            );
        }
    }

    fn image(&mut self, dict: &Dictionary, name: &str) {
        let clause = if is_pdfa1(self.part) {
            "6.2.4"
        } else if is_pdfa4(self.part) {
            "6.2.7.1"
        } else {
            "6.2.8"
        };
        for (key, what) in [(b"Alternates".as_slice(), "/Alternates"), (b"OPI", "/OPI")] {
            if dict.contains_key(key) {
                self.push(
                    "pdfa-image",
                    clause,
                    format!(
                        "Image XObject `/{name}` contains {what}, which {} forbids",
                        label(self.part)
                    ),
                );
            }
        }
        if let Some(interpolate) = dict.get(b"Interpolate")
            && !matches!(
                resolve(self.document, interpolate),
                Some(Object::Boolean(false))
            )
        {
            self.push(
                "pdfa-image",
                clause,
                format!("Image XObject `/{name}` has /Interpolate other than false"),
            );
        }
        if let Some(bpc) = dict.get(b"BitsPerComponent") {
            let value = resolve(self.document, bpc).and_then(|object| object.as_integer());
            let image_mask = dict.get(b"ImageMask").is_some_and(|object| {
                matches!(resolve(self.document, object), Some(Object::Boolean(true)))
            });
            if image_mask {
                if value != Some(1) {
                    self.push(
                        "pdfa-image",
                        clause,
                        format!("image mask `/{name}` has /BitsPerComponent other than 1"),
                    );
                }
            } else {
                let allowed: &[i64] = if is_pdfa1(self.part) {
                    &[1, 2, 4, 8]
                } else {
                    &[1, 2, 4, 8, 16]
                };
                if !matches!(value, Some(value) if allowed.contains(&value)) {
                    self.push(
                        "pdfa-image",
                        clause,
                        format!(
                            "Image XObject `/{name}` has /BitsPerComponent other than {allowed:?}"
                        ),
                    );
                }
            }
        }
        if is_pdfa1(self.part) && dict.contains_key(b"SMask") {
            self.push(
                "pdfa-transparency",
                "6.4",
                format!("XObject `/{name}` contains an /SMask key; PDF/A-1 forbids it"),
            );
        }
    }

    fn form(&mut self, dict: &Dictionary, name: &str) {
        let clause = if is_pdfa1(self.part) {
            "6.2.5"
        } else if is_pdfa4(self.part) {
            "6.2.8.1"
        } else {
            "6.2.9"
        };
        if dict.contains_key(b"OPI") {
            self.push(
                "pdfa-form-xobject",
                clause,
                format!(
                    "Form XObject `/{name}` contains an /OPI key, which {} forbids",
                    label(self.part)
                ),
            );
        }
        if !is_pdfa4(self.part) {
            let subtype2_ps = dict
                .get(b"Subtype2")
                .is_some_and(|value| resolve_name(self.document, value).as_deref() == Some(b"PS"));
            if subtype2_ps || dict.contains_key(b"PS") {
                self.push(
                    "pdfa-form-xobject",
                    clause,
                    format!("Form XObject `/{name}` names a PostScript /Subtype2 or /PS key"),
                );
            }
        }
    }

    fn reference_xobject(&mut self, name: &str) {
        let clause = if is_pdfa1(self.part) {
            "6.2.6"
        } else if is_pdfa4(self.part) {
            "6.2.8.2"
        } else {
            "6.2.9"
        };
        self.push(
            "pdfa-xobject",
            clause,
            format!(
                "reference XObject `/{name}` (/Subtype /Ref) is forbidden by {}",
                label(self.part)
            ),
        );
    }
}
