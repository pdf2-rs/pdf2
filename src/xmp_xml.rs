//! Bounded XML read model shared by XMP preservation and validation.
//!
//! The parser accepts one document element, processing instructions, comments
//! and CDATA, but rejects DTDs, malformed entities, invalid UTF-8 and excessive
//! nesting, node, attribute or decoded-tree counts. Source offsets are retained
//! for the metadata editor; validators use the namespace-aware property views.

use alloc::string::String;
use alloc::vec::Vec;

use crate::error::{Error, Result};
pub use crate::metadata::MAX_XMP_BYTES;

mod budget;
mod ns;
mod properties;
mod tag;
mod text;
use budget::Budget;
pub use properties::{Property, has_property, properties, property_values};
use tag::start_tag;
use text::{
    decoded_entities, normalized_cdata, processing_instruction, space, trim_xml, valid_characters,
    valid_name, valid_ncname,
};

/// Maximum nesting depth of the document element tree.
pub const MAX_DEPTH: usize = 128;
/// Maximum number of elements in one packet.
pub const MAX_ELEMENTS: usize = 16_384;
/// Maximum number of attributes on one element.
pub const MAX_ATTRIBUTES_PER_ELEMENT: usize = 256;
/// Maximum total elements, text/CDATA segments, comments and processing instructions.
pub const MAX_NODES: usize = 32_768;
/// Maximum attributes across the whole packet.
pub const MAX_TOTAL_ATTRIBUTES: usize = 65_536;
/// Maximum decoded text, attribute and namespace bytes retained or created.
pub const MAX_DECODED_BYTES: usize = 4 * MAX_XMP_BYTES;

/// A parsed, bounded XMP XML document.
#[derive(Debug)]
pub struct Document<'a> {
    root: Element<'a>,
}

impl<'a> Document<'a> {
    /// The single document element.
    #[must_use]
    pub fn root(&self) -> &Element<'a> {
        &self.root
    }
}

/// One XML element and its source span.
#[derive(Debug)]
pub struct Element<'a> {
    name: &'a str,
    namespace: Option<String>,
    attributes: Vec<Attribute<'a>>,
    children: Vec<Node<'a>>,
    start: usize,
    open_end: usize,
    end: usize,
    slash: Option<usize>,
}

impl<'a> Element<'a> {
    /// The qualified element name as written in the packet.
    #[must_use]
    pub fn name(&self) -> &'a str {
        self.name
    }

    /// The local part of the qualified element name.
    #[must_use]
    pub fn local_name(&self) -> &'a str {
        self.name
            .rsplit_once(':')
            .map_or(self.name, |(_, local)| local)
    }

    /// The namespace URI after applying in-scope namespace declarations.
    #[must_use]
    pub fn namespace(&self) -> Option<&str> {
        self.namespace.as_deref()
    }

    /// The element's attributes in source order.
    #[must_use]
    pub fn attributes(&self) -> &[Attribute<'a>] {
        &self.attributes
    }

    /// The element's child elements and text in source order.
    #[must_use]
    pub fn children(&self) -> &[Node<'a>] {
        &self.children
    }

    /// The first attribute with this qualified name.
    #[must_use]
    pub fn attribute(&self, name: &str) -> Option<&Attribute<'a>> {
        self.attributes
            .iter()
            .find(|attribute| attribute.name == name)
    }

    /// Whether this element used the `<name/>` shorthand.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.slash.is_some()
    }

    pub(crate) fn start(&self) -> usize {
        self.start
    }

    pub(crate) fn open_end(&self) -> usize {
        self.open_end
    }

    pub(crate) fn end(&self) -> usize {
        self.end
    }

    pub(crate) fn slash(&self) -> Option<usize> {
        self.slash
    }

    pub(super) fn attributes_mut(&mut self) -> &mut [Attribute<'a>] {
        &mut self.attributes
    }

    pub(super) fn children_mut(&mut self) -> &mut [Node<'a>] {
        &mut self.children
    }
}

/// One XML attribute, including its decoded value and source span.
#[derive(Debug)]
pub struct Attribute<'a> {
    name: &'a str,
    value: String,
    namespace: Option<String>,
    start: usize,
    end: usize,
}

impl<'a> Attribute<'a> {
    /// The qualified attribute name as written in the packet.
    #[must_use]
    pub fn name(&self) -> &'a str {
        self.name
    }

    /// The attribute value after XML entity expansion.
    #[must_use]
    pub fn value(&self) -> &str {
        &self.value
    }

    /// The local part of the qualified attribute name.
    #[must_use]
    pub fn local_name(&self) -> &'a str {
        self.name
            .rsplit_once(':')
            .map_or(self.name, |(_, local)| local)
    }

    /// The namespace URI after applying in-scope namespace declarations.
    /// Unprefixed attributes have no namespace, as required by XML.
    #[must_use]
    pub fn namespace(&self) -> Option<&str> {
        self.namespace.as_deref()
    }

    pub(crate) fn start(&self) -> usize {
        self.start
    }

    pub(crate) fn end(&self) -> usize {
        self.end
    }
}

/// One child node of an XML element.
#[derive(Debug)]
pub enum Node<'a> {
    /// A child element.
    Element(Element<'a>),
    /// Character data after XML entity expansion.
    Text(String),
    /// A CDATA section's literal character data.
    CData(String),
}

/// Parse one bounded XMP XML packet into a namespace-well-formed read-only tree.
///
/// Strict mode implements XML 1.0 names and characters, XML whitespace,
/// declarations, entity expansion, line-end and attribute-value normalization.
/// Limits are 1 MiB input ([`MAX_XMP_BYTES`]), 128 depth ([`MAX_DEPTH`]), 16,384
/// elements ([`MAX_ELEMENTS`]), 256 attributes/element
/// ([`MAX_ATTRIBUTES_PER_ELEMENT`]), 32,768 total nodes ([`MAX_NODES`]), 65,536
/// total attributes ([`MAX_TOTAL_ATTRIBUTES`]) and 4 MiB decoded-tree bytes
/// ([`MAX_DECODED_BYTES`]). Comments and processing instructions count as nodes
/// even though they are not retained. DTDs and external entities are refused.
pub fn parse(packet: &[u8]) -> Result<Document<'_>> {
    parse_bytes(packet, true)
}

/// Parse with legacy lexical and namespace leniency for metadata preservation.
/// The same input and aggregate resource bounds apply; validation uses [`parse`].
pub(crate) fn parse_for_preservation(packet: &[u8]) -> Result<Document<'_>> {
    parse_bytes(packet, false)
}

fn parse_bytes(packet: &[u8], strict: bool) -> Result<Document<'_>> {
    if packet.len() > MAX_XMP_BYTES {
        return Err(Error::TooMany {
            what: "XMP metadata bytes",
            limit: MAX_XMP_BYTES,
        });
    }
    let text = core::str::from_utf8(packet).map_err(|_| malformed())?;
    parse_str(text, strict)
}

fn parse_str(text: &str, strict: bool) -> Result<Document<'_>> {
    if strict {
        valid_characters(text)?;
    }
    let mut stack: Vec<Element<'_>> = Vec::new();
    let mut root = None;
    let mut position = 0;
    let mut roots = 0;
    let mut elements = 0;
    let mut budget = Budget::default();

    while position < text.len() {
        let Some(relative) = text[position..].find('<') else {
            let rest = &text[position..];
            if stack.is_empty() {
                outside_text(rest, position == 0 && roots == 0, strict)?;
            } else {
                push_text(
                    stack.last_mut().ok_or_else(malformed)?,
                    rest,
                    strict,
                    &mut budget,
                )?;
            }
            position = text.len();
            break;
        };
        let start = position + relative;
        let content = &text[position..start];
        if stack.is_empty() {
            outside_text(content, position == 0 && roots == 0, strict)?;
        } else {
            push_text(
                stack.last_mut().ok_or_else(malformed)?,
                content,
                strict,
                &mut budget,
            )?;
        }

        let rest = &text[start..];
        if rest.starts_with("<!--") {
            budget.node()?;
            let end = after(text, start + 4, "-->")?;
            let comment = &text[start + 4..end - 3];
            if strict && (comment.contains("--") || comment.ends_with('-')) {
                return Err(malformed());
            }
            position = end;
            continue;
        }
        if rest.starts_with("<![CDATA[") {
            if stack.is_empty() {
                return Err(malformed());
            }
            let end = after(text, start + 9, "]]>")?;
            let data = &text[start + 9..end - 3];
            if strict {
                valid_characters(data)?;
            }
            budget.node()?;
            budget.bytes(data.len())?;
            stack
                .last_mut()
                .ok_or_else(malformed)?
                .children
                .push(Node::CData(normalized_cdata(data, strict)));
            position = end;
            continue;
        }
        if rest.starts_with("<?") {
            budget.node()?;
            let end = after(text, start + 2, "?>")?;
            if strict {
                let bom = start == 3 && text.as_bytes().starts_with(&[0xef, 0xbb, 0xbf]);
                processing_instruction(&text[start + 2..end - 2], start == 0 || bom)?;
            }
            position = end;
            continue;
        }
        if rest.starts_with("<!") {
            return Err(malformed());
        }
        if rest.starts_with("</") {
            let (name, end) = end_tag(text, start, strict)?;
            let mut element = stack.pop().ok_or_else(malformed)?;
            if element.name != name {
                return Err(malformed());
            }
            element.end = end;
            attach(element, &mut stack, &mut root, &mut roots)?;
            position = end;
            continue;
        }

        budget.node()?;
        let tag = start_tag(text, start, strict, &mut budget)?;
        elements += 1;
        if elements > MAX_ELEMENTS {
            return Err(Error::TooMany {
                what: "XMP XML elements",
                limit: MAX_ELEMENTS,
            });
        }
        if stack.len() >= MAX_DEPTH {
            return Err(Error::TooMany {
                what: "XMP XML nesting depth",
                limit: MAX_DEPTH,
            });
        }
        let element = Element {
            name: tag.name,
            namespace: None,
            attributes: tag.attributes,
            children: Vec::new(),
            start,
            open_end: tag.end,
            end: tag.end,
            slash: tag.slash,
        };
        if tag.slash.is_some() {
            attach(element, &mut stack, &mut root, &mut roots)?;
        } else {
            stack.push(element);
        }
        position = tag.end;
    }

    if !stack.is_empty() || roots != 1 || position != text.len() {
        return Err(malformed());
    }
    let mut root = root.ok_or_else(malformed)?;
    if strict {
        ns::resolve_root(&mut root, &mut budget)?;
    }
    Ok(Document { root })
}

fn attach<'a>(
    element: Element<'a>,
    stack: &mut [Element<'a>],
    root: &mut Option<Element<'a>>,
    roots: &mut usize,
) -> Result<()> {
    if let Some(parent) = stack.last_mut() {
        parent.children.push(Node::Element(element));
    } else {
        if root.is_some() {
            return Err(malformed());
        }
        *roots += 1;
        if *roots > 1 {
            return Err(malformed());
        }
        *root = Some(element);
    }
    Ok(())
}

fn push_text(
    element: &mut Element<'_>,
    text: &str,
    strict: bool,
    budget: &mut Budget,
) -> Result<()> {
    if text.contains("]]>") {
        return Err(malformed());
    }
    if strict {
        valid_characters(text)?;
    }
    if !text.is_empty() {
        budget.node()?;
        budget.bytes(text.len())?;
    }
    let decoded = decoded_entities(text, strict, false)?;
    if !decoded.is_empty() {
        element.children.push(Node::Text(decoded));
    }
    Ok(())
}

fn malformed() -> Error {
    Error::malformed("XMP XML")
}

fn outside_text(text: &str, bom: bool, strict: bool) -> Result<()> {
    if strict {
        valid_characters(text)?;
    }
    let text = if bom {
        text.strip_prefix('\u{feff}').unwrap_or(text)
    } else {
        text
    };
    let empty = if strict {
        trim_xml(text).is_empty()
    } else {
        text.trim().is_empty()
    };
    if empty { Ok(()) } else { Err(malformed()) }
}

fn after(text: &str, from: usize, close: &str) -> Result<usize> {
    text[from..]
        .find(close)
        .map(|offset| from + offset + close.len())
        .ok_or_else(malformed)
}

fn end_tag(text: &str, start: usize, strict: bool) -> Result<(&str, usize)> {
    let end = after(text, start + 2, ">")?;
    let inner = &text[start + 2..end - 1];
    let name_end = inner
        .find(|character| {
            if strict {
                matches!(character, ' ' | '\t' | '\r' | '\n')
            } else {
                character.is_whitespace()
            }
        })
        .unwrap_or(inner.len());
    let (name, rest) = inner.split_at(name_end);
    let rest_empty = if strict {
        trim_xml(rest).is_empty()
    } else {
        rest.trim().is_empty()
    };
    if !valid_name(name, strict) || !rest_empty {
        return Err(malformed());
    }
    Ok((name, end))
}

#[cfg(test)]
mod conformance_tests;
#[cfg(test)]
mod tests;
