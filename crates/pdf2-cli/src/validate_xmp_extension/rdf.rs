//! RDF/XML shorthand helpers over the shared `xmp_xml` read model.

use pdf2::xmp_xml::{Attribute, Element, Node};

pub(super) const RDF: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#";
const XMLNS: &str = "http://www.w3.org/2000/xmlns/";
const XML: &str = "http://www.w3.org/XML/1998/namespace";

#[derive(Clone, Copy)]
pub(super) enum Entry<'a, 'xml> {
    Element(&'a Element<'xml>),
    Attribute(&'a Attribute<'xml>),
}

impl<'a, 'xml> Entry<'a, 'xml> {
    pub(super) fn name(self) -> &'xml str {
        match self {
            Self::Element(element) => element.name(),
            Self::Attribute(attribute) => attribute.name(),
        }
    }

    pub(super) fn namespace(self) -> Option<&'a str> {
        match self {
            Self::Element(element) => element.namespace(),
            Self::Attribute(attribute) => attribute.namespace(),
        }
    }

    pub(super) fn element(self) -> Option<&'a Element<'xml>> {
        match self {
            Self::Element(element) => Some(element),
            Self::Attribute(_) => None,
        }
    }

    pub(super) fn literal(self) -> Option<String> {
        match self {
            Self::Attribute(attribute) => Some(attribute.value().to_owned()),
            Self::Element(element) => literal_element(element),
        }
    }

    pub(super) fn uri(self) -> Option<String> {
        match self {
            Self::Element(element) => {
                if let Some(resource) = attribute(element, RDF, "resource") {
                    if !element.children().is_empty()
                        || attribute(element, RDF, "parseType").is_some()
                        || attribute(element, RDF, "datatype").is_some()
                    {
                        return None;
                    }
                    return Some(resource.to_owned());
                }
                literal_element(element)
            }
            Self::Attribute(attribute) => Some(attribute.value().to_owned()),
        }
    }
}

pub(super) fn prefix(name: &str) -> &str {
    name.split_once(':').map_or("", |(prefix, _)| prefix)
}

pub(super) fn is(element: &Element<'_>, namespace: &str, local: &str) -> bool {
    element.namespace() == Some(namespace) && element.local_name() == local
}

pub(super) fn attribute<'a>(
    element: &'a Element<'_>,
    namespace: &str,
    local: &str,
) -> Option<&'a str> {
    element
        .attributes()
        .iter()
        .find(|attribute| {
            attribute.namespace() == Some(namespace) && attribute.local_name() == local
        })
        .map(Attribute::value)
}

pub(super) fn elements<'a, 'xml>(
    element: &'a Element<'xml>,
) -> impl Iterator<Item = &'a Element<'xml>> {
    element.children().iter().filter_map(|node| match node {
        Node::Element(element) => Some(element),
        Node::Text(_) | Node::CData(_) => None,
    })
}

pub(super) fn candidates<'a, 'xml>(
    description: &'a Element<'xml>,
    local: &str,
) -> Vec<Entry<'a, 'xml>> {
    elements(description)
        .filter(|element| element.local_name() == local)
        .map(Entry::Element)
        .chain(
            description
                .attributes()
                .iter()
                .filter(|attribute| {
                    attribute.namespace() != Some(XMLNS) && attribute.local_name() == local
                })
                .map(Entry::Attribute),
        )
        .collect()
}

fn literal_element(element: &Element<'_>) -> Option<String> {
    if elements(element).next().is_some()
        || attribute(element, RDF, "parseType").is_some()
        || attribute(element, RDF, "resource").is_some()
    {
        return None;
    }
    let mut text = String::new();
    for node in element.children() {
        match node {
            Node::Text(value) | Node::CData(value) => text.push_str(value),
            Node::Element(_) => return None,
        }
    }
    Some(text)
}

fn xml_whitespace(text: &str) -> bool {
    text.chars()
        .all(|character| matches!(character, ' ' | '\t' | '\r' | '\n'))
}

fn element_content(element: &Element<'_>) -> bool {
    element.children().iter().all(|node| match node {
        Node::Text(text) | Node::CData(text) => xml_whitespace(text),
        Node::Element(_) => true,
    })
}

pub(super) fn valid_reserved_attributes(element: &Element<'_>) -> bool {
    element
        .attributes()
        .iter()
        .all(|attribute| !reserved_attribute(attribute) || structural_attribute(element, attribute))
}

/// Read an RDF container and its embedded descriptions. `rdf:li` may either
/// contain one `rdf:Description` or use `rdf:parseType="Resource"` and carry
/// the description's properties directly. Other parse types are not accepted
/// as a fallback shorthand.
pub(super) fn array_items<'a, 'xml>(
    entry: Entry<'a, 'xml>,
    array_name: &str,
) -> Option<Vec<&'a Element<'xml>>> {
    let element = entry.element()?;
    if !element_content(element)
        || !valid_reserved_attributes(element)
        || attribute(element, RDF, "parseType").is_some()
        || attribute(element, RDF, "resource").is_some()
        || attribute(element, RDF, "datatype").is_some()
    {
        return None;
    }
    let children: Vec<_> = elements(element).collect();
    if children.len() != 1 || !is(children[0], RDF, array_name) || !element_content(children[0]) {
        return None;
    }
    let array = children[0];
    if !valid_reserved_attributes(array)
        || attribute(array, RDF, "parseType").is_some()
        || attribute(array, RDF, "resource").is_some()
        || attribute(array, RDF, "datatype").is_some()
    {
        return None;
    }
    let mut descriptions = Vec::new();
    for child in elements(array) {
        if !is(child, RDF, "li") || !element_content(child) || !valid_reserved_attributes(child) {
            return None;
        }
        match attribute(child, RDF, "parseType") {
            Some("Resource") => {
                if attribute(child, RDF, "resource").is_some() {
                    return None;
                }
                descriptions.push(child);
                continue;
            }
            Some(_) => return None,
            None => {}
        }
        let mut nodes = elements(child);
        let description = nodes.next()?;
        if nodes.next().is_some() || !is(description, RDF, "Description") {
            return None;
        }
        descriptions.push(description);
    }
    Some(descriptions)
}

pub(super) fn reserved_attribute(attribute: &Attribute<'_>) -> bool {
    matches!(attribute.namespace(), Some(XML) | Some(XMLNS) | Some(RDF))
        || attribute.namespace().is_none()
}

/// Whether a reserved attribute is known and valid on this element. Unknown
/// RDF/XML names and every unnamespaced attribute remain validation findings.
pub(super) fn structural_attribute(element: &Element<'_>, attribute: &Attribute<'_>) -> bool {
    match attribute.namespace() {
        Some(XMLNS) => true,
        Some(XML) => matches!(attribute.local_name(), "lang" | "base"),
        Some(RDF) => match attribute.local_name() {
            "about" | "nodeID" => is(element, RDF, "Description"),
            "ID" => !is(element, RDF, "RDF"),
            "resource" | "datatype" => !is(element, RDF, "Description") && !is(element, RDF, "RDF"),
            "parseType" => {
                attribute.value() == "Resource"
                    && !is(element, RDF, "Description")
                    && !is(element, RDF, "RDF")
            }
            _ => false,
        },
        _ => false,
    }
}

pub(super) fn shown(value: &str) -> String {
    let mut output: String = value.chars().take(160).collect();
    if output.len() < value.len() {
        output.push('…');
    }
    output
}
