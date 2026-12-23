"""Generate clean and damaged PDF/A fixtures for wave-15 clause groups.

Groups: simple-font metrics (FirstChar/LastChar/Widths), `.notdef` glyph
references from text-showing operators, trailing data after the last %%EOF,
and PDF/A-4 ToUnicode CMap values. Each damaged fixture differs from its
clean control only in the defects under test.
"""

from make_pdfa_damaged import _pdf, _stream
from make_pdfa_validation4 import _base


def _font_width_objects(bad):
    # Four embedded Type 1 fonts, each with its own matching descriptor.
    objects = []
    specs = [
        (b"TestFontA", b" /FirstChar 65 /LastChar 65 /Widths [500]"),
        (b"TestFontB", b" /FirstChar 65 /LastChar 65 /Widths [500]"),
        (b"TestFontC", b" /FirstChar 65 /LastChar 65 /Widths [500]"),
        (b"TestFontD", b" /FirstChar 65 /LastChar 66 /Widths [500 500]"),
    ]
    for index, (name, metrics) in enumerate(specs):
        if bad:
            if index == 1:
                metrics = metrics.replace(b" /FirstChar 65", b"", 1)
            elif index == 2:
                metrics = metrics.replace(b" /LastChar 65", b"", 1)
            elif index == 3:
                metrics = metrics.replace(b" /Widths [500 500]", b" /Widths [500]", 1)
        base = 8 + index * 3
        objects.append(
            b"<< /Type /Font /Subtype /Type1 /BaseFont /" + name + metrics
            + b" /FontDescriptor %d 0 R >>" % (base + 1)
        )
        objects.append(
            b"<< /Type /FontDescriptor /FontName /" + name
            + b" /Flags 32 /FontFile %d 0 R >>" % (base + 2)
        )
        objects.append(_stream(b"/Length1 4", b"0000"))
    return objects


def _notdef_objects(bad):
    glyph = b".notdef" if bad else b"A"
    return [
        b"<< /Type /Font /Subtype /Type1 /BaseFont /NotdefFont /FirstChar 65 "
        b"/LastChar 65 /Widths [500] /Encoding << /Type /Encoding /Differences [65 /"
        + glyph
        + b"] >> /FontDescriptor 9 0 R >>",
        b"<< /Type /FontDescriptor /FontName /NotdefFont /Flags 32 /FontFile 10 0 R >>",
        _stream(b"/Length1 4", b"0000"),
    ]


def _tounicode_cmap(bad):
    if bad:
        mappings = b"<41> <FEFF>"
        ranges = b"<42> <43> <0000>"
    else:
        mappings = b"<41> <0041>"
        ranges = b"<42> <43> <0042>"
    return (
        b"/CIDInit /ProcSet findresource begin\n"
        b"12 dict begin\nbegincmap\n"
        b"/CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def\n"
        b"/CMapName /Adobe-Identity-UCS def\n/CMapType 2 def\n"
        b"1 begincodespacerange\n<00> <FF>\nendcodespacerange\n"
        b"1 beginbfchar\n" + mappings + b"\nendbfchar\n"
        b"1 beginbfrange\n" + ranges + b"\nendbfrange\n"
        b"endcmap\nCMapName currentdict /CMap defineresource pop\nend\nend\n"
    )


def make_pdfa_validation8(write):
    # Simple-font metrics: clean fonts carry FirstChar, LastChar and a Widths
    # array of the declared length; damaged omits FirstChar on F2, LastChar on
    # F3 and shortens F4's Widths array to one entry.
    resources = b"<< /Font << /F1 8 0 R /F2 11 0 R /F3 14 0 R /F4 17 0 R >> >>"
    content = b"BT /F1 12 Tf 10 10 Td (A) Tj ET"
    for name, bad in [
        ("pdfa2b-clean-font-widths.pdf", False),
        ("pdfa2b-damaged-font-widths.pdf", True),
    ]:
        header, objects = _base(
            content, resources=resources, extra=_font_width_objects(bad)
        )
        _pdf(write, name, header, objects)

    # `.notdef` glyph reference: clean maps code 65 to /A; damaged maps it to
    # /.notdef while the text-showing operator still shows code 65.
    resources = b"<< /Font << /F1 8 0 R >> >>"
    for name, bad in [
        ("pdfa2b-clean-notdef.pdf", False),
        ("pdfa2b-damaged-notdef.pdf", True),
    ]:
        header, objects = _base(
            content, resources=resources, extra=_notdef_objects(bad)
        )
        _pdf(write, name, header, objects)

    # Trailing data: clean ends with the single EOL after %%EOF; damaged
    # appends junk, and a second damaged control appends a second EOL marker.
    header, objects = _base(b"q Q")
    _pdf(write, "pdfa2b-clean-trailing-data.pdf", header, objects)
    chunks = []
    _pdf(lambda _name, data: chunks.append(data), "capture.pdf", header, objects)
    data = chunks[0]
    write("pdfa2b-damaged-trailing-data.pdf", data + b"JUNK")
    write("pdfa2b-damaged-trailing-eol.pdf", data + b"\n")

    # PDF/A-4 ToUnicode: clean maps codes to U+0041..U+0042; damaged maps one
    # code to U+FEFF and a bfrange destination to U+0000.
    resources = b"<< /Font << /F1 8 0 R >> >>"
    content = b"BT /F1 12 Tf 10 10 Td (AB) Tj ET"
    for name, bad in [
        ("pdfa4-clean-tounicode.pdf", False),
        ("pdfa4-damaged-tounicode.pdf", True),
    ]:
        extra = [
            b"<< /Type /Font /Subtype /Type1 /BaseFont /TUFont /FirstChar 65 "
            b"/LastChar 67 /Widths [500 500 500] /Encoding /WinAnsiEncoding "
            b"/FontDescriptor 9 0 R /ToUnicode 11 0 R >>",
            b"<< /Type /FontDescriptor /FontName /TUFont /Flags 32 /FontFile 10 0 R >>",
            _stream(b"/Length1 4", b"0000"),
            _stream(b"", _tounicode_cmap(bad)),
        ]
        header, objects = _base(
            content,
            part=b"4",
            header=b"%PDF-2.0",
            resources=resources,
            extra=extra,
        )
        _pdf(write, name, header, objects)
