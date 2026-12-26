//! Standardized PDF/A extension value-type names by profile.

use std::collections::BTreeSet;

use pdf2::xmp_xml::Element;

use super::rdf::{
    Entry, array_items, candidates, elements, prefix, reserved_attribute, valid_reserved_attributes,
};
use super::uri::valid_uri;
use super::{EXTENSION, SCHEMA, TYPE, container_candidate, extension_context, valid_prefix};

const COMMON: &[&str] = &[
    "Any",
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

// XMP dynamic-media structured types standardized for PDF/A-2 and PDF/A-3,
// but not PDF/A-1 (veraPDF XMPConstants' PDF/A-2/3 structured-type group).
const PDFA23: &[&str] = &[
    "Colorant",
    "Font",
    "BeatSpliceStretch",
    "Marker",
    "Media",
    "ProjectLink",
    "ResampleStretch",
    "Time",
    "Timecode",
    "TimeScaleStretch",
];

fn array_base(value: &str) -> Option<&str> {
    let (container, base) = value.split_once(' ')?;
    matches!(
        container.to_ascii_lowercase().as_str(),
        "seq" | "bag" | "alt"
    )
    .then_some(base)
}

fn simple(part: &[u8], custom_types: &BTreeSet<String>, value: &str) -> bool {
    if custom_types.contains(value) || COMMON.contains(&value) {
        return true;
    }
    if part != b"1" && PDFA23.contains(&value) {
        return true;
    }
    for prefix in ["Open Choice of ", "Closed Choice of "] {
        if let Some(base) = value.strip_prefix(prefix) {
            return !base.starts_with(' ')
                && array_base(base).is_none()
                && simple(part, custom_types, base);
        }
    }
    false
}

pub(super) fn defined_type(part: &[u8], custom_types: &BTreeSet<String>, value: &str) -> bool {
    if let Some(base) = array_base(value) {
        return !base.is_empty()
            && !base.starts_with(' ')
            && array_base(base).is_none()
            && simple(part, custom_types, base);
    }
    simple(part, custom_types, value)
}

fn valid_description(
    item: &Element<'_>,
    namespace: &str,
    expected_prefix: &str,
    allowed: &[&str],
) -> bool {
    if !valid_reserved_attributes(item)
        || item.attributes().iter().any(|attribute| {
            !reserved_attribute(attribute)
                && (attribute.namespace() != Some(namespace)
                    || prefix(attribute.name()) != expected_prefix
                    || !allowed.contains(&attribute.local_name()))
        })
    {
        return false;
    }
    for child in elements(item) {
        if child.namespace() != Some(namespace)
            || prefix(child.name()) != expected_prefix
            || !allowed.contains(&child.local_name())
            || !valid_reserved_attributes(child)
            || child
                .attributes()
                .iter()
                .any(|attribute| !reserved_attribute(attribute))
        {
            return false;
        }
    }
    true
}

fn valid_type_item(item: &Element<'_>) -> Option<String> {
    if !valid_description(
        item,
        TYPE,
        "pdfaType",
        &["type", "namespaceURI", "prefix", "description", "field"],
    ) {
        return None;
    }
    let entries = candidates(item, "type");
    if entries.len() != 1
        || entries[0].namespace() != Some(TYPE)
        || prefix(entries[0].name()) != "pdfaType"
    {
        return None;
    }
    let value = entries[0].literal()?;
    let value = value.trim();
    if value.is_empty() {
        return None;
    }
    for local in ["namespaceURI", "prefix", "description"] {
        let entries = candidates(item, local);
        if entries.len() != 1
            || entries[0].namespace() != Some(TYPE)
            || prefix(entries[0].name()) != "pdfaType"
        {
            return None;
        }
        match local {
            "namespaceURI" => {
                let uri = entries[0].uri()?;
                if !valid_uri(uri.trim()) {
                    return None;
                }
            }
            "prefix" => {
                let prefix = entries[0].literal()?;
                if !valid_prefix(prefix.trim()) {
                    return None;
                }
            }
            _ => {
                let _ = entries[0].literal()?;
            }
        }
    }
    let fields = candidates(item, "field");
    if !fields.is_empty() {
        if fields.len() != 1
            || fields[0].namespace() != Some(TYPE)
            || prefix(fields[0].name()) != "pdfaType"
        {
            return None;
        }
        let _ = array_items(fields[0], "Seq")?;
    }
    Some(value.to_owned())
}

fn collect_container_types(entry: Entry<'_, '_>, output: &mut BTreeSet<String>) {
    if entry.namespace() != Some(EXTENSION) || prefix(entry.name()) != "pdfaExtension" {
        return;
    }
    let Some(schemas) = array_items(entry, "Bag") else {
        return;
    };
    for schema in schemas {
        let entries = candidates(schema, "valueType");
        if entries.len() != 1
            || entries[0].namespace() != Some(SCHEMA)
            || prefix(entries[0].name()) != "pdfaSchema"
        {
            continue;
        }
        let Some(items) = array_items(entries[0], "Seq") else {
            continue;
        };
        let mut collected = Vec::new();
        for item in items {
            let Some(value) = valid_type_item(item) else {
                collected.clear();
                break;
            };
            collected.push(value);
        }
        output.extend(collected);
    }
}

/// Collect definitions only from valid valueType Seq containers in the exact
/// PDF/A extension namespace. Stray pdfaType:type elements never define types.
pub(super) fn collect_types(element: &Element<'_>, output: &mut BTreeSet<String>) {
    let context = extension_context(element);
    for child in elements(element) {
        if container_candidate(child.name(), child.namespace(), child.local_name(), context) {
            collect_container_types(Entry::Element(child), output);
        }
    }
    for attribute in element.attributes() {
        if container_candidate(
            attribute.name(),
            attribute.namespace(),
            attribute.local_name(),
            context,
        ) {
            collect_container_types(Entry::Attribute(attribute), output);
        }
    }
    for child in elements(element) {
        collect_types(child, output);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dynamic_media_types_are_profile_specific() {
        let custom = BTreeSet::new();
        for value in PDFA23 {
            assert!(
                !defined_type(b"1", &custom, value),
                "PDF/A-1 accepted {value}"
            );
            assert!(
                defined_type(b"2", &custom, value),
                "PDF/A-2 rejected {value}"
            );
            assert!(
                defined_type(b"3", &custom, value),
                "PDF/A-3 rejected {value}"
            );
        }
        assert!(defined_type(b"1", &custom, "Text"));
        assert!(defined_type(b"2", &custom, "Seq Colorant"));
        assert!(!defined_type(b"2", &custom, "Seq Seq Text"));
    }
}
