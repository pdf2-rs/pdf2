"""Generate PDF/A-1b §6.7.3 shared-tree Info/XMP controls.

Alternate namespace prefixes, predefined/numeric entities, CDATA and comments
exercise the shared XML reader. Clean values are decoded-equivalent, including
significant whitespace; damaged files trim only one side or add creator entries.
"""

from pathlib import Path

from make_pdfa_damaged import _pdf, _stream
from make_pdfa_validation4 import _base


FIELDS = (
    ("Title", "dc:title", " Title "),
    ("Author", "dc:creator", "Author "),
    ("Subject", "dc:description", " Subject"),
    ("Keywords", "pdf:Keywords", "Keywords "),
    ("Creator", "xmp:CreatorTool", "Creator "),
    ("Producer", "pdf:Producer", "Producer & Co "),
)


def _xml(value, attribute=False):
    escaped = value.replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;")
    if attribute:
        escaped = escaped.replace("'", "&apos;").replace('"', "&quot;")
    return escaped.encode()


def _info(trim):
    entries = []
    for key, _, value in FIELDS:
        if trim:
            value = value.strip()
        entries.append(b"/" + key.encode() + b" (" + value.encode() + b")")
    return b"<< " + b" ".join(entries) + b" >>"


def _xmp(trim, second_creator=False):
    values = {name: value.strip() if trim else value for _, name, value in FIELDS}
    attributes = (
        b" p:Keywords='" + _xml(values["pdf:Keywords"], True) + b"'"
        b" p:Producer='" + _xml(values["pdf:Producer"], True) + b"'"
    )
    title = _xml(values["dc:title"]).replace(b" ", b"&#32;")
    packet = (
        b"<?xpacket begin='\xef\xbb\xbf' id='W5M0MpCehiHzreSzNTczkc9d'?>"
        b"<m:xmpmeta xmlns:m='adobe:ns:meta/'>"
        b"<r:RDF xmlns:r='http://www.w3.org/1999/02/22-rdf-syntax-ns#'>"
        b"<r:Description r:about='' xmlns:pdfaid='http://www.aiim.org/pdfa/ns/id/' "
        b"xmlns:d='http://purl.org/dc/elements/1.1/' "
        b"xmlns:p='http://ns.adobe.com/pdf/1.3/' "
        b"xmlns:x='http://ns.adobe.com/xap/1.0/'" + attributes + b">"
        b"<!-- <p:Producer>comment spoof</p:Producer> -->"
        b"<![CDATA[<p:Producer>CDATA spoof</p:Producer>]]>"
        b"<pdfaid:part>1</pdfaid:part><pdfaid:conformance>b</pdfaid:conformance>"
        b"<d:title><r:Alt><r:li xml:lang='x-default'>"
        + title
        + b"</r:li></r:Alt></d:title>"
        b"<d:creator><r:Seq><r:li>"
        + _xml(values["dc:creator"])
        + (b"</r:li><r:li>Second author" if second_creator else b"")
        + b"</r:li></r:Seq></d:creator>"
        b"<d:description><r:Alt><r:li xml:lang='x-default'>"
        + _xml(values["dc:description"])
        + b"</r:li></r:Alt></d:description>"
        b"<x:CreatorTool><![CDATA["
        + values["xmp:CreatorTool"].encode()
        + b"]]></x:CreatorTool>"
        b"</r:Description></r:RDF></m:xmpmeta><?xpacket end='w'?>"
    )
    return _stream(b"/Type /Metadata /Subtype /XML", packet)


def make_pdfa_info_whitespace(write):
    controls = (
        ("pdfa1b-clean-info-whitespace.pdf", False, False),
        ("pdfa1b-damaged-info-only-trimmed.pdf", True, False),
        ("pdfa1b-damaged-xmp-only-trimmed.pdf", False, True),
    )
    for name, trim_info, trim_xmp in controls:
        header, objects = _base(b"q Q", part=b"1", header=b"%PDF-1.4")
        objects[6] = _xmp(trim_xmp)
        objects.append(_info(trim_info))
        _pdf(write, name, header, objects, b"/Info 8 0 R")

    header, objects = _base(b"q Q", part=b"1", header=b"%PDF-1.4")
    objects[6] = _xmp(False, second_creator=True)
    objects.append(_info(False))
    _pdf(
        write,
        "pdfa1b-damaged-info-creator-cardinality.pdf",
        header,
        objects,
        b"/Info 8 0 R",
    )


if __name__ == "__main__":
    root = Path(__file__).resolve().parent
    make_pdfa_info_whitespace(lambda name, data: (root / name).write_bytes(data))
