"""Generated regressions for the post-merge XMP validation audit."""

from pathlib import Path
import zlib

from make_pdfa_damaged import _pdf, _stream
from make_pdfa_validation4 import _base


def _write(write, name, packet, part=b"2", compressed=False, truncated=False):
    header = {b"1": b"%PDF-1.4", b"4": b"%PDF-2.0"}.get(part, b"%PDF-1.7")
    header, objects = _base(b"q Q", part=part, header=header)
    data = zlib.compress(packet) if compressed else packet
    if truncated:
        data = data[:-4]  # Remove the zlib trailer; full decode must be incomplete.
    entries = b"/Type /Metadata /Subtype /XML"
    if compressed:
        entries += b" /Filter /FlateDecode"
    objects[6] = _stream(entries, data)
    _pdf(write, name, header, objects)


def _walk_fixture(write, part):
    from make_pdfa_validation16 import _packet

    header = b"%PDF-1.4" if part == b"1" else b"%PDF-1.7"
    header, objects = _base(b"q Q", part=part, header=header)
    catalog = _packet(b"<rdf:Description><pdfaid:part>2</rdf:Description>") if part == b"2" else _packet(b"", part)
    objects[6] = _stream(b"/Type /Metadata /Subtype /XML", catalog)
    for index in range(256):
        packet = _packet(b"", part) if index < 255 else b"<broken>"
        objects.append(_stream(b"/Type /Metadata /Subtype /XML", packet))
    stem = "pdfa1b" if part == b"1" else "pdfa2b"
    _pdf(write, stem + "-audit-xmp-walk-limit.pdf", header, objects)


def make_pdfa_xmp_audit():
    from make_pdfa_validation16 import _extension_body, _packet

    output = Path(__file__).resolve().parents[2] / "crates/pdf2-cli/tests/fixtures/xmp-audit"
    output.mkdir(parents=True, exist_ok=True)

    def write(name, data):
        (output / name).write_bytes(data)

    arbitrary = (
        b"<?xpacket begin=''?><root xmlns:pdfaid='http://www.aiim.org/pdfa/ns/id/'>"
        b"<pdfaid:part>2</pdfaid:part><pdfaid:conformance>b</pdfaid:conformance>"
        b"</root><?xpacket end='w'?>"
    )
    _write(write, "pdfa2b-audit-arbitrary-root.pdf", arbitrary)

    entities = _packet(b"").replace(
        b"<pdfaid:part>2</pdfaid:part><pdfaid:conformance>b</pdfaid:conformance>",
        b"",
    ).replace(
        b"rdf:about=''",
        b"rdf:about='' pdfaid:part\n=\t'&#50;' pdfaid:conformance\t=\n'&#98;'",
        1,
    )
    _write(write, "pdfa2b-audit-entity-identification.pdf", entities)

    spoof = _packet(
        b"<rdf:Description rdf:about='' xmlns:x='urn:x'>"
        b"<!-- <pdfaid:part>2</pdfaid:part> pdfaid:conformance='b' -->"
        b"<x:text><![CDATA[<pdfaid:part>2</pdfaid:part>]]></x:text>"
        b"<x:text>pdfaid:part='2' pdfaid:conformance='b'</x:text>"
        b"</rdf:Description>"
    ).replace(b"<pdfaid:part>2</pdfaid:part>", b"<pdfaid:part>1</pdfaid:part>", 1)
    spoof = spoof.replace(b"<pdfaid:conformance>b</pdfaid:conformance>", b"<pdfaid:conformance>a</pdfaid:conformance>", 1)
    _write(write, "pdfa2b-audit-spoofed-identification.pdf", spoof)

    nested = _packet(
        b"<rdf:Description rdf:about='' xmlns:x='urn:x' "
        b"xmlns:pdfaid='http://www.aiim.org/pdfa/ns/id/'>"
        b"<x:wrapper rdf:parseType='Resource'><pdfaid:part>2</pdfaid:part>"
        b"<pdfaid:conformance>b</pdfaid:conformance></x:wrapper></rdf:Description>"
    ).replace(
        b"<pdfaid:part>2</pdfaid:part><pdfaid:conformance>b</pdfaid:conformance>",
        b"",
        1,
    )
    _write(write, "pdfa2b-audit-nested-wrapper.pdf", nested)

    nested4 = _packet(
        b"<rdf:Description rdf:about='' xmlns:x='urn:x' "
        b"xmlns:pdfaid='http://www.aiim.org/pdfa/ns/id/'>"
        b"<x:wrapper rdf:parseType='Resource'><pdfaid:rev>2020</pdfaid:rev>"
        b"<pdfaid:conformance>b</pdfaid:conformance></x:wrapper></rdf:Description>",
        b"4",
    ).replace(b"<pdfaid:rev>2020</pdfaid:rev>", b"", 1)
    _write(write, "pdfa4-audit-nested-identification.pdf", nested4, b"4")

    unused = _packet(b"").replace(b"pdfaid:part", b"pdfa:part").replace(
        b"pdfaid:conformance", b"pdfa:conformance"
    )
    unused = unused.replace(
        b"xmlns:pdfaid='http://www.aiim.org/pdfa/ns/id/'",
        b"xmlns:pdfa='http://www.aiim.org/pdfa/ns/id/' "
        b"xmlns:pdfaid='http://www.aiim.org/pdfa/ns/id/'",
        1,
    )
    _write(write, "pdfa2b-audit-unused-pdfaid.pdf", unused)
    _write(write, "pdfa2b-audit-bound-pdfaid.pdf", _packet(b""))

    pdfa4 = _packet(b"<!-- <pdfaid:conformance>b</pdfaid:conformance> -->", b"4").replace(
        b"<pdfaid:rev>2020</pdfaid:rev>",
        b"<pdfaid:rev>&#50;&#48;&#50;&#48;</pdfaid:rev>",
    )
    _write(write, "pdfa4-audit-comment-conformance.pdf", pdfa4, b"4")

    collision = _extension_body().replace(
        b"<rdf:Description pdfaProperty:name='rating'",
        b"<rdf:Description xmlns:name='urn:unused' pdfaProperty:name='rating'",
        1,
    )
    _write(write, "pdfa2b-audit-xmlns-name.pdf", _packet(collision))

    substring = _packet(
        b"<rdf:Description rdf:about='' "
        b"xmlns:ex='urn:aiim.org/pdfa/ns/extension/custom'>"
        b"<ex:schemas><ex:anything/></ex:schemas></rdf:Description>"
    )
    _write(write, "pdfa2b-audit-namespace-substring.pdf", substring)

    damaged = _extension_body().replace(
        b"xmlns:pdfaExtension='http://www.aiim.org/pdfa/ns/extension/'",
        b"xmlns:pe='urn:wrong'",
        1,
    ).replace(b"<pdfaExtension:schemas>", b"<pe:schemas>", 1).replace(
        b"</pdfaExtension:schemas>", b"</pe:schemas>", 1
    )
    _write(write, "pdfa2b-audit-damaged-container-context.pdf", _packet(damaged))

    colorant = _extension_body().replace(
        b"pdfaProperty:valueType='Text'", b"pdfaProperty:valueType='Colorant'", 1
    )
    _write(write, "pdfa2b-audit-colorant.pdf", _packet(colorant))
    _write(write, "pdfa1b-audit-colorant.pdf", _packet(colorant, b"1"), b"1")

    stray = _extension_body()
    start = stray.index(b"<pdfaSchema:valueType><rdf:Seq>")
    end = stray.index(b"</pdfaSchema:valueType>", start) + len(b"</pdfaSchema:valueType>")
    stray = stray[:start] + b"<pdfaType:type>Review</pdfaType:type>" + stray[end:]
    _write(write, "pdfa2b-audit-stray-custom-type.pdf", _packet(stray))

    resource = _extension_body().replace(
        b"<pdfaSchema:namespaceURI rdf:resource='https://example.com/ns#'/>",
        b"<pdfaSchema:namespaceURI rdf:resource='https://example.com/ns#'>text</pdfaSchema:namespaceURI>",
        1,
    )
    _write(write, "pdfa2b-audit-nonempty-resource.pdf", _packet(resource))

    parse_type = _extension_body().replace(
        b"<rdf:li><rdf:Description pdfaProperty:name='rating'",
        b"<rdf:li rdf:parseType='Bogus'><rdf:Description pdfaProperty:name='rating'",
        1,
    )
    _write(write, "pdfa2b-audit-unknown-parse-type.pdf", _packet(parse_type))

    attributes = _extension_body().replace(
        b"<rdf:Description pdfaProperty:name='rating'",
        b"<rdf:Description rdf:bogus='x' xml:bogus='y' bogus='z' pdfaProperty:name='rating'",
        1,
    )
    _write(write, "pdfa2b-audit-reserved-attributes.pdf", _packet(attributes))

    container_attribute = _extension_body().replace(
        b"<rdf:Bag>", b"<rdf:Bag rdf:bogus='x'>", 1
    )
    _write(write, "pdfa2b-audit-container-attribute.pdf", _packet(container_attribute))

    uris = _extension_body().replace(
        b"<pdfaSchema:namespaceURI rdf:resource='https://example.com/ns#'/>",
        b"<pdfaSchema:namespaceURI rdf:resource='https://example.com/%zz'/>",
        1,
    ).replace(b"https://example.com/type#", b"http://[::1", 1)
    _write(write, "pdfa2b-audit-invalid-uris.pdf", _packet(uris))

    oversized = _packet(b"<!--" + b"x" * (8 * 1024 * 1024) + b"-->")
    _write(
        write,
        "pdfa2b-audit-oversized-xmp.pdf",
        oversized,
        compressed=True,
        truncated=True,
    )
    _walk_fixture(write, b"2")
    _walk_fixture(write, b"1")
