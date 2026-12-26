//! Namespace-aware simple-property reads over the parsed XML tree.

use alloc::borrow::ToOwned;
use alloc::string::String;
use alloc::vec::Vec;

use super::{Attribute, Document, Element, Node};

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

#[derive(Clone, Copy)]
enum Match<'a, 'xml> {
    Element(&'a Element<'xml>),
    Attribute(&'a Attribute<'xml>),
}

/// Walk outermost matching properties. A matching element with nested markup
/// remains present but has no simple value, and its subtree is not reinterpreted
/// as another occurrence of the same property.
fn walk<'a, 'xml>(
    element: &'a Element<'xml>,
    namespace: &str,
    local_name: &str,
    visit: &mut impl FnMut(Match<'a, 'xml>) -> bool,
) -> bool {
    let matched = element.namespace() == Some(namespace) && element.local_name() == local_name;
    if matched && visit(Match::Element(element)) {
        return true;
    }
    for attribute in element.attributes() {
        if attribute.namespace() == Some(namespace)
            && attribute.local_name() == local_name
            && visit(Match::Attribute(attribute))
        {
            return true;
        }
    }
    if matched {
        return false;
    }
    for node in element.children() {
        if let Node::Element(child) = node
            && walk(child, namespace, local_name, visit)
        {
            return true;
        }
    }
    false
}

/// Read simple property values by expanded namespace URI and local name, not
/// by a particular prefix. Both element and attribute shorthand are included.
/// Values preserve leading/trailing whitespace. Nested markup is not flattened;
/// use [`Element::simple_text`] on selected RDF container items for structured
/// properties. Namespace declarations never match ordinary property reads.
#[must_use]
pub fn property_values(document: &Document<'_>, namespace: &str, local_name: &str) -> Vec<String> {
    let mut values = Vec::new();
    walk(document.root(), namespace, local_name, &mut |property| {
        match property {
            Match::Element(element) => {
                if let Some(value) = element.simple_text() {
                    values.push(value);
                }
            }
            Match::Attribute(attribute) => values.push(attribute.value().to_owned()),
        }
        false
    });
    values
}

/// Whether an element or attribute with this expanded name occurs, even when
/// its value is structured and therefore absent from [`property_values`].
#[must_use]
pub fn has_property(document: &Document<'_>, namespace: &str, local_name: &str) -> bool {
    walk(document.root(), namespace, local_name, &mut |_| true)
}
