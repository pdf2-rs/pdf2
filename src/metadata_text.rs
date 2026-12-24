//! XMP text cleaning and XML entity decoding helpers.

use alloc::borrow::ToOwned;
use alloc::string::String;

pub(crate) fn clean(raw: &str) -> Option<String> {
    // CDATA is literal text: do not decode entities or scan for tags inside it.
    let trimmed = raw.trim();
    if let Some(inner) = trimmed.strip_prefix("<![CDATA[") {
        let text = inner.strip_suffix("]]>")?.trim().to_owned();
        return (!text.is_empty()).then_some(text);
    }
    // If an element contains nested markup (for example a simple `rdf:Seq`
    // with no `rdf:li`), take the text between the innermost tags.
    let raw = if raw.contains('<') {
        let start = raw.find('>')? + 1;
        let end = raw.rfind('<')?;
        if start > end {
            return None;
        }
        &raw[start..end]
    } else {
        raw
    };
    let decoded = decode_entities(raw).trim().to_owned();
    (!decoded.is_empty()).then_some(decoded)
}

/// Decode `&#nnn;` and `&#xhhh;`; malformed or out-of-range references are
/// left for the caller to copy as ordinary text.
fn numeric_entity(tail: &str) -> Option<(char, usize)> {
    let body = tail.strip_prefix("&#")?;
    let (digits, radix, prefix) = if let Some(hex) = body.strip_prefix(['x', 'X']) {
        (hex, 16, 3)
    } else {
        (body, 10, 2)
    };
    let end = digits.find(';')?;
    if end == 0 || end > 8 {
        return None;
    }
    let value = u32::from_str_radix(&digits[..end], radix).ok()?;
    let character = char::from_u32(value)?;
    Some((character, prefix + end + 1))
}

fn decode_entities(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(amp) = rest.find('&') {
        out.push_str(&rest[..amp]);
        let tail = &rest[amp..];
        if let Some((character, consumed)) = numeric_entity(tail) {
            out.push(character);
            rest = &tail[consumed..];
            continue;
        }
        let (replacement, consumed) = named_entity(tail).unwrap_or(("&", 1));
        out.push_str(replacement);
        rest = &tail[consumed..];
    }
    out.push_str(rest);
    out
}

fn named_entity(tail: &str) -> Option<(&'static str, usize)> {
    const ENTITIES: &[(&str, &str)] = &[
        ("&amp;", "&"),
        ("&lt;", "<"),
        ("&gt;", ">"),
        ("&quot;", "\""),
        ("&apos;", "'"),
        ("&nbsp;", "\u{00A0}"),
        ("&copy;", "©"),
        ("&reg;", "®"),
        ("&trade;", "™"),
        ("&hyphen;", "-"),
        ("&ndash;", "–"),
        ("&mdash;", "—"),
        ("&hellip;", "…"),
        ("&lsquo;", "‘"),
        ("&rsquo;", "’"),
        ("&ldquo;", "“"),
        ("&rdquo;", "”"),
        ("&laquo;", "«"),
        ("&raquo;", "»"),
        ("&bull;", "•"),
        ("&middot;", "·"),
        ("&sect;", "§"),
        ("&deg;", "°"),
        ("&plusmn;", "±"),
        ("&times;", "×"),
        ("&divide;", "÷"),
        ("&euro;", "€"),
        ("&pound;", "£"),
        ("&yen;", "¥"),
        ("&cent;", "¢"),
        ("&eacute;", "é"),
        ("&egrave;", "è"),
        ("&auml;", "ä"),
        ("&ouml;", "ö"),
        ("&uuml;", "ü"),
    ];
    ENTITIES
        .iter()
        .find_map(|(entity, value)| tail.strip_prefix(entity).map(|_| (*value, entity.len())))
}

#[cfg(test)]
mod tests {
    use crate::metadata::parse;

    #[test]
    fn reads_description_elements_and_language_alternatives() {
        let packet = br#"<?xpacket begin=''?>
<x:xmpmeta xmlns:x='adobe:ns:meta/'>
 <rdf:RDF xmlns:rdf='http://www.w3.org/1999/02/22-rdf-syntax-ns#'>
  <rdf:Description rdf:about='' xmlns:dc='http://purl.org/dc/elements/1.1/'
    xmlns:pdf='http://ns.adobe.com/pdf/1.3/'
    xmlns:xmp='http://ns.adobe.com/xap/1.0/'>
   <dc:title><rdf:Alt><rdf:li xml:lang='x-default'>A &amp; B</rdf:li></rdf:Alt></dc:title>
   <dc:creator><rdf:Seq><rdf:li>Ada</rdf:li><rdf:li>Grace</rdf:li></rdf:Seq></dc:creator>
   <pdf:Producer>pdf2 &lt;test&gt;</pdf:Producer>
   <xmp:CreateDate>2026-12-15T10:00:00Z</xmp:CreateDate>
  </rdf:Description>
 </rdf:RDF>
</x:xmpmeta><?xpacket end='w'?>"#;
        let fields = parse(packet).expect("parses");
        assert_eq!(fields.title.as_deref(), Some("A & B"));
        assert_eq!(fields.creator.as_deref(), Some("Ada"));
        assert_eq!(fields.producer.as_deref(), Some("pdf2 <test>"));
        assert_eq!(
            fields.creation_date.as_deref(),
            Some("2026-12-15T10:00:00Z")
        );
        assert_eq!(fields.modification_date, None);
    }

    #[test]
    fn numeric_character_references_decode_and_invalid_ones_stay_text() {
        let packet =
            br#"<rdf:Description dc:title="A &#38; B &#x3c; C &#xZZ; &#xD800; &#999999999999;"/>"#;
        let fields = parse(packet).expect("parses");
        assert_eq!(
            fields.title.as_deref(),
            Some("A & B < C &#xZZ; &#xD800; &#999999999999;")
        );
    }

    #[test]
    fn common_named_entities_decode_and_unknown_ones_stay_text() {
        let packet = br#"<rdf:Description><dc:title>A&nbsp;&mdash;&copy; &fake;</dc:title></rdf:Description>"#;
        let fields = parse(packet).expect("parses");
        assert_eq!(fields.title.as_deref(), Some("A\u{00A0}—© &fake;"));
    }

    #[test]
    fn cdata_is_literal_text() {
        let packet =
            br#"<rdf:Description><dc:title><![CDATA[A < B &amp; C]]></dc:title></rdf:Description>"#;
        let fields = parse(packet).expect("parses");
        assert_eq!(fields.title.as_deref(), Some("A < B &amp; C"));
    }

    #[test]
    fn reads_attribute_forms_and_refuses_oversized_packets() {
        let packet = br#"<rdf:Description xmp:ModifyDate="2026-12-16" dc:description="Short"/>"#;
        let fields = parse(packet).expect("parses");
        assert_eq!(fields.modification_date.as_deref(), Some("2026-12-16"));
        assert_eq!(fields.description.as_deref(), Some("Short"));
        let too_big = alloc::vec![b' '; (1 << 20) + 1];
        assert!(parse(&too_big).is_err());
    }

    #[test]
    fn element_and_li_end_tags_accept_xml_whitespace() {
        let packet = br#"<rdf:Description xmlns:dc="http://purl.org/dc/elements/1.1/"
            xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">
            <dc:title>Spaced</dc:title >
            <dc:description >Desc</dc:description >
            <dc:creator><rdf:Seq><rdf:li>Ada</rdf:li ></rdf:Seq></dc:creator>
        </rdf:Description>"#;
        let fields = parse(packet).expect("parses");
        assert_eq!(fields.title.as_deref(), Some("Spaced"));
        assert_eq!(fields.description.as_deref(), Some("Desc"));
        assert_eq!(fields.creator.as_deref(), Some("Ada"));
    }

    #[test]
    fn oversized_metadata_field_is_refused() {
        let value = "x".repeat(crate::caps::MAX_TEXT_BYTES + 1);
        let packet = format!("<rdf:Description><dc:title>{value}</dc:title></rdf:Description>");
        assert!(matches!(
            parse(packet.as_bytes()),
            Err(crate::Error::TooMany {
                what: "an XMP metadata field",
                ..
            })
        ));
    }
}
