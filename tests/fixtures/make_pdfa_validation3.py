"""Generate clean and damaged PDF/A fixtures for wave-10 clause groups.

Groups: ICCBased colour-space profiles, Separation/DeviceN colorants,
TrueType character encodings, composite font CMaps/CID maps and inline image
dictionaries. Each damaged fixture differs from its clean control only in the
defects under test.
"""

from make_pdfa_damaged import _pdf, _stream, _xmp


def _icc_header(device=b"prtr", colour=b"RGB ", major=4, minor=0x30):
    header = bytearray(132)
    header[0:4] = len(header).to_bytes(4, "big")
    header[8] = major
    header[9] = minor
    header[12:16] = device
    header[16:20] = colour
    header[20:24] = b"XYZ "
    header[36:40] = b"acsp"
    return bytes(header)


def _xmp4():
    packet = (
        b"<?xpacket begin='\xef\xbb\xbf' id='W5M0MpCehiHzreSzNTczkc9d'?>"
        b"<x:xmpmeta xmlns:x='adobe:ns:meta/'><rdf:RDF xmlns:rdf='http://www.w3.org/1999/02/22-rdf-syntax-ns#'>"
        b"<rdf:Description rdf:about='' xmlns:pdfaid='http://www.aiim.org/pdfa/ns/id/'>"
        b"<pdfaid:part>4</pdfaid:part><pdfaid:rev>2020</pdfaid:rev>"
        b"</rdf:Description></rdf:RDF></x:xmpmeta><?xpacket end='w'?>"
    )
    return _stream(b"/Type /Metadata /Subtype /XML", packet)


def _base(
    content,
    part=b"2",
    resources=b"<< >>",
    catalog_extra=b"",
    page_extra=b"",
    extra=(),
):
    catalog = b"<< /Type /Catalog /Pages 2 0 R /OutputIntents [5 0 R] /Metadata 7 0 R"
    if catalog_extra:
        catalog += b" " + catalog_extra
    catalog += b" >>"
    page = (
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 4 0 R "
        b"/Resources " + resources
    )
    if page_extra:
        page += b" " + page_extra
    page += b" >>"
    objects = [
        catalog,
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        page,
        _stream(b"", content),
        b"<< /Type /OutputIntent /S /GTS_PDFA1 /DestOutputProfile 6 0 R >>",
        _stream(b"/N 3 /Alternate /DeviceRGB", _icc_header()),
        _xmp4() if part == b"4" else _xmp(part),
    ]
    objects.extend(extra)
    return objects


def make_pdfa_validation3(write):
    # ICCBased colour spaces: the clean file has a valid RGB profile with /N 3;
    # the damaged file has an invalid header, a version the part rejects, an
    # /N mismatch and a non-stream profile reference.
    _pdf(
        write,
        "pdfa2b-clean-icc.pdf",
        b"%PDF-1.7",
        _base(
            b"/Cs1 cs 0 0 0 sc",
            resources=b"<< /ColorSpace << /Cs1 8 0 R >> >>",
            extra=[
                b"[ /ICCBased 9 0 R ]",
                _stream(b"/N 3 /Alternate /DeviceRGB", _icc_header()),
            ],
        ),
    )
    _pdf(
        write,
        "pdfa2b-damaged-icc.pdf",
        b"%PDF-1.7",
        _base(
            b"q Q",
            resources=(
                b"<< /ColorSpace << /CsBad 8 0 R /CsMismatch 10 0 R "
                b"/CsMissing 12 0 R >> >>"
            ),
            extra=[
                b"[ /ICCBased 9 0 R ]",
                _stream(
                    b"/N 3",
                    _icc_header(b"xxxx", b"XYZ ", 5, 0x30),
                ),
                b"[ /ICCBased 11 0 R ]",
                _stream(
                    b"/N 4",
                    _icc_header(b"mntr", b"RGB ", 2, 0x10),
                ),
                b"[ /ICCBased /NotAStream ]",
            ],
        ),
    )

    # Separation/DeviceN: the clean file defines the /Spot colorant in the
    # Colorants dictionary and keeps same-name Separation spaces consistent;
    # the damaged file omits a spot colorant and varies /Spot's alternate.
    _pdf(
        write,
        "pdfa2b-clean-separation.pdf",
        b"%PDF-1.7",
        _base(
            b"q Q",
            resources=b"<< /ColorSpace << /Spot 8 0 R /Mix 10 0 R >> >>",
            extra=[
                b"[ /Separation /Spot /DeviceGray 9 0 R ]",
                b"<< /FunctionType 2 /Domain [0 1] /C0 [0] /C1 [1] /N 1 >>",
                b"[ /DeviceN [ /Spot /Cyan ] /DeviceGray 9 0 R "
                b"<< /Subtype /DeviceN /Colorants << /Spot 8 0 R >> >> ]",
            ],
        ),
    )
    _pdf(
        write,
        "pdfa2b-damaged-separation.pdf",
        b"%PDF-1.7",
        _base(
            b"q Q",
            resources=b"<< /ColorSpace << /Spot 8 0 R /Spot2 11 0 R /Bad 10 0 R >> >>",
            extra=[
                b"[ /Separation /Spot /DeviceGray 9 0 R ]",
                b"<< /FunctionType 2 /Domain [0 1] /C0 [0] /C1 [1] /N 1 >>",
                b"[ /DeviceN [ /Spot /Missing ] /DeviceGray 9 0 R "
                b"<< /Subtype /DeviceN /Colorants << /Spot 8 0 R >> >> ]",
                b"[ /Separation /Spot /DeviceRGB 12 0 R ]",
                b"<< /FunctionType 2 /Domain [0 1] /C0 [0 0 0] /C1 [1 1 1] /N 1 >>",
            ],
        ),
    )

    # TrueType character encodings: clean uses WinAnsiEncoding on a
    # non-symbolic font and no Encoding on a symbolic font; damaged uses a bad
    # base encoding, a bad encoding-dictionary /BaseEncoding and an Encoding
    # on a symbolic font.
    _pdf(
        write,
        "pdfa2b-clean-font-encoding.pdf",
        b"%PDF-1.7",
        _base(
            b"q Q",
            resources=b"<< /Font << /F1 8 0 R /F2 11 0 R >> >>",
            extra=[
                b"<< /Type /Font /Subtype /TrueType /BaseFont /CleanSans "
                b"/FirstChar 65 /LastChar 65 /Widths [500] "
                b"/Encoding /WinAnsiEncoding /FontDescriptor 9 0 R >>",
                b"<< /Type /FontDescriptor /FontName /CleanSans /Flags 32 "
                b"/FontFile2 10 0 R >>",
                _stream(b"/Length1 4", b"0000"),
                b"<< /Type /Font /Subtype /TrueType /BaseFont /SymbolFont "
                b"/FirstChar 65 /LastChar 65 /Widths [500] "
                b"/FontDescriptor 12 0 R >>",
                b"<< /Type /FontDescriptor /FontName /SymbolFont /Flags 4 "
                b"/FontFile2 10 0 R >>",
            ],
        ),
    )
    _pdf(
        write,
        "pdfa2b-damaged-font-encoding.pdf",
        b"%PDF-1.7",
        _base(
            b"q Q",
            resources=b"<< /Font << /F1 8 0 R /F2 11 0 R /F3 13 0 R >> >>",
            extra=[
                b"<< /Type /Font /Subtype /TrueType /BaseFont /BadName "
                b"/Encoding /MacExpertEncoding /FontDescriptor 9 0 R >>",
                b"<< /Type /FontDescriptor /FontName /BadName /Flags 32 "
                b"/FontFile2 10 0 R >>",
                _stream(b"/Length1 4", b"0000"),
                b"<< /Type /Font /Subtype /TrueType /BaseFont /BadBase "
                b"/Encoding << /BaseEncoding /StandardEncoding >> "
                b"/FontDescriptor 12 0 R >>",
                b"<< /Type /FontDescriptor /FontName /BadBase /Flags 32 "
                b"/FontFile2 10 0 R >>",
                b"<< /Type /Font /Subtype /TrueType /BaseFont /BadSymbol "
                b"/Encoding /WinAnsiEncoding /FontDescriptor 14 0 R >>",
                b"<< /Type /FontDescriptor /FontName /BadSymbol /Flags 4 "
                b"/FontFile2 10 0 R >>",
            ],
        ),
    )

    # Composite fonts: clean embeds a CMap whose WMode, CIDSystemInfo and
    # UseCMap agree with the descendant CIDFont and has /CIDToGIDMap; damaged
    # has a non-embedded CMap, a WMode mismatch, an unlisted /UseCMap, a
    # CIDSystemInfo mismatch and a missing /CIDToGIDMap.
    cid_info = b"<< /Registry (Adobe) /Ordering (Identity) /Supplement 0 >>"
    _pdf(
        write,
        "pdfa2b-clean-composite.pdf",
        b"%PDF-1.7",
        _base(
            b"q Q",
            resources=b"<< /Font << /F1 8 0 R >> >>",
            extra=[
                b"<< /Type /Font /Subtype /Type0 /BaseFont /TestComposite "
                b"/Encoding 11 0 R /DescendantFonts [9 0 R] >>",
                b"<< /Type /Font /Subtype /CIDFontType2 /BaseFont /TestComposite "
                b"/CIDSystemInfo 13 0 R /CIDToGIDMap /Identity /FontDescriptor 10 0 R >>",
                b"<< /Type /FontDescriptor /FontName /TestComposite /Flags 4 "
                b"/FontFile2 12 0 R >>",
                _stream(
                    b"/Type /CMap /CMapName /Test-H /CIDSystemInfo 13 0 R /WMode 0",
                    b"/CIDInit /ProcSet findresource begin\n/CMapName /Test-H def\n"
                    b"/WMode 0 def\nendcmap\n",
                ),
                _stream(b"", b"0000"),
                cid_info,
            ],
        ),
    )
    _pdf(
        write,
        "pdfa2b-damaged-composite.pdf",
        b"%PDF-1.7",
        _base(
            b"q Q",
            resources=b"<< /Font << /F1 8 0 R /F2 13 0 R /F3 17 0 R >> >>",
            extra=[
                b"<< /Type /Font /Subtype /Type0 /BaseFont /BadCMap "
                b"/Encoding /NotInTable118 /DescendantFonts [9 0 R] >>",
                b"<< /Type /Font /Subtype /CIDFontType2 /BaseFont /BadCMap "
                b"/CIDSystemInfo 16 0 R /CIDToGIDMap /Identity /FontDescriptor 10 0 R >>",
                b"<< /Type /FontDescriptor /FontName /BadCMap /Flags 4 "
                b"/FontFile2 12 0 R >>",
                _stream(
                    b"/Type /CMap /CMapName /Weird /CIDSystemInfo 16 0 R "
                    b"/WMode 0 /UseCMap /UnknownPredefined",
                    b"/WMode 1 def\n",
                ),
                _stream(b"", b"0000"),
                b"<< /Type /Font /Subtype /Type0 /BaseFont /BadWMode "
                b"/Encoding 11 0 R /DescendantFonts [14 0 R] >>",
                b"<< /Type /Font /Subtype /CIDFontType2 /BaseFont /BadWMode "
                b"/CIDSystemInfo 16 0 R /CIDToGIDMap /Identity /FontDescriptor 15 0 R >>",
                b"<< /Type /FontDescriptor /FontName /BadWMode /Flags 4 "
                b"/FontFile2 12 0 R >>",
                cid_info,
                b"<< /Type /Font /Subtype /Type0 /BaseFont /BadInfo "
                b"/Encoding 19 0 R /DescendantFonts [18 0 R] >>",
                b"<< /Type /Font /Subtype /CIDFontType2 /BaseFont /BadInfo "
                b"/CIDSystemInfo 21 0 R /FontDescriptor 22 0 R >>",
                _stream(
                    b"/Type /CMap /CMapName /Test-H /CIDSystemInfo 20 0 R /WMode 0",
                    b"/WMode 0 def\n",
                ),
                b"<< /Registry (Adobe) /Ordering (Identity) /Supplement 0 >>",
                b"<< /Registry (Adobe) /Ordering (Japan1) /Supplement 0 >>",
                b"<< /Type /FontDescriptor /FontName /BadInfo /Flags 4 "
                b"/FontFile2 12 0 R >>",
            ],
        ),
    )

    # Inline image dictionaries: PDF/A-2/3 clean uses an allowed filter without
    # /L; PDF/A-4 clean adds the required /L. The damaged file has a forbidden
    # LZW filter and a wrong /L.
    _pdf(
        write,
        "pdfa2b-clean-inline.pdf",
        b"%PDF-1.7",
        _base(b"q BI /W 1 /H 1 /CS /G /BPC 8 /F /AHx ID 00> EI Q"),
    )
    _pdf(
        write,
        "pdfa4-clean-inline.pdf",
        b"%PDF-2.0",
        _base(
            b"q BI /W 1 /H 1 /CS /G /BPC 8 /F /AHx /L 3 ID 00> EI Q",
            part=b"4",
        ),
    )
    _pdf(
        write,
        "pdfa2b-damaged-inline.pdf",
        b"%PDF-1.7",
        _base(
            b"q BI /W 1 /H 1 /CS /G /BPC 8 /F /LZW ID 00> EI "
            b"BI /W 1 /H 1 /CS /G /BPC 8 /F /AHx /L 2 ID 00> EI Q",
        ),
    )
