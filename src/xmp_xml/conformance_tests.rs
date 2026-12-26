use super::*;

#[test]
fn strict_attribute_separation_and_declaration_qnames() {
    let separated = b"<a x='1'y='2'/>";
    assert!(parse(separated).is_err());
    assert!(parse_for_preservation(separated).is_ok());
    assert!(parse(b"<a x='1' y='2'/>").is_ok());
    assert!(parse(b"<a x='1'\ty='2'\n/>").is_ok());

    let declaration = b"<a xmlns:a:b='urn'/>";
    assert!(parse(declaration).is_err());
    assert!(parse_for_preservation(declaration).is_ok());
    assert!(parse(b"<a xmlns:a='urn'/>").is_ok());
    assert!(parse(b"<p:a xmlns:p='urn'><p:-b/></p:a>").is_err());
    assert!(parse(b"<p:a xmlns:p='urn'><p:b:c/></p:a>").is_err());
}

#[test]
fn strict_xml_characters_cover_comments_and_processing_instructions() {
    for packet in [
        &b"<a><!--\x01--></a>"[..],
        &b"<a><?p \x01?></a>"[..],
        &b"<a><![CDATA[\x01]]></a>"[..],
    ] {
        assert!(parse(packet).is_err());
        assert!(parse_for_preservation(packet).is_ok());
    }
    assert!(parse(b"<a>\t\n\r</a>").is_ok());
}

#[test]
fn strict_whitespace_is_only_xml_space() {
    for packet in [
        &b"\xc2\xa0<a/>"[..],
        &b"<a/>\xc2\xa0"[..],
        &b"<a></a\xc2\xa0>"[..],
    ] {
        assert!(parse(packet).is_err());
        assert!(parse_for_preservation(packet).is_ok());
    }
    assert!(parse(b" \t\r\n<a></a\n>\r\n").is_ok());
}

#[test]
fn xml_declarations_have_a_strict_grammar_and_position() {
    assert!(
        parse(b"\xef\xbb\xbf<?xml version='1.0' encoding='UTF-8' standalone='yes'?><a/>").is_ok()
    );
    assert!(parse(b"<?xml version='1.0' standalone='no' ?><a/>").is_ok());
    assert!(parse(b"<?xml-stylesheet href='style'?><a/>").is_ok());
    for packet in [
        &b"<?xml?><a/>"[..],
        &b"<?xml foo='bar'?><a/>"[..],
        &b"<?xml version='1.1'?><a/>"[..],
        &b"<?xml version='1.0' encoding='ISO-8859-1'?><a/>"[..],
        &b"<?xml version='1.0' standalone='maybe'?><a/>"[..],
        &b"<?xml standalone='yes'?><a/>"[..],
        &b"<?XML version='1.0'?><a/>"[..],
        &b"<a/><?xml version='1.0'?>"[..],
        &b"<?xml version='1.0'?><a/><?xml version='1.0'?>"[..],
    ] {
        assert!(
            parse(packet).is_err(),
            "accepted {:?}",
            String::from_utf8_lossy(packet)
        );
    }
}

#[test]
fn xml_name_and_name_char_productions_are_independent_of_alphabetic() {
    assert!(parse("<a\u{300}/>".as_bytes()).is_ok());
    assert!(parse("<a\u{203f}/>".as_bytes()).is_ok());
    assert!(parse("<\u{10000}/>".as_bytes()).is_ok());
    assert!(parse("<\u{aa}/>".as_bytes()).is_err());
    assert!(parse("<a\u{aa}/>".as_bytes()).is_err());
    // Legacy preservation keeps its former Unicode-alphabetic behavior.
    assert!(parse_for_preservation("<\u{aa}/>".as_bytes()).is_ok());
}

#[test]
fn strict_values_apply_xml_normalization_after_entity_boundaries() {
    let document = parse(b"<a x='  A\tB\nC\r\nD&#x9;E&amp;&#66;  '>a\r\nb\rc&#10;d</a>")
        .expect("valid normalized XML");
    let root = document.root();
    assert_eq!(
        root.attribute("x").expect("attribute").value(),
        "  A B C D\tE&B  "
    );
    assert_eq!(root.simple_text().as_deref(), Some("a\nb\nc\nd"));
    let cdata = parse(b"<a><![CDATA[a\r\nb\rc&amp;]]></a>").expect("valid CDATA");
    assert_eq!(cdata.root().simple_text().as_deref(), Some("a\nb\nc&amp;"));
}

fn property_packet(attributes: &str, body: &str) -> String {
    format!(
        "<x:xmpmeta xmlns:x='adobe:ns:meta/'><rdf:RDF xmlns:rdf='http://www.w3.org/1999/02/22-rdf-syntax-ns#' xmlns:i='urn:id' xmlns:id='urn:id' xmlns:x='urn:x'><rdf:Description {attributes}>{body}</rdf:Description></rdf:RDF></x:xmpmeta>"
    )
}

#[test]
fn property_reads_use_namespaces_entities_and_all_simple_forms() {
    let packet = property_packet(
        "i:conformance='&#x62;' i:note='A&amp;&#66;'",
        "<i:part> &#50; </i:part><x:wrap><i:part>9</i:part></x:wrap><i:part>4</i:part>",
    );
    let document = parse(packet.as_bytes()).expect("valid properties");
    assert_eq!(property_values(&document, "urn:id", "part"), [" 2 ", "4"]);
    assert_eq!(property_values(&document, "urn:id", "conformance"), ["b"]);
    assert_eq!(property_values(&document, "urn:id", "note"), ["A&B"]);
    assert!(property_values(&document, "urn:other", "part").is_empty());
    assert!(has_property(&document, "urn:id", "conformance"));
}

#[test]
fn alternating_prefixes_do_not_change_top_level_property_context() {
    let packet = property_packet(
        "i:part='2'",
        "<i:conformance>b</i:conformance><x:wrapper rdf:parseType='Resource'><id:part>9</id:part></x:wrapper>",
    )
    .replace(
        "</rdf:RDF>",
        "<rdf:Description><id:part>4</id:part></rdf:Description></rdf:RDF>",
    );
    let document = parse(packet.as_bytes()).expect("valid alternating prefixes");
    assert_eq!(property_values(&document, "urn:id", "part"), ["2", "4"]);
    assert_eq!(property_values(&document, "urn:id", "conformance"), ["b"]);
}

#[test]
fn comments_cdata_and_attribute_looking_text_do_not_create_properties() {
    let packet = property_packet(
        "",
        "<!-- <i:part>4</i:part> --><x:text><![CDATA[<i:part>4</i:part>]]></x:text><x:text>i:part='4'</x:text><i:part><![CDATA[2]]></i:part>",
    );
    let document = parse(packet.as_bytes()).expect("valid XML");
    assert_eq!(property_values(&document, "urn:id", "part"), ["2"]);
    assert!(!has_property(&document, "urn:id", "conformance"));
}

#[test]
fn nested_struct_fields_are_not_top_level_properties() {
    let packet = property_packet(
        "",
        "<x:wrapper rdf:parseType='Resource'><i:part>2</i:part><i:conformance>b</i:conformance></x:wrapper>",
    );
    let document = parse(packet.as_bytes()).expect("valid nested struct");
    assert!(property_values(&document, "urn:id", "part").is_empty());
    assert!(property_values(&document, "urn:id", "conformance").is_empty());
    assert!(!has_property(&document, "urn:id", "part"));
    let direct = properties(&document);
    assert_eq!(direct.len(), 1);
    assert_eq!(direct[0].local_name(), "wrapper");
}

#[test]
fn nested_markup_is_present_but_not_flattened_into_a_simple_value() {
    let packet = property_packet("", "<i:part>2<i:part>4</i:part></i:part>");
    let document = parse(packet.as_bytes()).expect("valid XML");
    assert!(has_property(&document, "urn:id", "part"));
    assert!(property_values(&document, "urn:id", "part").is_empty());
    let outer = properties(&document)
        .into_iter()
        .find(|property| (*property).local_name() == "part")
        .expect("direct property");
    assert_eq!(outer.simple_value(), None);
}

#[test]
fn aggregate_node_bounds_include_comments_cdata_pis_and_text() {
    for fragment in ["<!--x-->", "<![CDATA[x]]>", "<?p?>", "x<!-- -->"] {
        let mut packet = String::from("<r>");
        for _ in 0..33_000 {
            packet.push_str(fragment);
        }
        packet.push_str("</r>");
        assert!(
            matches!(
                parse(packet.as_bytes()),
                Err(Error::TooMany {
                    what: "XMP XML nodes",
                    ..
                })
            ),
            "fragment {fragment:?} was not node-bounded"
        );
    }
}

#[test]
fn aggregate_attribute_bound_spans_elements() {
    let mut packet = String::from("<r>");
    for _ in 0..257 {
        packet.push_str("<a");
        for index in 0..256 {
            packet.push_str(&format!(" p{index}='v'"));
        }
        packet.push_str("/>");
    }
    packet.push_str("</r>");
    assert!(matches!(
        parse(packet.as_bytes()),
        Err(Error::TooMany {
            what: "XMP XML total attributes",
            ..
        })
    ));
}

#[test]
fn namespace_expansion_cannot_amplify_decoded_tree_bytes() {
    let uri = format!("urn:{}", "x".repeat(600_000));
    let mut packet = format!("<r xmlns:p='{uri}'>");
    for _ in 0..8 {
        packet.push_str("<p:a/>");
    }
    packet.push_str("</r>");
    assert!(packet.len() <= MAX_XMP_BYTES);
    assert!(matches!(
        parse(packet.as_bytes()),
        Err(Error::TooMany {
            what: "XMP XML decoded tree bytes",
            ..
        })
    ));
}
