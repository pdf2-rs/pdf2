"""Generate the PDF/A-4 catalog/XMP/CIDFont and PDF/A-1b /Info fixtures.

Kept out of `make_pdfa_damaged.py` so both generators stay under the 500-line
source gate; `make_pdfa_damaged` calls this after its own fixtures.
"""

from make_pdfa_damaged import _pdf, _profile, _stream, _xmp


def make_pdfa_extra(write):
    xmp4 = (
        b"<?xpacket begin='\xef\xbb\xbf' id='W5M0MpCehiHzreSzNTczkc9d'?>"
        b"<x:xmpmeta xmlns:x='adobe:ns:meta/'><rdf:RDF xmlns:rdf='http://www.w3.org/1999/02/22-rdf-syntax-ns#'>"
        b"<rdf:Description rdf:about='' xmlns:pdfaid='http://www.aiim.org/pdfa/ns/id/'>"
        b"<pdfaid:part>4</pdfaid:part><pdfaid:rev>2020</pdfaid:rev>"
        b"</rdf:Description></rdf:RDF></x:xmpmeta><?xpacket end='w'?>"
    )
    # PDF/A-4 catalog and output-intent clauses: /Perms carries a key other
    # than DocMDP plus the PDF/A-2/3-only /UR3 key, an output intent carries
    # /DestOutputProfileRef, and the XMP packet omits the PDF/A Identification
    # namespace URI.
    xmp4_no_ns = (
        b"<?xpacket begin='\xef\xbb\xbf' id='W5M0MpCehiHzreSzNTczkc9d'?>"
        b"<x:xmpmeta xmlns:x='adobe:ns:meta/'><rdf:RDF xmlns:rdf='http://www.w3.org/1999/02/22-rdf-syntax-ns#'>"
        b"<rdf:Description rdf:about='' xmlns:pdfaid='urn:wrong'>"
        b"<pdfaid:part>4</pdfaid:part><pdfaid:rev>2020</pdfaid:rev>"
        b"</rdf:Description></rdf:RDF></x:xmpmeta><?xpacket end='w'?>"
    )
    _pdf(
        write,
        "pdfa4-damaged-catalog.pdf",
        b"%PDF-2.0",
        [
            b"<< /Type /Catalog /Pages 2 0 R /OutputIntents [5 0 R] /Metadata 7 0 R "
            b"/Perms << /DocMDP << >> /UR3 << >> /Bogus << >> >> >>",
            b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 4 0 R "
            b"/Resources << >> >>",
            _stream(b"", b""),
            b"<< /Type /OutputIntent /S /GTS_PDFA1 /DestOutputProfile 6 0 R "
            b"/DestOutputProfileRef << /Type /OutputIntentRef >> >>",
            _profile(),
            _stream(b"/Type /Metadata /Subtype /XML", xmp4_no_ns),
        ],
    )

    # PDF/A-4 Type 2 CIDFont: the embedded CIDFontType2 has no CIDToGIDMap.
    _pdf(
        write,
        "pdfa4-damaged-cidtogid.pdf",
        b"%PDF-2.0",
        [
            b"<< /Type /Catalog /Pages 2 0 R /Metadata 6 0 R >>",
            b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 4 0 R "
            b"/Resources << /Font << /F1 5 0 R >> >> >>",
            _stream(b"", b"q Q"),
            b"<< /Type /Font /Subtype /Type0 /BaseFont /Test /Encoding /Identity-H "
            b"/DescendantFonts [7 0 R] >>",
            _stream(b"/Type /Metadata /Subtype /XML", xmp4),
            b"<< /Type /Font /Subtype /CIDFontType2 /BaseFont /Test "
            b"/CIDSystemInfo << /Registry (Adobe) /Ordering (Identity) /Supplement 0 >> "
            b"/FontDescriptor 8 0 R >>",
            b"<< /Type /FontDescriptor /FontName /Test /FontFile2 9 0 R >>",
            _stream(b"", b"0000"),
        ],
    )

    # Clean PDF/A-4 carrying the same kinds of objects without the violations:
    # only DocMDP in /Perms, no /DestOutputProfileRef, the identification
    # namespace in XMP, and an embedded CIDFontType2 with /CIDToGIDMap /Identity.
    xmp4_clean = (
        b"<?xpacket begin='\xef\xbb\xbf' id='W5M0MpCehiHzreSzNTczkc9d'?>"
        b"<x:xmpmeta xmlns:x='adobe:ns:meta/'><rdf:RDF xmlns:rdf='http://www.w3.org/1999/02/22-rdf-syntax-ns#'>"
        b"<rdf:Description rdf:about='' xmlns:pdfaid='http://www.aiim.org/pdfa/ns/id/'>"
        b"<pdfaid:part>4</pdfaid:part><pdfaid:rev>2020</pdfaid:rev>"
        b"</rdf:Description></rdf:RDF></x:xmpmeta><?xpacket end='w'?>"
    )
    _pdf(
        write,
        "pdfa4-clean-catalog.pdf",
        b"%PDF-2.0",
        [
            b"<< /Type /Catalog /Pages 2 0 R /OutputIntents [5 0 R] /Metadata 7 0 R "
            b"/Perms << /DocMDP << >> >> >>",
            b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 4 0 R "
            b"/Resources << /Font << /F1 10 0 R >> >> >>",
            _stream(b"", b"q Q"),
            b"<< /Type /OutputIntent /S /GTS_PDFA1 /DestOutputProfile 6 0 R >>",
            _profile(),
            _stream(b"/Type /Metadata /Subtype /XML", xmp4_clean),
            b"<< /Type /Font /Subtype /CIDFontType2 /BaseFont /Test "
            b"/CIDSystemInfo << /Registry (Adobe) /Ordering (Identity) /Supplement 0 >> "
            b"/CIDToGIDMap /Identity /FontDescriptor 9 0 R >>",
            b"<< /Type /FontDescriptor /FontName /Test /FontFile2 11 0 R >>",
            b"<< /Type /Font /Subtype /Type0 /BaseFont /Test /Encoding /Identity-H "
            b"/DescendantFonts [8 0 R] >>",
            _stream(b"", b"0000"),
        ],
    )

    # PDF/A-1b /Info: a non-standard key, which §6.7.3 forbids.
    _pdf(
        write,
        "pdfa1b-damaged-info-keys.pdf",
        b"%PDF-1.4",
        [
            b"<< /Type /Catalog /Pages 2 0 R /OutputIntents [4 0 R] /Metadata 6 0 R >>",
            b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>",
            b"<< /Type /OutputIntent /S /GTS_PDFA1 /DestOutputProfile 5 0 R >>",
            _profile(),
            _xmp(b"1"),
            b"<< /CustomKey (value) >>",
        ],
        b"/Info 7 0 R",
    )
