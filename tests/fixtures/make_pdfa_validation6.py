"""Generate clean and damaged PDF/A fixtures for wave-13 clause groups.

Groups: XMP identification namespace/prefix, hexadecimal string syntax,
font-subset naming, CIDSystemInfo Supplement/predefined CMap family, and
Indexed colour-space bases. Each damaged fixture differs from its clean
control only in the defects under test.
"""

from make_pdfa_damaged import _pdf, _stream
from make_pdfa_validation4 import _base


def _xmp_schema(part, prefix, namespace):
    packet = (
        b"<?xpacket begin='\xef\xbb\xbf' id='W5M0MpCehiHzreSzNTczkc9d'?>"
        b"<x:xmpmeta xmlns:x='adobe:ns:meta/'><rdf:RDF "
        b"xmlns:rdf='http://www.w3.org/1999/02/22-rdf-syntax-ns#'>"
        b"<rdf:Description rdf:about='' xmlns:" + prefix + b"='" + namespace + b"'>"
        b"<" + prefix + b":part>" + part + b"</" + prefix + b":part>"
        b"<" + prefix + b":conformance>b</" + prefix + b":conformance>"
        b"</rdf:Description></rdf:RDF></x:xmpmeta>"
        b"<?xpacket end='w'?>"
    )
    return _stream(b"/Type /Metadata /Subtype /XML", packet)


def make_pdfa_validation6(write):
    # Identification schema (6.6.4): clean binds the PDF/A Identification
    # namespace to pdfaid; damaged variants use the right namespace under the
    # wrong prefix, and the right prefix under the wrong namespace.
    header, objects = _base(b"q Q")
    _pdf(write, "pdfa2b-clean-ident-schema.pdf", header, objects)
    header, objects = _base(b"q Q")
    objects[6] = _xmp_schema(b"2", b"pdfa", b"http://www.aiim.org/pdfa/ns/id/")
    _pdf(write, "pdfa2b-damaged-ident-prefix.pdf", header, objects)
    header, objects = _base(b"q Q")
    objects[6] = _xmp_schema(b"2", b"pdfaid", b"http://www.aiim.org/pdfa/")
    _pdf(write, "pdfa2b-damaged-ident-namespace.pdf", header, objects)

    # Hexadecimal strings (6.1.6): clean has an even, valid hex string in an
    # object; damaged has an odd count and an invalid digit, both in an
    # otherwise unreferenced object so the file still opens.
    header, objects = _base(b"q Q", extra=[b"[ <4142> ]"])
    _pdf(write, "pdfa2b-clean-hex-strings.pdf", header, objects)
    header, objects = _base(b"q Q", extra=[b"[ <414> <41ZG> ]"])
    _pdf(write, "pdfa2b-damaged-hex-strings.pdf", header, objects)

    # Font-subset naming (6.2.11.4.2): clean has a six-uppercase-letter tag
    # and matching descriptor /FontName; damaged has a descriptor name that
    # disagrees and a malformed subset tag.
    header, objects = _base(
        b"q Q",
        resources=b"<< /Font << /F1 8 0 R >> >>",
        extra=[
            b"<< /Type /Font /Subtype /Type1 /BaseFont /ABCDEF+CleanFont "
            b"/FirstChar 65 /LastChar 65 /Widths [500] "
            b"/Encoding /WinAnsiEncoding /FontDescriptor 9 0 R >>",
            b"<< /Type /FontDescriptor /FontName /ABCDEF+CleanFont /Flags 32 "
            b"/FontFile 10 0 R >>",
            _stream(b"/Length1 4", b"0000"),
        ],
    )
    _pdf(write, "pdfa2b-clean-font-subset.pdf", header, objects)
    header, objects = _base(
        b"q Q",
        resources=b"<< /Font << /F1 8 0 R /F2 11 0 R >> >>",
        extra=[
            b"<< /Type /Font /Subtype /Type1 /BaseFont /ABCDEF+CleanFont "
            b"/FirstChar 65 /LastChar 65 /Widths [500] "
            b"/Encoding /WinAnsiEncoding /FontDescriptor 9 0 R >>",
            b"<< /Type /FontDescriptor /FontName /GHIJKL+OtherFont /Flags 32 "
            b"/FontFile 10 0 R >>",
            _stream(b"/Length1 4", b"0000"),
            b"<< /Type /Font /Subtype /Type1 /BaseFont /ABCDE+BadTag "
            b"/FirstChar 65 /LastChar 65 /Widths [500] "
            b"/Encoding /WinAnsiEncoding /FontDescriptor 12 0 R >>",
            b"<< /Type /FontDescriptor /FontName /ABCDE+BadTag /Flags 32 "
            b"/FontFile 10 0 R >>",
        ],
    )
    _pdf(write, "pdfa2b-damaged-font-subset.pdf", header, objects)

    # CIDSystemInfo (6.2.11.3.2): clean shares Supplement 0 between the CMap
    # and CIDFont and has no predefined CMap family mismatch; damaged has a
    # CIDFont Supplement below the CMap's and a predefined /90ms-RKSJ-H
    # (Adobe-Japan1) with an Adobe-Identity CIDSystemInfo.
    cid_info = b"<< /Registry (Adobe) /Ordering (Identity) /Supplement 0 >>"
    header, objects = _base(
        b"q Q",
        resources=b"<< /Font << /F1 8 0 R >> >>",
        extra=[
            b"<< /Type /Font /Subtype /Type0 /BaseFont /ABCDEF+TestComposite "
            b"/Encoding 11 0 R /DescendantFonts [9 0 R] >>",
            b"<< /Type /Font /Subtype /CIDFontType2 /BaseFont /ABCDEF+TestComposite "
            b"/CIDSystemInfo 13 0 R /CIDToGIDMap /Identity /FontDescriptor 10 0 R >>",
            b"<< /Type /FontDescriptor /FontName /ABCDEF+TestComposite /Flags 4 "
            b"/FontFile2 12 0 R >>",
            _stream(
                b"/Type /CMap /CMapName /Test-H /CIDSystemInfo 13 0 R /WMode 0",
                b"/WMode 0 def\n",
            ),
            _stream(b"", b"0000"),
            cid_info,
        ],
    )
    _pdf(write, "pdfa2b-clean-cid-system-info.pdf", header, objects)
    header, objects = _base(
        b"q Q",
        resources=b"<< /Font << /F1 8 0 R /F2 15 0 R >> >>",
        extra=[
            b"<< /Type /Font /Subtype /Type0 /BaseFont /ABCDEF+CMapFont "
            b"/Encoding 11 0 R /DescendantFonts [9 0 R] >>",
            b"<< /Type /Font /Subtype /CIDFontType2 /BaseFont /ABCDEF+CMapFont "
            b"/CIDSystemInfo 14 0 R /CIDToGIDMap /Identity /FontDescriptor 10 0 R >>",
            b"<< /Type /FontDescriptor /FontName /ABCDEF+CMapFont /Flags 4 "
            b"/FontFile2 12 0 R >>",
            _stream(
                b"/Type /CMap /CMapName /Test-H /CIDSystemInfo 13 0 R /WMode 0",
                b"/WMode 0 def\n",
            ),
            _stream(b"", b"0000"),
            b"<< /Registry (Adobe) /Ordering (Identity) /Supplement 2 >>",
            b"<< /Registry (Adobe) /Ordering (Identity) /Supplement 0 >>",
            b"<< /Type /Font /Subtype /Type0 /BaseFont /ABCDEF+PredefFont "
            b"/Encoding /90ms-RKSJ-H /DescendantFonts [16 0 R] >>",
            b"<< /Type /Font /Subtype /CIDFontType2 /BaseFont /ABCDEF+PredefFont "
            b"/CIDSystemInfo 18 0 R /CIDToGIDMap /Identity /FontDescriptor 17 0 R >>",
            b"<< /Type /FontDescriptor /FontName /ABCDEF+PredefFont /Flags 4 "
            b"/FontFile2 12 0 R >>",
            b"<< /Registry (Adobe) /Ordering (Identity) /Supplement 0 >>",
        ],
    )
    _pdf(write, "pdfa2b-damaged-cid-system-info.pdf", header, objects)

    # Indexed colour bases (6.2.4.5): clean has a DeviceRGB base backed by the
    # RGB output intent; damaged has nested Indexed, Pattern and DeviceCMYK
    # bases (the output intent is RGB).
    header, objects = _base(
        b"q Q",
        resources=b"<< /ColorSpace << /CS1 8 0 R >> >>",
        extra=[b"[ /Indexed /DeviceRGB 1 <000000FFFFFF> ]"],
    )
    _pdf(write, "pdfa2b-clean-indexed-base.pdf", header, objects)
    header, objects = _base(
        b"q Q",
        resources=b"<< /ColorSpace << /CS1 8 0 R /CS2 9 0 R /CS3 10 0 R >> >>",
        extra=[
            b"[ /Indexed [ /Indexed /DeviceRGB 1 <000000FFFFFF> ] 1 <00FFFFFF> ]",
            b"[ /Indexed /DeviceCMYK 1 <000000000000FFFFFF000000> ]",
            b"[ /Indexed [ /Pattern /DeviceRGB ] 1 <00FF> ]",
        ],
    )
    _pdf(write, "pdfa2b-damaged-indexed-base.pdf", header, objects)
