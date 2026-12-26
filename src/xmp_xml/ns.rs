//! XML namespace resolution and namespace-well-formedness checks.

use alloc::string::{String, ToString};
use alloc::vec::Vec;

use super::{Element, Node, Result, malformed};

const XML: &str = "http://www.w3.org/XML/1998/namespace";
const XMLNS: &str = "http://www.w3.org/2000/xmlns/";

struct Scope<'a> {
    parent: Option<&'a Scope<'a>>,
    bindings: Vec<(String, String)>,
}

impl Scope<'_> {
    fn get(&self, prefix: &str) -> Option<&str> {
        self.bindings
            .iter()
            .rev()
            .find(|(name, _)| name == prefix)
            .map(|(_, uri)| uri.as_str())
            .or_else(|| self.parent.and_then(|parent| parent.get(prefix)))
    }
}

fn split_name(name: &str) -> Result<(&str, &str)> {
    let mut parts = name.split(':');
    let first = parts.next().unwrap_or_default();
    let second = parts.next();
    if first.is_empty() || parts.next().is_some() || second == Some("") {
        return Err(malformed());
    }
    Ok(second.map_or(("", first), |local| (first, local)))
}

fn declaration<'a, 'xml>(attribute: &'a super::Attribute<'xml>) -> Option<(&'xml str, &'a str)> {
    let name = attribute.name();
    if name == "xmlns" {
        return Some(("", attribute.value()));
    }
    name.strip_prefix("xmlns:")
        .map(|prefix| (prefix, attribute.value()))
}

fn check_declaration(prefix: &str, uri: &str) -> Result<()> {
    if prefix == "xmlns"
        || (prefix == "xml") != (uri == XML) && (prefix == "xml" || uri == XML)
        || (uri == XMLNS) != (prefix == "xmlns")
        || (prefix != "xmlns" && uri == XMLNS)
        || (prefix.is_empty() && uri == XML)
        || (!prefix.is_empty() && uri.is_empty())
    {
        return Err(malformed());
    }
    Ok(())
}

fn resolved(scope: &Scope<'_>, name: &str, attribute: bool) -> Result<Option<String>> {
    let (prefix, _) = split_name(name)?;
    if attribute && prefix.is_empty() {
        return Ok(None);
    }
    let uri = scope
        .get(prefix)
        .or_else(|| (prefix == "xml").then_some(XML));
    match uri {
        Some(uri) if !uri.is_empty() => Ok(Some(uri.to_string())),
        Some(_) => Ok(None),
        None if prefix.is_empty() => Ok(None),
        None => Err(malformed()),
    }
}

pub(super) fn resolve_root(element: &mut Element<'_>) -> Result<()> {
    resolve(element, None)
}

fn resolve(element: &mut Element<'_>, parent: Option<&Scope<'_>>) -> Result<()> {
    let mut bindings = Vec::new();
    for attribute in element.attributes() {
        if let Some((prefix, uri)) = declaration(attribute) {
            check_declaration(prefix, uri)?;
            bindings.push((prefix.to_string(), uri.to_string()));
        }
    }
    let scope = Scope { parent, bindings };
    if split_name(element.name())?.0 == "xmlns" {
        return Err(malformed());
    }
    element.namespace = resolved(&scope, element.name(), false)?;
    for attribute in element.attributes_mut() {
        if declaration(attribute).is_some() {
            attribute.namespace = Some(XMLNS.to_string());
            continue;
        }
        if split_name(attribute.name())?.0 == "xmlns" {
            return Err(malformed());
        }
        attribute.namespace = resolved(&scope, attribute.name(), true)?;
    }
    for index in 0..element.attributes().len() {
        let attribute = &element.attributes()[index];
        if declaration(attribute).is_some() {
            continue;
        }
        let (prefix, local) = split_name(attribute.name())?;
        let _ = prefix;
        for other in &element.attributes()[..index] {
            if declaration(other).is_none()
                && attribute.namespace == other.namespace
                && local == split_name(other.name())?.1
            {
                return Err(malformed());
            }
        }
    }
    for child in element.children_mut() {
        if let Node::Element(child) = child {
            resolve(child, Some(&scope))?;
        }
    }
    Ok(())
}
