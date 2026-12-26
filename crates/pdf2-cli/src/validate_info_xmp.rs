//! RDF property values for PDF/A-1b `/Info` synchronization.
//!
//! XML parsing, namespace expansion, entity decoding and normalization belong
//! to `pdf2::xmp_xml`. This module only reads simple values and direct RDF
//! container items from that shared tree; it never scans XML source text.

use pdf2::xmp_xml::{Element, Node, Property};

/// Dublin Core namespace used by Title, Author and Subject.
pub(crate) const DC: &str = "http://purl.org/dc/elements/1.1/";
/// PDF namespace used by Keywords and Producer.
pub(crate) const PDF: &str = "http://ns.adobe.com/pdf/1.3/";
/// XMP namespace used by CreatorTool.
pub(crate) const XMP: &str = "http://ns.adobe.com/xap/1.0/";

const RDF: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#";

/// Values of one expanded top-level property.
pub(crate) struct Values {
    /// Whether the property occurs, including structured or unreadable values.
    pub(crate) present: bool,
    /// Whether every occurrence has a supported simple/RDF-container shape.
    readable: bool,
    /// Decoded, normalized values without trimming, in document order.
    values: Vec<String>,
}

impl Values {
    /// First readable value, or `None` when absent or any occurrence is invalid.
    pub(crate) fn first(&self) -> Option<&str> {
        if self.readable {
            self.values.first().map(String::as_str)
        } else {
            None
        }
    }

    /// Number of readable RDF items, or zero when any occurrence is invalid.
    pub(crate) fn entry_count(&self) -> usize {
        if self.readable { self.values.len() } else { 0 }
    }
}

/// Read one property from the shared tree's top-level property view.
pub(crate) fn values(properties: &[Property<'_, '_>], namespace: &str, local_name: &str) -> Values {
    let mut present = false;
    let mut readable = true;
    let mut values = Vec::new();
    for property in properties {
        if property.namespace() != Some(namespace) || property.local_name() != local_name {
            continue;
        }
        present = true;
        match property {
            Property::Attribute(_) => {
                if let Some(value) = property.simple_value() {
                    values.push(value);
                } else {
                    readable = false;
                }
            }
            Property::Element(element) => {
                if let Some(mut property_values) = element_values(element) {
                    values.append(&mut property_values);
                } else {
                    readable = false;
                }
            }
        }
    }
    if !readable {
        values.clear();
    }
    Values {
        present,
        readable,
        values,
    }
}

/// Read a simple element or one direct RDF container. Any other nested markup
/// makes the value unreadable rather than flattening it into a property value.
fn element_values(element: &Element<'_>) -> Option<Vec<String>> {
    if let Some(text) = element.simple_text() {
        return Some(vec![text]);
    }
    let mut container = None;
    for node in element.children() {
        match node {
            Node::Element(child) if container.is_none() => container = Some(child),
            Node::Element(_) => return None,
            Node::Text(text) | Node::CData(text) if !xml_space(text) => return None,
            Node::Text(_) | Node::CData(_) => {}
        }
    }
    let container = container?;
    if container.namespace() != Some(RDF)
        || !matches!(container.local_name(), "Alt" | "Seq" | "Bag")
    {
        return None;
    }
    let mut values = Vec::new();
    for node in container.children() {
        match node {
            Node::Element(item) if item.namespace() == Some(RDF) && item.local_name() == "li" => {
                values.push(item.simple_text()?);
            }
            Node::Element(_) => return None,
            Node::Text(text) | Node::CData(text) if !xml_space(text) => return None,
            Node::Text(_) | Node::CData(_) => {}
        }
    }
    Some(values)
}

fn xml_space(text: &str) -> bool {
    text.bytes()
        .all(|byte| matches!(byte, b' ' | b'\t' | b'\r' | b'\n'))
}

#[cfg(test)]
mod tests {
    use super::{DC, PDF, Values, values};
    use pdf2::xmp_xml::{self, Property};

    fn read(packet: &[u8], namespace: &str, local_name: &str) -> Values {
        let document = xmp_xml::parse(packet).expect("valid shared XML tree");
        let properties = xmp_xml::properties(&document);
        values(&properties, namespace, local_name)
    }

    fn assert_values(values: Values, expected: &[&str]) {
        assert!(values.present);
        assert_eq!(values.values, expected);
    }

    #[test]
    fn alternate_prefixes_entities_and_attribute_normalization_use_shared_tree() {
        let packet = b"<m:xmpmeta xmlns:m='adobe:ns:meta/'><r:RDF xmlns:r='http://www.w3.org/1999/02/22-rdf-syntax-ns#' xmlns:p='http://ns.adobe.com/pdf/1.3/'><r:Description p:Producer='  A\tB&amp;&#66;&#x9;C  '/></r:RDF></m:xmpmeta>";
        assert_values(read(packet, PDF, "Producer"), &["  A B&B\tC  "]);
    }

    #[test]
    fn comments_cdata_and_nested_wrappers_cannot_spoof_properties() {
        let packet = br#"<m:xmpmeta xmlns:m='adobe:ns:meta/'><r:RDF xmlns:r='http://www.w3.org/1999/02/22-rdf-syntax-ns#' xmlns:p='http://ns.adobe.com/pdf/1.3/'><r:Description>
            <!-- <p:Producer>comment</p:Producer> -->
            <m:wrap><![CDATA[<p:Producer>cdata</p:Producer>]]></m:wrap>
            <m:wrap><p:Producer>nested</p:Producer></m:wrap>
            <p:Producer><![CDATA[right ]]></p:Producer>
            </r:Description></r:RDF></m:xmpmeta>"#;
        assert_values(read(packet, PDF, "Producer"), &["right "]);
    }

    #[test]
    fn nested_markup_is_present_but_not_flattened() {
        let packet = br#"<r:RDF xmlns:r='http://www.w3.org/1999/02/22-rdf-syntax-ns#' xmlns:p='http://ns.adobe.com/pdf/1.3/'><r:Description><p:Producer>valid</p:Producer><p:Producer>outer<p:Producer>inner</p:Producer></p:Producer></r:Description></r:RDF>"#;
        let document = xmp_xml::parse(packet).expect("valid nested XML");
        let properties: Vec<Property<'_, '_>> = xmp_xml::properties(&document);
        let values = values(&properties, PDF, "Producer");
        assert!(values.present);
        assert!(values.values.is_empty());
    }

    #[test]
    fn direct_rdf_items_preserve_whitespace_and_cardinality() {
        let packet = br#"<r:RDF xmlns:r='http://www.w3.org/1999/02/22-rdf-syntax-ns#' xmlns:d='http://purl.org/dc/elements/1.1/'><r:Description><d:creator><r:Seq><r:li>First </r:li><r:li>Second</r:li></r:Seq></d:creator></r:Description></r:RDF>"#;
        assert_values(read(packet, DC, "creator"), &["First ", "Second"]);
    }

    #[test]
    fn malformed_xml_is_rejected_by_the_shared_strict_parser() {
        for packet in [
            &b"<r:a x='1'y='2'/>"[..],
            &b"<r:a>&nbsp;</r:a>"[..],
            &b"<r:a></r:b>"[..],
            &b"<r:a>\xff</r:a>"[..],
        ] {
            assert!(xmp_xml::parse(packet).is_err());
        }
    }
}
