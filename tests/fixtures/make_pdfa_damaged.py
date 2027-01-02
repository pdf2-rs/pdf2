"""Generate damaged PDF/A fixtures for the profile object-model checks.

Each file is a small, otherwise conforming PDF/A document with one group of
profile violations: graphics/XObject dictionaries, PDF/A-1 annotations and
transparency, and PDF/A-3 actions. They are built here, not hand-edited, so
`python3 tests/fixtures/make_fixtures.py` reproduces them byte-for-byte.
"""


def _stream(dict_entries, data):
    return (
        b"<< " + dict_entries + b" /Length %d >>\nstream\n" % len(data) + data + b"\nendstream"
    )


def _xmp(part):
    packet = (
        b"<?xpacket begin='\xef\xbb\xbf' id='W5M0MpCehiHzreSzNTczkc9d'?>"
        b"<x:xmpmeta xmlns:x='adobe:ns:meta/'><rdf:RDF xmlns:rdf='http://www.w3.org/1999/02/22-rdf-syntax-ns#'>"
        b"<rdf:Description rdf:about='' xmlns:pdfaid='http://www.aiim.org/pdfa/ns/id/'>"
        b"<pdfaid:part>" + part + b"</pdfaid:part>"
        b"<pdfaid:conformance>b</pdfaid:conformance>"
        b"</rdf:Description></rdf:RDF></x:xmpmeta>"
        b"<?xpacket end='w'?>"
    )
    return _stream(b"/Type /Metadata /Subtype /XML", packet)


def _pdf(write, name, header, objects, trailer_extra=b""):
    out = bytearray(header + b"\n%\xe2\xe3\xcf\xd3\n")
    offsets = []
    for number, body in enumerate(objects, 1):
        offsets.append(len(out))
        out += b"%d 0 obj\n" % number + body + b"\nendobj\n"
    count = len(objects) + 1
    xref = len(out)
    out += b"xref\n0 %d\n" % count
    out += b"0000000000 65535 f \n"
    for offset in offsets:
        out += b"%010d 00000 n \n" % offset
    extra = b" " + trailer_extra if trailer_extra else b""
    out += (
        b"trailer\n<< /Size %d /Root 1 0 R "
        b"/ID [<00112233445566778899AABBCCDDEEFF><00112233445566778899AABBCCDDEEFF>]%s >>\n"
        % (count, extra)
    )
    out += b"startxref\n%d\n%%%%EOF\n" % xref
    write(name, bytes(out))


def _profile():
    return _stream(b"/N 3 /Alternate /DeviceRGB", b"ICC")


def make_pdfa_damaged(write):
    # PDF/A-2b: ExtGState TR/TR2/HTP, image Interpolate/BitsPerComponent, Form
    # XObject Subtype2 /PS.
    _pdf(
        write,
        "pdfa2b-damaged-graphics.pdf",
        b"%PDF-1.7",
        [
            b"<< /Type /Catalog /Pages 2 0 R /OutputIntents [5 0 R] /Metadata 7 0 R >>",
            b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 4 0 R "
            b"/Resources << /XObject << /Im0 8 0 R /Fm0 10 0 R >> /ExtGState << /GS 9 0 R >> >> >>",
            _stream(b"", b"q /GS gs /Im0 Do /Fm0 Do Q"),
            b"<< /Type /OutputIntent /S /GTS_PDFA1 /DestOutputProfile 6 0 R >>",
            _profile(),
            _xmp(b"2"),
            _stream(
                b"/Type /XObject /Subtype /Image /Width 1 /Height 1 /ColorSpace /DeviceRGB "
                b"/BitsPerComponent 3 /Interpolate true",
                b"abc",
            ),
            b"<< /Type /ExtGState /TR /Identity /TR2 /Identity /HTP /Default /BM /Normal >>",
            _stream(b"/Type /XObject /Subtype /Form /Subtype2 /PS /BBox [0 0 10 10]", b""),
        ],
    )

    # PDF/A-1b: forbidden Sound annotation, bad /F flags, /CA other than 1.0,
    # ExtGState transparency keys and a page transparency Group.
    _pdf(
        write,
        "pdfa1b-damaged-annotations.pdf",
        b"%PDF-1.4",
        [
            b"<< /Type /Catalog /Pages 2 0 R /OutputIntents [5 0 R] /Metadata 7 0 R >>",
            b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] "
            b"/Resources << /ExtGState << /GS 10 0 R >> >> /Annots [8 0 R 9 0 R] "
            b"/Group << /S /Transparency >> >>",
            _stream(b"", b""),
            b"<< /Type /OutputIntent /S /GTS_PDFA1 /DestOutputProfile 6 0 R >>",
            _profile(),
            _xmp(b"1"),
            b"<< /Type /Annot /Subtype /Sound /Rect [0 0 10 10] /F 0 >>",
            b"<< /Type /Annot /Subtype /Text /Rect [0 0 10 10] /CA 0.5 >>",
            b"<< /Type /ExtGState /SMask << /S /Alpha >> /CA 0.5 /ca 0.5 /BM /Multiply >>",
        ],
    )

    # PDF/A-3b: JavaScript and non-navigation named actions, catalog/page /AA,
    # and a Widget annotation carrying an action.
    _pdf(
        write,
        "pdfa3b-damaged-actions.pdf",
        b"%PDF-1.7",
        [
            b"<< /Type /Catalog /Pages 2 0 R /OutputIntents [5 0 R] /Metadata 7 0 R "
            b"/OpenAction 9 0 R /AA << /WC 10 0 R >> >>",
            b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Annots [8 0 R 11 0 R] "
            b"/AA << /O 9 0 R >> >>",
            _stream(b"", b""),
            b"<< /Type /OutputIntent /S /GTS_PDFA1 /DestOutputProfile 6 0 R >>",
            _profile(),
            _xmp(b"3"),
            b"<< /Type /Annot /Subtype /Link /Rect [0 0 10 10] /F 4 /A 9 0 R >>",
            b"<< /Type /Action /S /JavaScript /JS (app.alert) /Next 10 0 R >>",
            b"<< /S /Named /N /Print >>",
            b"<< /Type /Annot /Subtype /Widget /Rect [0 0 10 10] /F 4 /A 9 0 R >>",
        ],
    )

    # PDF/A-2b structure: an external-file stream key, LZW and non-Identity
    # Crypt filters, OCProperties without names/with /AS and duplicate names,
    # and a metadata stream missing /Subtype with a bytes/encoding XMP header.
    bad_xmp = (
        b"<?xpacket begin='\xef\xbb\xbf' id='W5M0MpCehiHzreSzNTczkc9d' bytes='123' encoding='UTF-8'?>"
        b"<x:xmpmeta xmlns:x='adobe:ns:meta/'><rdf:RDF xmlns:rdf='http://www.w3.org/1999/02/22-rdf-syntax-ns#'>"
        b"<rdf:Description rdf:about='' xmlns:pdfaid='http://www.aiim.org/pdfa/ns/id/'>"
        b"<pdfaid:part>2</pdfaid:part><pdfaid:conformance>b</pdfaid:conformance>"
        b"</rdf:Description></rdf:RDF></x:xmpmeta><?xpacket end='w'?>"
    )
    _pdf(
        write,
        "pdfa2b-damaged-structure.pdf",
        b"%PDF-1.7",
        [
            b"<< /Type /Catalog /Pages 2 0 R /OutputIntents [5 0 R] /Metadata 7 0 R "
            b"/OCProperties << /D << /AS [<< /Event /View >>] >> "
            b"/Configs [<< /Name (A) >> << /Name (A) >>] >> >>",
            b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Resources << >> >>",
            _stream(b"/F (external.dat)", b""),
            b"<< /Type /OutputIntent /S /GTS_PDFA1 /DestOutputProfile 6 0 R >>",
            _profile(),
            _stream(b"/Type /Metadata", bad_xmp),
            _stream(b"/Filter /LZWDecode", b""),
            _stream(b"/Filter /Crypt /DecodeParms << /Name /Foo >>", b""),
        ],
    )

    # PDF/A-4 XMP: missing `pdfaid:rev` 2020 and a forbidden conformance marker.
    bad_xmp4 = (
        b"<?xpacket begin='\xef\xbb\xbf' id='W5M0MpCehiHzreSzNTczkc9d'?>"
        b"<x:xmpmeta xmlns:x='adobe:ns:meta/'><rdf:RDF xmlns:rdf='http://www.w3.org/1999/02/22-rdf-syntax-ns#'>"
        b"<rdf:Description rdf:about='' xmlns:pdfaid='http://www.aiim.org/pdfa/ns/id/'>"
        b"<pdfaid:part>4</pdfaid:part><pdfaid:conformance>b</pdfaid:conformance>"
        b"</rdf:Description></rdf:RDF></x:xmpmeta><?xpacket end='w'?>"
    )
    _pdf(
        write,
        "pdfa4-damaged-xmp.pdf",
        b"%PDF-2.0",
        [
            b"<< /Type /Catalog /Pages 2 0 R /OutputIntents [5 0 R] /Metadata 7 0 R >>",
            b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Resources << >> >>",
            _stream(b"", b""),
            b"<< /Type /OutputIntent /S /GTS_PDFA1 /DestOutputProfile 6 0 R >>",
            _profile(),
            _stream(b"/Type /Metadata /Subtype /XML", bad_xmp4),
        ],
    )

    # PDF/A-3b embedded file: filespec missing /UF and /AFRelationship and an
    # embedded file stream with no MIME /Subtype.
    _pdf(
        write,
        "pdfa3b-damaged-embedded.pdf",
        b"%PDF-1.7",
        [
            b"<< /Type /Catalog /Pages 2 0 R /OutputIntents [5 0 R] /Metadata 7 0 R "
            b"/Names << /EmbeddedFiles << /Names [(bad.txt) 8 0 R] >> >> /AF [8 0 R] >>",
            b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Resources << >> >>",
            _stream(b"", b""),
            b"<< /Type /OutputIntent /S /GTS_PDFA1 /DestOutputProfile 6 0 R >>",
            _profile(),
            _xmp(b"3"),
            b"<< /Type /Filespec /F (bad.txt) /EF << /F 9 0 R >> >>",
            _stream(b"/Type /EmbeddedFile", b"x"),
        ],
    )

    # Clean PDF/A-2b with a self-contained Type 3 font (no /FontDescriptor).
    _pdf(
        write,
        "pdfa2b-type3-font.pdf",
        b"%PDF-1.7",
        [
            b"<< /Type /Catalog /Pages 2 0 R /OutputIntents [5 0 R] /Metadata 7 0 R >>",
            b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 4 0 R "
            b"/Resources << /Font << /F1 8 0 R >> >> >>",
            _stream(b"", b"q Q"),
            b"<< /Type /OutputIntent /S /GTS_PDFA1 /DestOutputProfile 6 0 R >>",
            _profile(),
            _xmp(b"2"),
            b"<< /Type /Font /Subtype /Type3 /FontBBox [0 0 1 1] /FontMatrix [1 0 0 1 0 0] "
            b"/CharProcs << >> /Encoding << /Type /Encoding /Differences [] >> "
            b"/FirstChar 0 /LastChar 0 /Widths [0] >>",
        ],
    )

    # Clean PDF/A-2b with an embedded Type 0 composite font: the descriptor
    # lives on the descendant CIDFont in /DescendantFonts.
    _pdf(
        write,
        "pdfa2b-type0-embedded.pdf",
        b"%PDF-1.7",
        [
            b"<< /Type /Catalog /Pages 2 0 R /OutputIntents [5 0 R] /Metadata 7 0 R >>",
            b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 4 0 R "
            b"/Resources << /Font << /F1 8 0 R >> >> >>",
            _stream(b"", b"q Q"),
            b"<< /Type /OutputIntent /S /GTS_PDFA1 /DestOutputProfile 6 0 R >>",
            _profile(),
            _xmp(b"2"),
            b"<< /Type /Font /Subtype /Type0 /BaseFont /Test /Encoding /Identity-H "
            b"/DescendantFonts [9 0 R] >>",
            b"<< /Type /Font /Subtype /CIDFontType2 /BaseFont /Test "
            b"/CIDSystemInfo << /Registry (Adobe) /Ordering (Identity) /Supplement 0 >> "
            b"/CIDToGIDMap /Identity /FontDescriptor 10 0 R >>",
            b"<< /Type /FontDescriptor /FontName /Test /FontFile2 11 0 R >>",
            _stream(b"", b"0000"),
        ],
    )

    # Damaged PDF/A-4 with a Type 0 font whose descendant CIDFont has no
    # embedded font program.
    xmp4 = (
        b"<?xpacket begin='\xef\xbb\xbf' id='W5M0MpCehiHzreSzNTczkc9d'?>"
        b"<x:xmpmeta xmlns:x='adobe:ns:meta/'><rdf:RDF xmlns:rdf='http://www.w3.org/1999/02/22-rdf-syntax-ns#'>"
        b"<rdf:Description rdf:about='' xmlns:pdfaid='http://www.aiim.org/pdfa/ns/id/'>"
        b"<pdfaid:part>4</pdfaid:part><pdfaid:rev>2020</pdfaid:rev>"
        b"</rdf:Description></rdf:RDF></x:xmpmeta><?xpacket end='w'?>"
    )
    _pdf(
        write,
        "pdfa4-type0-unembedded.pdf",
        b"%PDF-2.0",
        [
            b"<< /Type /Catalog /Pages 2 0 R /Metadata 6 0 R >>",
            b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] "
            b"/Resources << /Font << /F1 4 0 R >> >> >>",
            b"<< /Type /Font /Subtype /Type0 /BaseFont /Test /Encoding /Identity-H "
            b"/DescendantFonts [5 0 R] >>",
            b"<< /Type /Font /Subtype /CIDFontType2 /BaseFont /Test "
            b"/CIDSystemInfo << /Registry (Adobe) /Ordering (Identity) /Supplement 0 >> "
            b"/FontDescriptor 7 0 R >>",
            _stream(b"/Type /Metadata /Subtype /XML", xmp4),
            b"<< /Type /FontDescriptor /FontName /Test >>",
        ],
    )

    # PDF/A-2b clean forms: a text Widget with a stream /AP, a button Widget
    # whose /AP /N is an appearance state dictionary inherited from its parent
    # field's /FT /Btn, and exempt Link and zero-area Text annotations.
    _pdf(
        write,
        "pdfa2b-clean-forms.pdf",
        b"%PDF-1.7",
        [
            b"<< /Type /Catalog /Pages 2 0 R /OutputIntents [5 0 R] /Metadata 7 0 R "
            b"/AcroForm 8 0 R >>",
            b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 4 0 R "
            b"/Resources << >> /Annots [9 0 R 10 0 R 11 0 R 12 0 R] >>",
            _stream(b"", b""),
            b"<< /Type /OutputIntent /S /GTS_PDFA1 /DestOutputProfile 6 0 R >>",
            _profile(),
            _xmp(b"2"),
            b"<< /Fields [11 0 R 13 0 R] /NeedAppearances false >>",
            b"<< /Type /Annot /Subtype /Link /Rect [0 0 10 10] /F 4 >>",
            b"<< /Type /Annot /Subtype /Text /Rect [10 10 10 10] /F 4 >>",
            b"<< /Type /Annot /Subtype /Widget /FT /Tx /T (name) /Rect [20 20 60 40] "
            b"/F 4 /AP << /N 14 0 R >> >>",
            b"<< /Type /Annot /Subtype /Widget /Parent 13 0 R /Rect [60 20 80 40] "
            b"/F 4 /AP << /N << /On 15 0 R /Off 16 0 R >> >> >>",
            b"<< /FT /Btn /T (check) /Kids [12 0 R] >>",
            _stream(b"/Type /XObject /Subtype /Form /BBox [0 0 40 20]", b""),
            _stream(b"/Type /XObject /Subtype /Form /BBox [0 0 20 20]", b""),
            _stream(b"/Type /XObject /Subtype /Form /BBox [0 0 20 20]", b""),
        ],
    )

    # PDF/A-2b damaged forms: missing /AP (Text and Widget), an /AP dictionary
    # with an extra /R key, a non-button /N holding a dictionary, a button /N
    # holding a stream, AcroForm /NeedAppearances true and /XFA, and catalog
    # /NeedsRendering.
    _pdf(
        write,
        "pdfa2b-damaged-forms.pdf",
        b"%PDF-1.4",
        [
            b"<< /Type /Catalog /Pages 2 0 R /OutputIntents [5 0 R] /Metadata 7 0 R "
            b"/AcroForm 8 0 R /NeedsRendering true >>",
            b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 4 0 R "
            b"/Resources << >> /Annots [9 0 R 10 0 R 11 0 R 12 0 R 13 0 R] >>",
            _stream(b"", b""),
            b"<< /Type /OutputIntent /S /GTS_PDFA1 /DestOutputProfile 6 0 R >>",
            _profile(),
            _xmp(b"2"),
            b"<< /Fields [10 0 R 11 0 R 13 0 R] /NeedAppearances true /XFA 15 0 R >>",
            b"<< /Type /Annot /Subtype /Text /Rect [0 0 10 10] /F 4 >>",
            b"<< /Type /Annot /Subtype /Widget /FT /Tx /T (name) /Rect [20 20 60 40] "
            b"/F 4 /AP << /N << /Off 14 0 R >> >> >>",
            b"<< /Type /Annot /Subtype /Widget /FT /Btn /T (button) /Rect [60 20 80 40] "
            b"/F 4 /AP << /N 14 0 R >> >>",
            b"<< /Type /Annot /Subtype /Text /Rect [10 10 20 20] /F 4 "
            b"/AP << /N 14 0 R /R 14 0 R >> >>",
            b"<< /Type /Annot /Subtype /Widget /FT /Tx /T (empty) /Rect [70 20 90 40] "
            b"/F 4 >>",
            _stream(b"/Type /XObject /Subtype /Form /BBox [0 0 10 10]", b""),
            _stream(b"/Type /XFA", b"<xdp:xdp/>"),
        ],
    )

    # PDF/A-2b damaged nested resources: the page only names a Form XObject
    # whose own /Resources holds an unembedded font and a PostScript XObject.
    _pdf(
        write,
        "pdfa2b-damaged-nested.pdf",
        b"%PDF-1.7",
        [
            b"<< /Type /Catalog /Pages 2 0 R /OutputIntents [5 0 R] /Metadata 7 0 R >>",
            b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 4 0 R "
            b"/Resources << /XObject << /Fm 8 0 R >> >> >>",
            _stream(b"", b"q /Fm Do Q"),
            b"<< /Type /OutputIntent /S /GTS_PDFA1 /DestOutputProfile 6 0 R >>",
            _profile(),
            _xmp(b"2"),
            _stream(
                b"/Type /XObject /Subtype /Form /BBox [0 0 10 10] "
                b"/Resources << /Font << /F1 9 0 R >> /XObject << /PS0 10 0 R >> >>",
                b"",
            ),
            b"<< /Type /Font /Subtype /TrueType /BaseFont /F1 /FirstChar 65 /LastChar 65 /Widths [500] >>",
            _stream(b"/Type /XObject /Subtype /PS", b""),
        ],
    )

    # PDF/A-2b clean nested resources: a Form XObject whose font is embedded.
    _pdf(
        write,
        "pdfa2b-clean-nested.pdf",
        b"%PDF-1.7",
        [
            b"<< /Type /Catalog /Pages 2 0 R /OutputIntents [5 0 R] /Metadata 7 0 R >>",
            b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 4 0 R "
            b"/Resources << /XObject << /Fm 8 0 R >> >> >>",
            _stream(b"", b"q /Fm Do Q"),
            b"<< /Type /OutputIntent /S /GTS_PDFA1 /DestOutputProfile 6 0 R >>",
            _profile(),
            _xmp(b"2"),
            _stream(
                b"/Type /XObject /Subtype /Form /BBox [0 0 10 10] "
                b"/Resources << /Font << /F1 9 0 R >> >>",
                b"",
            ),
            b"<< /Type /Font /Subtype /TrueType /BaseFont /F1 /FirstChar 65 /LastChar 65 /Widths [500] /FontDescriptor 10 0 R >>",
            b"<< /Type /FontDescriptor /FontName /F1 /FontFile2 11 0 R >>",
            _stream(b"", b"0000"),
        ],
    )

    # PDF/A-1b output intents: the first intent has /S /GTS_PDFX instead of
    # /GTS_PDFA1, and the two intents name different indirect profiles.
    _pdf(
        write,
        "pdfa1b-damaged-output-intents.pdf",
        b"%PDF-1.4",
        [
            b"<< /Type /Catalog /Pages 2 0 R /OutputIntents [4 0 R 7 0 R] /Metadata 6 0 R >>",
            b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>",
            b"<< /Type /OutputIntent /S /GTS_PDFX /DestOutputProfile 5 0 R >>",
            _profile(),
            _xmp(b"1"),
            b"<< /Type /OutputIntent /S /GTS_PDFA1 /DestOutputProfile 8 0 R >>",
            _profile(),
        ],
    )

    # PDF/A-1b Info/XMP synchronization: /Info Keywords and Creator are
    # present, but the XMP packet has a different pdf:Keywords and no
    # xmp:CreatorTool; Title matches so older checks report nothing.
    xmp1 = (
        b"<?xpacket begin='\xef\xbb\xbf' id='W5M0MpCehiHzreSzNTczkc9d'?>"
        b"<x:xmpmeta xmlns:x='adobe:ns:meta/'><rdf:RDF xmlns:rdf='http://www.w3.org/1999/02/22-rdf-syntax-ns#'>"
        b"<rdf:Description rdf:about='' xmlns:pdfaid='http://www.aiim.org/pdfa/ns/id/' "
        b"xmlns:dc='http://purl.org/dc/elements/1.1/' xmlns:pdf='http://ns.adobe.com/pdf/1.3/'>"
        b"<pdfaid:part>1</pdfaid:part><pdfaid:conformance>b</pdfaid:conformance>"
        b"<dc:title><rdf:Alt><rdf:li xml:lang='x-default'>Same</rdf:li></rdf:Alt></dc:title>"
        b"<pdf:Keywords>XMP keys</pdf:Keywords>"
        b"</rdf:Description></rdf:RDF></x:xmpmeta><?xpacket end='w'?>"
    )
    _pdf(
        write,
        "pdfa1b-damaged-info-sync.pdf",
        b"%PDF-1.4",
        [
            b"<< /Type /Catalog /Pages 2 0 R /OutputIntents [4 0 R] /Metadata 6 0 R >>",
            b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>",
            b"<< /Type /OutputIntent /S /GTS_PDFA1 /DestOutputProfile 5 0 R >>",
            _profile(),
            _stream(b"/Type /Metadata /Subtype /XML", xmp1),
            b"<< /Title (Same) /Keywords (Info keys) /Creator (Info creator) >>",
        ],
        b"/Info 7 0 R",
    )

    # PDF/A-1b embedded file via catalog /AF (no /Names /EmbeddedFiles):
    # the file specification carries an /EF dictionary, which §6.1.11 forbids.
    _pdf(
        write,
        "pdfa1b-damaged-embedded-af.pdf",
        b"%PDF-1.4",
        [
            b"<< /Type /Catalog /Pages 2 0 R /OutputIntents [4 0 R] /Metadata 6 0 R /AF [7 0 R] >>",
            b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>",
            b"<< /Type /OutputIntent /S /GTS_PDFA1 /DestOutputProfile 5 0 R >>",
            _profile(),
            _xmp(b"1"),
            b"<< /Type /Filespec /F (a.txt) /UF (a.txt) /EF << /F 8 0 R >> >>",
            _stream(b"/Type /EmbeddedFile /Subtype /text#2Fplain", b"x"),
        ],
    )
    from make_pdfa_extra import make_pdfa_extra

    make_pdfa_extra(write)
    from make_pdfa_validation import make_pdfa_validation

    make_pdfa_validation(write)
    from make_pdfa_validation2 import make_pdfa_validation2

    make_pdfa_validation2(write)
    from make_pdfa_validation3 import make_pdfa_validation3

    make_pdfa_validation3(write)
    from make_pdfa_validation4 import make_pdfa_validation4

    make_pdfa_validation4(write)
    from make_pdfa_validation5 import make_pdfa_validation5

    make_pdfa_validation5(write)
    from make_pdfa_validation6 import make_pdfa_validation6

    make_pdfa_validation6(write)
    from make_pdfa_validation7 import make_pdfa_validation7

    make_pdfa_validation7(write)
    from make_pdfa_validation8 import make_pdfa_validation8

    make_pdfa_validation8(write)

    from make_pdfa_validation9 import make_pdfa_validation9

    make_pdfa_validation9(write)

    from make_pdfa_validation10 import make_pdfa_validation10

    make_pdfa_validation10(write)

    from make_pdfa_validation11 import make_pdfa_validation11

    make_pdfa_validation11(write)

    from make_pdfa_validation12 import make_pdfa_validation12

    make_pdfa_validation12(write)
    from make_pdfa_validation13 import make_pdfa_validation13

    make_pdfa_validation13(write)
    from make_pdfa_validation14 import make_pdfa_validation14

    make_pdfa_validation14(write)
    from make_pdfa_validation15 import make_pdfa_validation15

    make_pdfa_validation15(write); from make_pdfa_validation16 import make_pdfa_validation16; make_pdfa_validation16(write); from make_pdfa_validation17 import make_pdfa_validation17; make_pdfa_validation17(write); from make_pdfa_validation26 import make_pdfa_validation26; make_pdfa_validation26(write)
