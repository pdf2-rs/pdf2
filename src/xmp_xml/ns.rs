//! XML namespace resolution and namespace-well-formedness checks.

use alloc::collections::BTreeSet;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use super::{Element, Node, Result, budget::Budget, malformed, valid_ncname};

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
    if !valid_ncname(first)
        || parts.next().is_some()
        || second.is_some_and(|local| !valid_ncname(local))
    {
        return Err(malformed());
    }
    Ok(second.map_or(("", first), |local| (first, local)))
}

fn declaration<'a, 'xml>(
    attribute: &'a super::Attribute<'xml>,
) -> Result<Option<(&'xml str, &'a str)>> {
    let name = attribute.name();
    if name == "xmlns" {
        return Ok(Some(("", attribute.value())));
    }
    if let Some(prefix) = name.strip_prefix("xmlns:") {
        if !valid_ncname(prefix) {
            return Err(malformed());
        }
        return Ok(Some((prefix, attribute.value())));
    }
    Ok(None)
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

fn resolved(
    scope: &Scope<'_>,
    name: &str,
    attribute: bool,
    budget: &mut Budget,
) -> Result<Option<String>> {
    let (prefix, _) = split_name(name)?;
    if attribute && prefix.is_empty() {
        return Ok(None);
    }
    let uri = scope
        .get(prefix)
        .or_else(|| (prefix == "xml").then_some(XML));
    match uri {
        Some(uri) if !uri.is_empty() => {
            budget.bytes(uri.len())?;
            Ok(Some(uri.to_string()))
        }
        Some(_) => Ok(None),
        None if prefix.is_empty() => Ok(None),
        None => Err(malformed()),
    }
}

pub(super) fn resolve_root(element: &mut Element<'_>, budget: &mut Budget) -> Result<()> {
    resolve(element, None, budget)
}

fn resolve(
    element: &mut Element<'_>,
    parent: Option<&Scope<'_>>,
    budget: &mut Budget,
) -> Result<()> {
    let mut bindings = Vec::new();
    for attribute in element.attributes() {
        if let Some((prefix, uri)) = declaration(attribute)? {
            check_declaration(prefix, uri)?;
            budget.bytes(prefix.len().saturating_add(uri.len()))?;
            bindings.push((prefix.to_string(), uri.to_string()));
        }
    }
    let scope = Scope { parent, bindings };
    if split_name(element.name())?.0 == "xmlns" {
        return Err(malformed());
    }
    element.namespace = resolved(&scope, element.name(), false, budget)?;
    for attribute in element.attributes_mut() {
        if declaration(attribute)?.is_some() {
            budget.bytes(XMLNS.len())?;
            attribute.namespace = Some(XMLNS.to_string());
            continue;
        }
        if split_name(attribute.name())?.0 == "xmlns" {
            return Err(malformed());
        }
        attribute.namespace = resolved(&scope, attribute.name(), true, budget)?;
    }
    let mut expanded = BTreeSet::new();
    for attribute in element.attributes() {
        if declaration(attribute)?.is_some() {
            continue;
        }
        let (_, local) = split_name(attribute.name())?;
        if !expanded.insert((attribute.namespace(), local)) {
            return Err(malformed());
        }
    }
    for child in element.children_mut() {
        if let Node::Element(child) = child {
            resolve(child, Some(&scope), budget)?;
        }
    }
    Ok(())
}
