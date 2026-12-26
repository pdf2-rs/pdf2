//! PDF/A extension-schema container validation (PDF/A-1 §6.7.8 and
//! PDF/A-2/3 §6.6.2.3.2–6.6.2.3.3). PDF/A-4 has no corresponding clause.

use std::collections::BTreeSet;

use pdf2::Document;
use pdf2::xmp_xml::Element;

use crate::validate::Finding;

use super::{metadata_stream_numbers, stream};

#[path = "validate_xmp_extension/descriptions.rs"]
mod descriptions;
#[path = "validate_xmp_extension/rdf.rs"]
mod rdf;
use rdf::{Entry, array_items, candidates, elements, prefix, shown, structural_attribute};

const EXTENSION: &str = "http://www.aiim.org/pdfa/ns/extension/";
const SCHEMA: &str = "http://www.aiim.org/pdfa/ns/schema#";
const PROPERTY: &str = "http://www.aiim.org/pdfa/ns/property#";
const TYPE: &str = "http://www.aiim.org/pdfa/ns/type#";
const FIELD: &str = "http://www.aiim.org/pdfa/ns/field#";
const MAX_FINDINGS: usize = 1024;
const DEFINED_TYPES: &[&str] = &[
    "Boolean",
    "Choice",
    "Date",
    "Dimensions",
    "Integer",
    "Lang Alt",
    "Locale",
    "Real",
    "MIMEType",
    "ProperName",
    "Text",
    "Thumbnail",
    "URI",
    "URL",
    "XPath",
    "AgentName",
    "RenditionClass",
    "ResourceEvent",
    "ResourceRef",
    "Version",
    "Job",
    "Rational",
    "GPSCoordinate",
    "Flash",
    "OECF/SFR",
    "CFAPattern",
    "DeviceSettings",
];

const PDFA1_CLAUSES: [&str; 19] = [
    "6.7.8-1", "6.7.8-2", "6.7.8-3", "6.7.8-4", "6.7.8-5", "6.7.8-6", "6.7.8-7", "6.7.8-8",
    "6.7.8-9", "6.7.8-10", "6.7.8-11", "6.7.8-12", "6.7.8-13", "6.7.8-14", "6.7.8-15", "6.7.8-16",
    "6.7.8-17", "6.7.8-18", "6.7.8-19",
];
const PDFA2_CLAUSES: [&str; 18] = [
    "6.6.2.3.3-1",
    "6.6.2.3.3-2",
    "6.6.2.3.3-3",
    "6.6.2.3.3-4",
    "6.6.2.3.3-5",
    "6.6.2.3.3-6",
    "6.6.2.3.3-7",
    "6.6.2.3.3-8",
    "6.6.2.3.3-9",
    "6.6.2.3.3-10",
    "6.6.2.3.3-11",
    "6.6.2.3.3-12",
    "6.6.2.3.3-13",
    "6.6.2.3.3-14",
    "6.6.2.3.3-15",
    "6.6.2.3.3-16",
    "6.6.2.3.3-17",
    "6.6.2.3.3-18",
];

#[derive(Clone, Copy)]
enum Scalar {
    Text,
    Uri,
    Prefix,
}

struct Validator<'a> {
    part: &'a [u8],
    number: u32,
    custom_types: &'a BTreeSet<String>,
    findings: Vec<Finding>,
}

impl Validator<'_> {
    fn clause(&self, rule: usize) -> &'static str {
        if self.part == b"1" {
            PDFA1_CLAUSES[rule - 1]
        } else {
            PDFA2_CLAUSES[rule - 1]
        }
    }

    fn push(&mut self, rule: usize, detail: String) {
        if self.findings.len() < MAX_FINDINGS {
            let clause = self.clause(rule);
            self.findings.push(Finding {
                check: "pdfa-xmp-extension",
                clause,
                detail,
            });
        }
    }

    fn undefined(&mut self, detail: String) {
        if self.findings.len() >= MAX_FINDINGS {
            return;
        }
        let clause = if self.part == b"1" {
            "6.7.8-1"
        } else {
            "6.6.2.3.2-1"
        };
        self.findings.push(Finding {
            check: "pdfa-xmp-extension",
            clause,
            detail,
        });
    }

    fn walk(&mut self, element: &Element<'_>) {
        if container_candidate(element.name(), element.namespace(), element.local_name()) {
            self.container(Entry::Element(element));
        }
        for attribute in element.attributes() {
            if container_candidate(
                attribute.name(),
                attribute.namespace(),
                attribute.local_name(),
            ) {
                self.container(Entry::Attribute(attribute));
            }
        }
        for child in elements(element) {
            self.walk(child);
        }
    }

    fn container<'a, 'xml>(&mut self, entry: Entry<'a, 'xml>) {
        let rule = if self.part == b"1" { 2 } else { 1 };
        if entry.namespace() != Some(EXTENSION) || prefix(entry.name()) != "pdfaExtension" {
            self.push(
                rule,
                format!(
                    "metadata stream object {} has pdfaExtension:schemas with namespace {:?} and prefix {:?}; expected {EXTENSION} and pdfaExtension",
                    self.number,
                    entry.namespace(),
                    prefix(entry.name())
                ),
            );
        }
        let Some(schemas) = array_items(entry, "Bag") else {
            self.push(
                rule,
                format!(
                    "metadata stream object {} has a pdfaExtension:schemas value that is not one rdf:Bag of embedded schema descriptions",
                    self.number
                ),
            );
            return;
        };
        for schema in schemas {
            self.schema(schema);
        }
    }

    fn field<'a, 'xml>(
        &mut self,
        description: &'a Element<'xml>,
        namespace: &str,
        expected_prefix: &str,
        local: &str,
        required: bool,
        rule: usize,
    ) -> Vec<Entry<'a, 'xml>> {
        let entries = candidates(description, local);
        if entries.is_empty() {
            if required {
                self.push(
                    rule,
                    format!(
                        "metadata stream object {} has an extension description without required {expected_prefix}:{local}",
                        self.number
                    ),
                );
            }
            return entries;
        }
        if entries.len() != 1 {
            self.push(
                rule,
                format!(
                    "metadata stream object {} has {} entries for {expected_prefix}:{local}; expected exactly one",
                    self.number,
                    entries.len()
                ),
            );
        }
        for entry in entries.iter().copied() {
            if entry.namespace() != Some(namespace) || prefix(entry.name()) != expected_prefix {
                self.push(
                    rule,
                    format!(
                        "metadata stream object {} has {local} as {:?} with namespace {:?}; expected {expected_prefix}:{local} in {namespace}",
                        self.number,
                        entry.name(),
                        entry.namespace()
                    ),
                );
            }
        }
        entries
    }

    fn scalar(
        &mut self,
        entries: Vec<Entry<'_, '_>>,
        local: &str,
        kind: Scalar,
        nonempty: bool,
        rule: usize,
    ) -> Option<String> {
        if entries.len() != 1 {
            return None;
        }
        let value = match kind {
            Scalar::Uri => entries[0].uri(),
            Scalar::Text | Scalar::Prefix => entries[0].literal(),
        };
        let Some(value) = value else {
            self.push(
                rule,
                format!(
                    "metadata stream object {} has non-literal {local}; expected {}",
                    self.number,
                    match kind {
                        Scalar::Uri => "a URI",
                        Scalar::Text | Scalar::Prefix => "Text",
                    }
                ),
            );
            return None;
        };
        let value = value.trim().to_owned();
        if nonempty && value.is_empty() {
            self.push(
                rule,
                format!("metadata stream object {} has empty {local}", self.number),
            );
            return None;
        }
        let valid = match kind {
            Scalar::Text => true,
            Scalar::Uri => valid_uri(&value),
            Scalar::Prefix => valid_prefix(&value),
        };
        if !valid {
            self.push(
                rule,
                format!(
                    "metadata stream object {} has invalid {local} value {:?}",
                    self.number,
                    shown(&value)
                ),
            );
            return None;
        }
        Some(value)
    }

    fn sequence<'a, 'xml, F>(
        &mut self,
        entries: Vec<Entry<'a, 'xml>>,
        local: &str,
        rule: usize,
        mut validate: F,
    ) where
        F: FnMut(&mut Self, &'a Element<'xml>),
    {
        if entries.is_empty() {
            return;
        }
        if entries.len() == 1
            && let Some(items) = array_items(entries[0], "Seq")
        {
            for item in items {
                validate(self, item);
            }
            return;
        }
        self.push(
            rule,
            format!(
                "metadata stream object {} has {local} that is not one rdf:Seq of embedded descriptions",
                self.number
            ),
        );
    }

    fn check_undefined(&mut self, description: &Element<'_>, namespace: &str, allowed: &[&str]) {
        for child in elements(description) {
            if child.namespace() == Some(namespace) && allowed.contains(&child.local_name()) {
                continue;
            }
            self.undefined(format!(
                "metadata stream object {} has undefined extension field {:?} in {namespace}",
                self.number,
                child.name()
            ));
        }
        for attribute in description.attributes() {
            if structural_attribute(attribute)
                || attribute.namespace() == Some(namespace)
                    && allowed.contains(&attribute.local_name())
            {
                continue;
            }
            self.undefined(format!(
                "metadata stream object {} has undefined extension attribute {:?} in {namespace}",
                self.number,
                attribute.name()
            ));
        }
    }

    fn defined_type(&self, value: &str) -> bool {
        if let Some(base) = array_base(value) {
            return !base.is_empty()
                && !base.starts_with(' ')
                && array_base(base).is_none()
                && self.defined_simple_type(base);
        }
        self.defined_simple_type(value)
    }

    fn defined_simple_type(&self, value: &str) -> bool {
        if self.custom_types.contains(value) || DEFINED_TYPES.contains(&value) {
            return true;
        }
        for prefix in ["Open Choice of ", "Closed Choice of "] {
            if let Some(base) = value.strip_prefix(prefix) {
                return !base.starts_with(' ')
                    && array_base(base).is_none()
                    && self.defined_simple_type(base);
            }
        }
        false
    }
}

fn array_base(value: &str) -> Option<&str> {
    let (container, base) = value.split_once(' ')?;
    matches!(
        container.to_ascii_lowercase().as_str(),
        "seq" | "bag" | "alt"
    )
    .then_some(base)
}

fn container_candidate(name: &str, namespace: Option<&str>, local: &str) -> bool {
    local == "schemas"
        && (prefix(name) == "pdfaExtension"
            || namespace.is_some_and(|namespace| {
                namespace == EXTENSION || namespace.contains("aiim.org/pdfa/ns/extension")
            }))
}

fn valid_uri(value: &str) -> bool {
    let Some((scheme, _)) = value.split_once(':') else {
        return false;
    };
    let mut characters = scheme.chars();
    characters
        .next()
        .is_some_and(|first| first.is_ascii_alphabetic())
        && characters.all(|character| {
            character.is_ascii_alphanumeric() || matches!(character, '+' | '-' | '.')
        })
        && !value
            .chars()
            .any(|character| character.is_whitespace() || character.is_control())
}

fn valid_prefix(value: &str) -> bool {
    let mut characters = value.chars();
    characters
        .next()
        .is_some_and(|first| first.is_alphabetic() || first == '_')
        && characters
            .all(|character| character.is_alphanumeric() || matches!(character, '_' | '-' | '.'))
        && !matches!(value, "xml" | "xmlns")
}

fn collect_types(element: &Element<'_>, output: &mut BTreeSet<String>) {
    for entry in candidates(element, "type") {
        if entry.namespace() == Some(TYPE)
            && let Some(value) = entry.literal()
            && !value.trim().is_empty()
        {
            output.insert(value.trim().to_owned());
        }
    }
    for child in elements(element) {
        collect_types(child, output);
    }
}

pub(super) fn extension_rules(document: &Document, part: &[u8]) -> Vec<Finding> {
    let mut findings = Vec::new();
    for number in metadata_stream_numbers(document) {
        let Some(stream) = stream(document, number) else {
            continue;
        };
        let Ok(packet) = document.decode_stream(&stream) else {
            continue;
        };
        let Ok(xml) = pdf2::xmp_xml::parse(&packet) else {
            continue; // the syntax rule owns malformed packets
        };
        let mut custom_types = BTreeSet::new();
        collect_types(xml.root(), &mut custom_types);
        let mut validator = Validator {
            part,
            number,
            custom_types: &custom_types,
            findings: Vec::new(),
        };
        validator.walk(xml.root());
        findings.extend(validator.findings);
    }
    findings
}
