"""Generate clean and damaged PDF/A fixtures for wave-9 clause groups.

Groups: prohibited presentation/catalog keys, rendering intents, XMP UTF-8
encoding, embedded PDF/A compliance and implementation limits. Each damaged
fixture differs from its clean control only in the defect under test.
"""

from make_pdfa_damaged import _pdf, _stream, _xmp


def _base(
    content,
    part=b"2",
    resources=b"<< >>",
    catalog_extra=b"",
    page_extra=b"",
    media=b"[0 0 100 100]",
    metadata=None,
):
    catalog = b"<< /Type /Catalog /Pages 2 0 R /OutputIntents [5 0 R] /Metadata 7 0 R"
    if catalog_extra:
        catalog += b" " + catalog_extra
    catalog += b" >>"
    page = (
        b"<< /Type /Page /Parent 2 0 R /MediaBox "
        + media
        + b" /Contents 4 0 R /Resources "
        + resources
    )
    if page_extra:
        page += b" " + page_extra
    page += b" >>"
    return [
        catalog,
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        page,
        _stream(b"", content),
        b"<< /Type /OutputIntent /S /GTS_PDFA1 /DestOutputProfile 6 0 R >>",
        _stream(b"/N 3 /Alternate /DeviceRGB", b"ICC"),
        _xmp(part) if metadata is None else metadata,
    ]


def _nested_pdf(part=b"2"):
    """A minimal well-formed PDF whose catalog metadata identifies PDF/A."""
    packet = (
        b"<?xpacket begin='\xef\xbb\xbf' id='W5M0MpCehiHzreSzNTczkc9d'?>"
        b"<x:xmpmeta xmlns:x='adobe:ns:meta/'><rdf:RDF xmlns:rdf='http://www.w3.org/1999/02/22-rdf-syntax-ns#'>"
        b"<rdf:Description rdf:about='' xmlns:pdfaid='http://www.aiim.org/pdfa/ns/id/'>"
        b"<pdfaid:part>" + part + b"</pdfaid:part><pdfaid:conformance>b</pdfaid:conformance>"
        b"</rdf:Description></rdf:RDF></x:xmpmeta><?xpacket end='w'?>"
    )
    objects = [
        b"<< /Type /Catalog /Pages 2 0 R /Metadata 4 0 R >>",
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>",
        _stream(b"/Type /Metadata /Subtype /XML", packet),
    ]
    out = bytearray(b"%PDF-1.7\n%\xe2\xe3\xcf\xd3\n")
    offsets = []
    for number, body in enumerate(objects, 1):
        offsets.append(len(out))
        out += b"%d 0 obj\n" % number + body + b"\nendobj\n"
    count = len(objects) + 1
    xref = len(out)
    out += b"xref\n0 %d\n0000000000 65535 f \n" % count
    for offset in offsets:
        out += b"%010d 00000 n \n" % offset
    out += (
        b"trailer\n<< /Size %d /Root 1 0 R "
        b"/ID [<00112233445566778899AABBCCDDEEFF><00112233445566778899AABBCCDDEEFF>] >>\n"
        b"startxref\n%d\n%%%%EOF\n" % (count, xref)
    )
    return bytes(out)


def make_pdfa_validation2(write):
    # Prohibited presentation/catalog keys.
    _pdf(write, "pdfa2b-clean-prohibited.pdf", b"%PDF-1.7", _base(b""))
    _pdf(
        write,
        "pdfa2b-damaged-prohibited.pdf",
        b"%PDF-1.7",
        _base(
            b"",
            catalog_extra=b"/Names << /AlternatePresentations 8 0 R >> /Requirements [9 0 R]",
            page_extra=b"/PresSteps 10 0 R",
        )
        + [
            b"<< /Type /Dests >>",
            b"<< /Type /Requirements >>",
            b"<< >>",
        ],
    )

    # Rendering intents in content, ExtGState /RI and Image /Intent.
    _pdf(
        write,
        "pdfa2b-clean-rendering-intent.pdf",
        b"%PDF-1.7",
        _base(
            b"/RelativeColorimetric ri /GS gs",
            resources=b"<< /ExtGState << /GS 8 0 R >> >>",
        )
        + [b"<< /Type /ExtGState /RI /Perceptual >>"],
    )
    _pdf(
        write,
        "pdfa2b-damaged-rendering-intent.pdf",
        b"%PDF-1.7",
        _base(
            b"/BogusIntent ri /GS gs q /Im0 Do Q",
            resources=b"<< /ExtGState << /GS 8 0 R >> /XObject << /Im0 9 0 R >> >>",
        )
        + [
            b"<< /Type /ExtGState /RI /MadeUp >>",
            _stream(
                b"/Type /XObject /Subtype /Image /Width 1 /Height 1 "
                b"/ColorSpace /DeviceRGB /BitsPerComponent 8 /Intent /Wrong",
                b"\x00\x00\x00",
            ),
        ],
    )

    # XMP UTF-8 encoding: the damaged packet keeps ASCII identification
    # markers but puts an invalid UTF-8 byte in an XML comment.
    bad_xmp = (
        b"<?xpacket begin='\xef\xbb\xbf' id='W5M0MpCehiHzreSzNTczkc9d'?>"
        b"<x:xmpmeta xmlns:x='adobe:ns:meta/'><rdf:RDF xmlns:rdf='http://www.w3.org/1999/02/22-rdf-syntax-ns#'>"
        b"<rdf:Description rdf:about='' xmlns:pdfaid='http://www.aiim.org/pdfa/ns/id/'>"
        b"<pdfaid:part>2</pdfaid:part><pdfaid:conformance>b</pdfaid:conformance>"
        b"<!-- \xff --></rdf:Description></rdf:RDF></x:xmpmeta><?xpacket end='w'?>"
    )
    _pdf(write, "pdfa2b-clean-xmp-encoding.pdf", b"%PDF-1.7", _base(b""))
    _pdf(
        write,
        "pdfa2b-damaged-xmp-encoding.pdf",
        b"%PDF-1.7",
        _base(b"", metadata=_stream(b"/Type /Metadata /Subtype /XML", bad_xmp)),
    )

    # Embedded PDF/A compliance: same conforming filespec, clean embeds a
    # nested PDF/A-2 document, damaged embeds plain text.
    catalog_embedded = b"/Names << /EmbeddedFiles << /Names [(doc.pdf) 8 0 R] >> >>"
    filespec = (
        b"<< /Type /Filespec /F (doc.pdf) /UF (doc.pdf) /EF << /F 9 0 R >> >>"
    )
    _pdf(
        write,
        "pdfa2b-clean-embedded-compliance.pdf",
        b"%PDF-1.7",
        _base(b"", catalog_extra=catalog_embedded)
        + [
            filespec,
            _stream(
                b"/Type /EmbeddedFile /Subtype /application#2Fpdf",
                _nested_pdf(b"2"),
            ),
        ],
    )
    _pdf(
        write,
        "pdfa2b-damaged-embedded-compliance.pdf",
        b"%PDF-1.7",
        _base(b"", catalog_extra=catalog_embedded)
        + [
            filespec,
            _stream(
                b"/Type /EmbeddedFile /Subtype /application#2Fpdf",
                b"not a PDF",
            ),
        ],
    )

    # Implementation limits: clean stays within 28 q/Q levels and 14400 units;
    # damaged nests 30 levels and sets a 20000-unit MediaBox.
    _pdf(
        write,
        "pdfa2b-clean-limits.pdf",
        b"%PDF-1.7",
        _base(b"q q q Q Q Q"),
    )
    _pdf(
        write,
        "pdfa2b-damaged-limits.pdf",
        b"%PDF-1.7",
        _base(
            b"q " * 30 + b"Q " * 30,
            media=b"[0 0 20000 100]",
        ),
    )
