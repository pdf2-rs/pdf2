"""Generate clean and damaged PDF/A XMP syntax and extension-schema fixtures."""

from pathlib import Path
import zlib

from make_pdfa_damaged import _pdf, _stream
from make_pdfa_validation4 import _base


EXTENSION = b"http://www.aiim.org/pdfa/ns/extension/"
SCHEMA = b"http://www.aiim.org/pdfa/ns/schema#"
PROPERTY = b"http://www.aiim.org/pdfa/ns/property#"
TYPE = b"http://www.aiim.org/pdfa/ns/type#"
FIELD = b"http://www.aiim.org/pdfa/ns/field#"


def _packet(body=b"", part=b"2"):
    if part == b"4":
        identification = b"<pdfaid:part>4</pdfaid:part><pdfaid:rev>2020</pdfaid:rev>"
    else:
        identification = (
            b"<pdfaid:part>" + part + b"</pdfaid:part>"
            b"<pdfaid:conformance>b</pdfaid:conformance>"
        )
    return (
        b"<?xpacket begin='\xef\xbb\xbf' id='W5M0MpCehiHzreSzNTczkc9d'?>"
        b"<x:xmpmeta xmlns:x='adobe:ns:meta/'>"
        b"<rdf:RDF xmlns:rdf='http://www.w3.org/1999/02/22-rdf-syntax-ns#'>"
        b"<rdf:Description rdf:about='' xmlns:pdfaid='http://www.aiim.org/pdfa/ns/id/'>"
        + identification
        + b"</rdf:Description>"
        + body
        + b"</rdf:RDF></x:xmpmeta><?xpacket end='w'?>"
    )


def _extension_body():
    return (
        b"<rdf:Description rdf:about='' xmlns:ex='urn:outer'>"
        b"<ex:outer>rebinding control</ex:outer></rdf:Description>"
        b"<rdf:Description rdf:about='' xmlns:ex='https://example.com/ns#'>"
        b"<ex:rating xml:lang='en'>5</ex:rating></rdf:Description>"
        b"<rdf:Description rdf:about='' "
        b"xmlns:pdfaExtension='" + EXTENSION + b"' "
        b"xmlns:pdfaSchema='" + SCHEMA + b"' "
        b"xmlns:pdfaProperty='" + PROPERTY + b"' "
        b"xmlns:pdfaType='" + TYPE + b"' "
        b"xmlns:pdfaField='" + FIELD + b"'>"
        b"<pdfaExtension:schemas><rdf:Bag>"
        b"<rdf:li rdf:parseType='Resource'>"
        b"<pdfaSchema:schema>Example extension schema</pdfaSchema:schema>"
        b"<pdfaSchema:namespaceURI rdf:resource='https://example.com/ns#'/>"
        b"<pdfaSchema:prefix>ex</pdfaSchema:prefix>"
        b"<pdfaSchema:property><rdf:Seq>"
        b"<rdf:li><rdf:Description "
        b"pdfaProperty:name='rating' pdfaProperty:valueType='Text' "
        b"pdfaProperty:category='external' pdfaProperty:description='Rating' "
        b"xml:lang='en'/></rdf:li>"
        b"<rdf:li rdf:parseType='Resource'>"
        b"<pdfaProperty:name>review</pdfaProperty:name>"
        b"<pdfaProperty:valueType>Seq Review</pdfaProperty:valueType>"
        b"<pdfaProperty:category>internal</pdfaProperty:category>"
        b"<pdfaProperty:description>Review list</pdfaProperty:description>"
        b"</rdf:li>"
        b"<rdf:li rdf:parseType='Resource'>"
        b"<pdfaProperty:name>dimensions</pdfaProperty:name>"
        b"<pdfaProperty:valueType>Dimensions</pdfaProperty:valueType>"
        b"<pdfaProperty:category>external</pdfaProperty:category>"
        b"<pdfaProperty:description>Dimensions</pdfaProperty:description>"
        b"</rdf:li>"
        b"<rdf:li rdf:parseType='Resource'>"
        b"<pdfaProperty:name>orientation</pdfaProperty:name>"
        b"<pdfaProperty:valueType>Closed Choice of Integer</pdfaProperty:valueType>"
        b"<pdfaProperty:category>external</pdfaProperty:category>"
        b"<pdfaProperty:description>Orientation</pdfaProperty:description>"
        b"</rdf:li></rdf:Seq></pdfaSchema:property>"
        b"<pdfaSchema:valueType><rdf:Seq>"
        b"<rdf:li rdf:parseType='Resource' "
        b"pdfaType:type='Review' pdfaType:namespaceURI='https://example.com/type#' "
        b"pdfaType:prefix='ext' pdfaType:description='Review structure'>"
        b"<pdfaType:field><rdf:Seq><rdf:li rdf:parseType='Resource'>"
        b"<pdfaField:name>stars</pdfaField:name>"
        b"<pdfaField:valueType>Integer</pdfaField:valueType>"
        b"<pdfaField:description></pdfaField:description>"
        b"</rdf:li></rdf:Seq></pdfaType:field>"
        b"</rdf:li></rdf:Seq></pdfaSchema:valueType>"
        b"</rdf:li></rdf:Bag></pdfaExtension:schemas></rdf:Description>"
    )


def _damaged_extension_body():
    body = _extension_body()
    body = body.replace(b"<pdfaSchema:schema>", b"<s:schema xmlns:s='" + SCHEMA + b"'>", 1)
    body = body.replace(b"</pdfaSchema:schema>", b"</s:schema>", 1)
    body = body.replace(
        b"<pdfaSchema:namespaceURI rdf:resource='https://example.com/ns#'/>", b"", 1
    )
    body = body.replace(b"pdfaProperty:category='external'", b"pdfaProperty:category='invalid'", 1)
    body = body.replace(b"xml:lang='en'/>", b"xml:lang='en' pdfaProperty:unexpected='x'/>", 1)
    body = body.replace(b"pdfaType:prefix='ext'", b"pdfaType:prefix='bad prefix'", 1)
    body = body.replace(
        b"<pdfaField:name>stars</pdfaField:name>",
        b"<pdfaField:name xmlns:pdfaField='urn:wrong'>stars</pdfaField:name>",
        1,
    )
    body = body.replace(b"<pdfaField:valueType>Integer</pdfaField:valueType>", b"<pdfaField:valueType>Unknown</pdfaField:valueType>", 1)
    return body


def _required_body():
    return (
        b"<rdf:Description rdf:about='' "
        b"xmlns:pdfaExtension='" + EXTENSION + b"' "
        b"xmlns:pdfaSchema='" + SCHEMA + b"' "
        b"xmlns:pdfaProperty='" + PROPERTY + b"' "
        b"xmlns:pdfaType='" + TYPE + b"' "
        b"xmlns:pdfaField='" + FIELD + b"'>"
        b"<pdfaExtension:schemas><rdf:Bag>"
        # Missing all required schema entries, plus a valueType that is not Seq.
        b"<rdf:li rdf:parseType='Resource'>"
        b"<pdfaSchema:valueType><rdf:Bag/></pdfaSchema:valueType>"
        b"</rdf:li>"
        # Complete schema entries around incomplete property/type/field items.
        b"<rdf:li rdf:parseType='Resource'>"
        b"<pdfaSchema:schema>Required entries</pdfaSchema:schema>"
        b"<pdfaSchema:namespaceURI>https://example.com/required#</pdfaSchema:namespaceURI>"
        b"<pdfaSchema:prefix>req</pdfaSchema:prefix>"
        b"<pdfaSchema:property><rdf:Seq><rdf:li rdf:parseType='Resource'/></rdf:Seq></pdfaSchema:property>"
        b"<pdfaSchema:valueType><rdf:Seq>"
        # All scalar type entries are absent; its field item lacks every entry.
        b"<rdf:li rdf:parseType='Resource'>"
        b"<pdfaType:field><rdf:Seq><rdf:li rdf:parseType='Resource'/></rdf:Seq></pdfaType:field>"
        b"</rdf:li>"
        # Complete scalar type entries, but field is a Bag instead of a Seq.
        b"<rdf:li rdf:parseType='Resource'>"
        b"<pdfaType:type>Complete</pdfaType:type>"
        b"<pdfaType:namespaceURI>https://example.com/complete#</pdfaType:namespaceURI>"
        b"<pdfaType:prefix>complete</pdfaType:prefix>"
        b"<pdfaType:description></pdfaType:description>"
        b"<pdfaType:field><rdf:Bag/></pdfaType:field>"
        b"</rdf:li></rdf:Seq></pdfaSchema:valueType>"
        b"</rdf:li></rdf:Bag></pdfaExtension:schemas></rdf:Description>"
    )


def _damaged_container_body():
    body = _extension_body()
    body = body.replace(b"xmlns:pdfaExtension=", b"xmlns:pe=", 1)
    body = body.replace(b"<pdfaExtension:schemas>", b"<pe:schemas>", 1)
    body = body.replace(b"</pdfaExtension:schemas>", b"</pe:schemas>", 1)
    body = body.replace(b"<rdf:Bag>", b"<rdf:Seq>", 1)
    body = body.replace(b"</rdf:Bag>", b"</rdf:Seq>", 1)
    return body


def _with_packet(objects, packet, extra=b""):
    objects[6] = _stream(b"/Type /Metadata /Subtype /XML" + extra, packet)


def _write_pair(write, stem, part, header, body):
    header, objects = _base(b"q Q", part=part, header=header)
    _with_packet(objects, _packet(body, part))
    _pdf(write, stem + "-clean-xmp-extension.pdf", header, objects)
    header, objects = _base(b"q Q", part=part, header=header)
    _with_packet(objects, _packet(_damaged_extension_body(), part))
    _pdf(write, stem + "-damaged-xmp-extension.pdf", header, objects)
    header, objects = _base(b"q Q", part=part, header=header)
    _with_packet(objects, _packet(_required_body(), part))
    _pdf(write, stem + "-damaged-xmp-required.pdf", header, objects)
    header, objects = _base(b"q Q", part=part, header=header)
    _with_packet(objects, _packet(_damaged_container_body(), part))
    _pdf(write, stem + "-damaged-xmp-container.pdf", header, objects)


def make_pdfa_validation16(write):
    for part, stem, header in [
        (b"1", "pdfa1b", b"%PDF-1.4"),
        (b"2", "pdfa2b", b"%PDF-1.7"),
        (b"3", "pdfa3b", b"%PDF-1.7"),
    ]:
        _write_pair(write, stem, part, header, _extension_body())

    header, objects = _base(b"q Q")
    _with_packet(objects, _packet())
    _pdf(write, "pdfa2b-clean-xmp-syntax.pdf", header, objects)
    header, objects = _base(b"q Q")
    _with_packet(objects, _packet(b"<rdf:Description><pdfaid:part>2</rdf:Description>"))
    _pdf(write, "pdfa2b-damaged-xmp-syntax.pdf", header, objects)

    # PDF/A-4 has well-formedness rules but no extension-schema container clause.
    header, objects = _base(b"q Q", part=b"4", header=b"%PDF-2.0")
    _with_packet(objects, _packet(_damaged_extension_body(), b"4"))
    _pdf(write, "pdfa4-damaged-xmp-extension.pdf", header, objects)
    header, objects = _base(b"q Q", part=b"4", header=b"%PDF-2.0")
    _with_packet(objects, _packet(b"<rdf:Description><pdfaid:part>4</rdf:Description>", b"4"))
    _pdf(write, "pdfa4-damaged-xmp-syntax.pdf", header, objects)
    header, objects = _base(
        b"q Q",
        part=b"4",
        header=b"%PDF-2.0",
        extra=[_stream(
            b"/Type /Metadata /Subtype /XML",
            _packet(b"<rdf:Description><pdfaid:rev>2020</rdf:Description>", b"4"),
        )],
    )
    _with_packet(objects, _packet(b"", b"4"))
    _pdf(write, "pdfa4-damaged-xmp-secondary-syntax.pdf", header, objects)

    header, objects = _base(b"q Q", part=b"1", header=b"%PDF-1.4")
    objects[6] = _stream(
        b"/Type /Metadata /Subtype /XML",
        _packet(b"<rdf:Description><pdfaid:part>1</rdf:Description>", b"1"),
    )
    _pdf(write, "pdfa1b-damaged-xmp-syntax.pdf", header, objects)

    # A second, non-catalog metadata stream proves that PDF/A-1's /Filter ban
    # covers every metadata stream, not only the document packet.
    header, objects = _base(
        b"q Q",
        part=b"1",
        header=b"%PDF-1.4",
        extra=[_stream(
            b"/Type /Metadata /Subtype /XML /Filter /FlateDecode",
            zlib.compress(_packet(b"", b"1")),
        )],
    )
    _with_packet(objects, _packet(b"", b"1"))
    _pdf(write, "pdfa1b-damaged-xmp-filter.pdf", header, objects)

    from make_pdfa_xmp_audit import make_pdfa_xmp_audit
    make_pdfa_xmp_audit()


if __name__ == "__main__":
    directory = Path(__file__).resolve().parent
    make_pdfa_validation16(lambda name, data: (directory / name).write_bytes(data))
