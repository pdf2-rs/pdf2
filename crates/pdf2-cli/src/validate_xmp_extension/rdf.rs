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
            Self::Element(element) => attribute(element, RDF, "resource")
                .map(str::to_owned)
                .or_else(|| literal_element(element)),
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
                .filter(|attribute| attribute.local_name() == local)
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

fn element_content(element: &Element<'_>) -> bool {
    element.children().iter().all(|node| match node {
        Node::Text(text) | Node::CData(text) => text.trim().is_empty(),
        Node::Element(_) => true,
    })
}

/// Read an RDF container and its embedded descriptions. `rdf:li` may either
/// contain one `rdf:Description` or use `rdf:parseType="Resource"` and carry
/// the description's properties directly.
pub(super) fn array_items<'a, 'xml>(
    entry: Entry<'a, 'xml>,
    array_name: &str,
) -> Option<Vec<&'a Element<'xml>>> {
    let element = entry.element()?;
    if !element_content(element) {
        return None;
    }
    let children: Vec<_> = elements(element).collect();
    if children.len() != 1 || !is(children[0], RDF, array_name) || !element_content(children[0]) {
        return None;
    }
    let array = children[0];
    let mut descriptions = Vec::new();
    for child in elements(array) {
        if !is(child, RDF, "li") || !element_content(child) {
            return None;
        }
        if attribute(child, RDF, "parseType") == Some("Resource") {
            descriptions.push(child);
            continue;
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

pub(super) fn structural_attribute(attribute: &Attribute<'_>) -> bool {
    matches!(attribute.namespace(), Some(XML) | Some(XMLNS) | Some(RDF))
        || attribute.namespace().is_none()
}

pub(super) fn shown(value: &str) -> String {
    let mut output: String = value.chars().take(160).collect();
    if output.len() < value.len() {
        output.push('…');
    }
    output
}
