//! Namespace-aware property reads over the parsed XML tree.

use alloc::borrow::ToOwned;
use alloc::string::String;
use alloc::vec::Vec;

use super::{Attribute, Document, Element, Node};

const RDF: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#";
const XMLNS: &str = "http://www.w3.org/2000/xmlns/";

impl Element<'_> {
    /// Return this element's direct character data after entity decoding and
    /// XML normalization. Text and CDATA are concatenated without trimming.
    /// Any child element makes the value structured and returns `None`.
    /// Comments and processing instructions are not character data.
    #[must_use]
    pub fn simple_text(&self) -> Option<String> {
        let mut value = String::new();
        for node in self.children() {
            match node {
                Node::Text(text) | Node::CData(text) => value.push_str(text),
                Node::Element(_) => return None,
            }
        }
        Some(value)
    }
}

/// One top-level XMP property and its lexical/expanded names.
#[derive(Clone, Copy, Debug)]
pub enum Property<'a, 'xml> {
    /// A direct child element of a top-level `rdf:Description`.
    Element(&'a Element<'xml>),
    /// An attribute on a top-level `rdf:Description`, other than a namespace declaration.
    Attribute(&'a Attribute<'xml>),
}

impl<'a, 'xml> Property<'a, 'xml> {
    /// The qualified property name as written in the packet.
    #[must_use]
    pub fn name(self) -> &'xml str {
        match self {
            Self::Element(element) => element.name(),
            Self::Attribute(attribute) => attribute.name(),
        }
    }

    /// The namespace URI after applying in-scope declarations.
    #[must_use]
    pub fn namespace(self) -> Option<&'a str> {
        match self {
            Self::Element(element) => element.namespace(),
            Self::Attribute(attribute) => attribute.namespace(),
        }
    }

    /// The local part of the qualified property name.
    #[must_use]
    pub fn local_name(self) -> &'xml str {
        match self {
            Self::Element(element) => element.local_name(),
            Self::Attribute(attribute) => attribute.local_name(),
        }
    }

    /// The decoded, normalized simple value without trimming. Structured
    /// element content returns `None`.
    #[must_use]
    pub fn simple_value(self) -> Option<String> {
        match self {
            Self::Element(element) => element.simple_text(),
            Self::Attribute(attribute) => Some(attribute.value().to_owned()),
        }
    }
}

fn is(element: &Element<'_>, local: &str) -> bool {
    element.namespace() == Some(RDF) && element.local_name() == local
}

/// Visit only attributes and direct child elements of direct `rdf:Description`
/// children of the top-level `rdf:RDF`. No property descendant is visited.
fn walk<'a, 'xml>(
    document: &'a Document<'xml>,
    visit: &mut impl FnMut(Property<'a, 'xml>) -> bool,
) -> bool {
    fn description<'a, 'xml>(
        element: &'a Element<'xml>,
        visit: &mut impl FnMut(Property<'a, 'xml>) -> bool,
    ) -> bool {
        for attribute in element.attributes() {
            if attribute.namespace() != Some(XMLNS) && visit(Property::Attribute(attribute)) {
                return true;
            }
        }
        for node in element.children() {
            if let Node::Element(child) = node
                && visit(Property::Element(child))
            {
                return true;
            }
        }
        false
    }

    fn rdf<'a, 'xml>(
        element: &'a Element<'xml>,
        visit: &mut impl FnMut(Property<'a, 'xml>) -> bool,
    ) -> bool {
        for node in element.children() {
            if let Node::Element(child) = node
                && is(child, "Description")
                && description(child, visit)
            {
                return true;
            }
        }
        false
    }

    let root = document.root();
    if is(root, "RDF") {
        return rdf(root, visit);
    }
    let mut top = None;
    for node in root.children() {
        if let Node::Element(child) = node
            && is(child, "RDF")
        {
            if top.is_some() {
                return false;
            }
            top = Some(child);
        }
    }
    top.is_some_and(|element| rdf(element, visit))
}

/// Read the top-level XMP properties with their lexical and expanded names.
/// Only direct `rdf:Description` children of the top-level `rdf:RDF` are
/// inspected. Nested struct fields and properties in other containers are not
/// returned, and namespace declarations are excluded.
#[must_use]
pub fn properties<'a, 'xml>(document: &'a Document<'xml>) -> Vec<Property<'a, 'xml>> {
    let mut output = Vec::new();
    walk(document, &mut |property| {
        output.push(property);
        false
    });
    output
}

/// Read simple top-level property values by expanded namespace URI and local
/// name, not by a particular prefix. Both description-attribute and direct
/// child-element shorthand are included. Values preserve leading/trailing
/// whitespace. Nested markup is not flattened or searched for more properties.
#[must_use]
pub fn property_values(document: &Document<'_>, namespace: &str, local_name: &str) -> Vec<String> {
    let mut values = Vec::new();
    walk(document, &mut |property| {
        if property.namespace() == Some(namespace)
            && property.local_name() == local_name
            && let Some(value) = property.simple_value()
        {
            values.push(value);
        }
        false
    });
    values
}

/// Whether a top-level element or description attribute with this expanded
/// name occurs, even when its value is structured and therefore absent from
/// [`property_values`]. Nested descendants do not count.
#[must_use]
pub fn has_property(document: &Document<'_>, namespace: &str, local_name: &str) -> bool {
    walk(document, &mut |property| {
        property.namespace() == Some(namespace) && property.local_name() == local_name
    })
}
