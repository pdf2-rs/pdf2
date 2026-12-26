use super::*;

#[test]
fn reads_shorthand_cdata_and_attribute_entities() {
    let document = parse(
        br#"<?xpacket begin=""?><rdf:RDF xmlns:rdf="urn:r" xmlns:x="urn:x"><rdf:Description rdf:parseType="Resource" xml:lang="en"><x:A a="1&amp;2"><![CDATA[x<y]]></x:A><x:B/></rdf:Description></rdf:RDF>"#,
    )
    .expect("valid XML");
    let rdf = document.root();
    let Node::Element(description) = &rdf.children()[0] else {
        panic!("description")
    };
    assert_eq!(
        description.attribute("xml:lang").expect("lang").value(),
        "en"
    );
    assert_eq!(description.children().len(), 2);
    let Node::Element(a) = &description.children()[0] else {
        panic!("attribute entity element")
    };
    assert_eq!(a.attribute("a").expect("decoded attribute").value(), "1&2");
    assert_eq!(a.simple_text().as_deref(), Some("x<y"));
}

#[test]
fn rejects_malformed_xml() {
    assert!(parse(b"<a><b></a>").is_err());
    assert!(parse(b"<a x='&unknown;'/>").is_err());
    assert!(parse(b"<a>&#0;</a>").is_err());
    assert!(parse(b"<a>&#+65;</a>").is_err());
    assert!(parse(b"<!DOCTYPE a><a/>").is_err());
    assert!(parse(b"<p:a xmlns:p='urn:one'><p:b xmlns:p='urn:two'/></p:a>").is_ok());
    assert!(parse(b"<p:a/>").is_err());
}

#[test]
fn preservation_keeps_legacy_namespace_behavior() {
    let packet = b"<rdf:RDF xmlns:rdf='urn:rdf' xmlns:xml='x'/>";
    assert!(parse(packet).is_err());
    assert!(parse_for_preservation(packet).is_ok());
}

#[test]
fn accepts_an_xml_declaration_after_a_bom() {
    assert!(parse(b"\xef\xbb\xbf<?xml version='1.0'?><a/>").is_ok());
}

#[test]
fn preserves_depth_element_and_attribute_bounds() {
    let mut deep = "<a>".repeat(128);
    deep.push_str(&"</a>".repeat(128));
    assert!(parse(deep.as_bytes()).is_ok());
    let mut too_deep = "<a>".repeat(129);
    too_deep.push_str(&"</a>".repeat(129));
    assert!(parse(too_deep.as_bytes()).is_err());
    assert!(parse_for_preservation(too_deep.as_bytes()).is_err());

    let mut attributes = String::from("<a");
    for index in 0..256 {
        attributes.push_str(&format!(" p{index}='v'"));
    }
    attributes.push_str("/>");
    assert!(parse(attributes.as_bytes()).is_ok());
    attributes.truncate(attributes.len() - 2);
    attributes.push_str(" p256='v'/>");
    assert!(parse(attributes.as_bytes()).is_err());

    let mut elements = String::from("<r>");
    elements.push_str(&"<a/>".repeat(16_383));
    elements.push_str("</r>");
    assert!(parse(elements.as_bytes()).is_ok());
    elements = String::from("<r>");
    elements.push_str(&"<a/>".repeat(16_384));
    elements.push_str("</r>");
    assert!(parse(elements.as_bytes()).is_err());
}

#[test]
fn resolves_namespace_rebinding_and_unprefixed_attributes() {
    let document = parse(
        b"<a xmlns='urn:one' xmlns:p='urn:one' plain='v'><p:child xmlns:p='urn:two'><p:leaf/></p:child></a>",
    )
    .expect("valid namespaces");
    let root = document.root();
    assert_eq!(root.namespace(), Some("urn:one"));
    assert_eq!(root.attribute("plain").expect("plain").namespace(), None);
    let Node::Element(child) = &root.children()[0] else {
        panic!("child")
    };
    assert_eq!(child.namespace(), Some("urn:two"));
    let Node::Element(leaf) = &child.children()[0] else {
        panic!("leaf")
    };
    assert_eq!(leaf.namespace(), Some("urn:two"));
}
