//! Structured reads of the catalog's XMP `/Metadata` packet (14.3.2).

use alloc::borrow::ToOwned;
use alloc::string::String;
use alloc::vec::Vec;

use crate::error::{Error, Result};
use crate::metadata_attr::attribute;

/// How large an XMP packet this reader will scan.
pub(crate) const MAX_XMP_BYTES: usize = 1 << 20;

/// The document metadata fields read from the XMP packet.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct XmpMetadata {
    /// `dc:title` — the document title.
    pub title: Option<String>,
    /// `dc:creator` — the first creator entry.
    pub creator: Option<String>,
    /// `dc:description` — the description.
    pub description: Option<String>,
    /// `pdf:Producer` — the producing application.
    pub producer: Option<String>,
    /// `xmp:CreateDate` — the creation date string.
    pub creation_date: Option<String>,
    /// `xmp:ModifyDate` — the modification date string.
    pub modification_date: Option<String>,
}

/// The structured metadata fields written by
/// [`crate::MutableDocument::set_metadata_fields`].
///
/// The reader ([`Document::metadata_fields`](crate::Document::metadata_fields))
/// returns the same type, so a read packet can be edited and written back
/// unchanged. A `None` field is omitted from the packet; an empty `Some("")`
/// is refused so absence has one representation.
pub type MetadataFields = XmpMetadata;

/// Parse the fields this crate exposes from an XMP packet.
pub(crate) fn parse(packet: &[u8]) -> Result<XmpMetadata> {
    if packet.len() > MAX_XMP_BYTES {
        return Err(Error::TooMany {
            what: "XMP metadata bytes",
            limit: MAX_XMP_BYTES,
        });
    }
    let text = String::from_utf8_lossy(packet);
    let fields = XmpMetadata {
        title: field(&text, b"dc:title"),
        creator: field(&text, b"dc:creator"),
        description: field(&text, b"dc:description"),
        producer: field(&text, b"pdf:Producer"),
        creation_date: field(&text, b"xmp:CreateDate"),
        modification_date: field(&text, b"xmp:ModifyDate"),
    };
    let values = [
        &fields.title,
        &fields.creator,
        &fields.description,
        &fields.producer,
        &fields.creation_date,
        &fields.modification_date,
    ];
    if values
        .into_iter()
        .flatten()
        .any(|value| value.len() > crate::caps::MAX_TEXT_BYTES)
    {
        return Err(Error::TooMany {
            what: "an XMP metadata field",
            limit: crate::caps::MAX_TEXT_BYTES,
        });
    }
    Ok(fields)
}

/// Render `fields` as an XMP packet, preserving the PDF/A identification
/// properties when the existing packet carried them.
pub(crate) fn render(
    fields: &XmpMetadata,
    pdfa_part: Option<&str>,
    pdfa_conformance: Option<&str>,
) -> Result<Vec<u8>> {
    let mut out = String::new();
    out.push_str("<?xpacket begin='\u{feff}' id='W5M0MpCehiHzreSzNTczkc9d'?>\n");
    out.push_str("<x:xmpmeta xmlns:x=\"adobe:ns:meta/\">\n");
    out.push_str(" <rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\n");
    out.push_str("  <rdf:Description rdf:about=\"\" xmlns:dc=\"http://purl.org/dc/elements/1.1/\" xmlns:pdf=\"http://ns.adobe.com/pdf/1.3/\" xmlns:xmp=\"http://ns.adobe.com/xap/1.0/\"");
    if pdfa_part.is_some() || pdfa_conformance.is_some() {
        out.push_str(" xmlns:pdfaid=\"http://www.aiim.org/pdfa/ns/id/\"");
    }
    out.push_str(">\n");
    push_alt(&mut out, "dc:title", fields.title.as_deref())?;
    if let Some(creator) = fields.creator.as_deref() {
        out.push_str("   <dc:creator><rdf:Seq><rdf:li>");
        escape(field_text(creator)?, &mut out);
        out.push_str("</rdf:li></rdf:Seq></dc:creator>\n");
    }
    push_alt(&mut out, "dc:description", fields.description.as_deref())?;
    push_simple(&mut out, "pdf:Producer", fields.producer.as_deref())?;
    push_simple(&mut out, "xmp:CreateDate", fields.creation_date.as_deref())?;
    push_simple(
        &mut out,
        "xmp:ModifyDate",
        fields.modification_date.as_deref(),
    )?;
    push_simple(&mut out, "pdfaid:part", pdfa_part)?;
    push_simple(&mut out, "pdfaid:conformance", pdfa_conformance)?;
    out.push_str("  </rdf:Description>\n </rdf:RDF>\n</x:xmpmeta>\n<?xpacket end=\"w\"?>");
    let packet = out.into_bytes();
    if packet.len() > MAX_XMP_BYTES {
        return Err(Error::TooMany {
            what: "XMP metadata bytes",
            limit: MAX_XMP_BYTES,
        });
    }
    Ok(packet)
}

fn field_text(value: &str) -> Result<&str> {
    if value.is_empty() {
        return Err(Error::malformed("an XMP metadata field must not be empty"));
    }
    if value.len() > crate::caps::MAX_TEXT_BYTES {
        return Err(Error::TooMany {
            what: "an XMP metadata field",
            limit: crate::caps::MAX_TEXT_BYTES,
        });
    }
    Ok(value)
}

fn escape(value: &str, out: &mut String) {
    for character in value.chars() {
        match character {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            other => out.push(other),
        }
    }
}

fn push_simple(out: &mut String, name: &str, value: Option<&str>) -> Result<()> {
    let Some(value) = value else {
        return Ok(());
    };
    let escaped = field_text(value)?;
    out.push_str("   <");
    out.push_str(name);
    out.push('>');
    escape(escaped, out);
    out.push_str("</");
    out.push_str(name);
    out.push_str(">\n");
    Ok(())
}

fn push_alt(out: &mut String, name: &str, value: Option<&str>) -> Result<()> {
    let Some(value) = value else {
        return Ok(());
    };
    let escaped = field_text(value)?;
    out.push_str("   <");
    out.push_str(name);
    out.push_str("><rdf:Alt><rdf:li xml:lang=\"x-default\">");
    escape(escaped, out);
    out.push_str("</rdf:li></rdf:Alt></");
    out.push_str(name);
    out.push_str(">\n");
    Ok(())
}

/// The PDF/A identification properties carried by an existing packet, when
/// present: `pdfaid:part` and `pdfaid:conformance`.
pub(crate) fn pdfa_identification(packet: &[u8]) -> (Option<String>, Option<String>) {
    if packet.len() > MAX_XMP_BYTES {
        return (None, None);
    }
    let text = String::from_utf8_lossy(packet);
    (
        field(&text, b"pdfaid:part"),
        field(&text, b"pdfaid:conformance"),
    )
}

fn field(text: &str, name: &[u8]) -> Option<String> {
    let name = core::str::from_utf8(name).ok()?;
    element(text, name).or_else(|| attribute(text, name))
}

/// Byte offset of the next `<` that opens markup, skipping comments, CDATA
/// sections, processing instructions and declarations: markup inside them is
/// text, not a property or an attribute.
pub(crate) fn next_markup(text: &str, from: usize) -> Option<usize> {
    let mut search = from;
    while let Some(offset) = text[search..].find('<') {
        let start = search + offset;
        let rest = &text[start..];
        let (body, close) = if let Some(body) = rest.strip_prefix("<!--") {
            (body, "-->")
        } else if let Some(body) = rest.strip_prefix("<![CDATA[") {
            (body, "]]>")
        } else if let Some(body) = rest.strip_prefix("<?") {
            (body, "?>")
        } else if let Some(body) = rest.strip_prefix("<!") {
            (body, ">")
        } else {
            return Some(start);
        };
        let open = rest.len() - body.len();
        search = body
            .find(close)
            .map_or(text.len(), |end| start + open + end + close.len());
    }
    None
}

fn element(text: &str, name: &str) -> Option<String> {
    let mut search = 0;
    while let Some(start) = next_markup(text, search) {
        let after_name = start + 1 + name.len();
        if text.get(start + 1..after_name) != Some(name) {
            search = start + 1;
            continue;
        }
        let tail = text.get(after_name..)?;
        let boundary = tail.as_bytes().first().copied()?;
        if boundary != b'>' && boundary != b'/' && !boundary.is_ascii_whitespace() {
            search = after_name;
            continue;
        }
        let tag_end = after_name + text[after_name..].find('>')?;
        if text[..=tag_end].ends_with("/>") {
            search = tag_end + 1;
            continue;
        }
        let content_start = tag_end + 1;
        let content_end = find_closing(text, name, content_start)?;
        let inner = &text[content_start..content_end];
        if let Some(value) = first_li(inner) {
            return clean(&value);
        }
        return clean(inner);
    }
    None
}

fn find_closing(text: &str, name: &str, from: usize) -> Option<usize> {
    let mut search = from;
    while let Some(offset) = text[search..].find("</") {
        let start = search + offset;
        let after_name = start + 2 + name.len();
        if text.get(start + 2..after_name) == Some(name)
            && let Some(tail) = text.get(after_name..)
            && let Some(boundary) = tail.as_bytes().first()
            && (*boundary == b'>' || boundary.is_ascii_whitespace())
            && tail.contains('>')
        {
            return Some(start);
        }
        search = start + 2;
    }
    None
}

fn first_li(inner: &str) -> Option<String> {
    let mut search = 0;
    while let Some(offset) = inner[search..].find('<') {
        let start = search + offset;
        let rest = inner.get(start + 1..)?;
        let name = if rest.starts_with("rdf:li") {
            "rdf:li"
        } else if rest.starts_with("li") {
            "li"
        } else {
            search = start + 1;
            continue;
        };
        let after = start + 1 + name.len();
        let boundary = inner.as_bytes().get(after).copied()?;
        if boundary == b'>' || boundary == b'/' || boundary.is_ascii_whitespace() {
            let tag_end = after + inner[after..].find('>')?;
            if inner[..=tag_end].ends_with("/>") {
                return None;
            }
            let content_start = tag_end + 1;
            let end = find_closing(inner, name, content_start)?;
            return Some(inner[content_start..end].to_owned());
        }
        search = start + 1;
    }
    None
}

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
    use super::parse;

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
