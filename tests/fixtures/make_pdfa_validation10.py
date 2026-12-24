"""Generate clean and damaged PDF/A fixtures for wave-19 clause groups.

Groups: an embedded TrueType program's `cmap` table (19005-2/3 6.2.11.4.2),
its `cmap` subtable encoding records (19005-2/3 6.2.11.6) and
optional-content group `/Name`/`/Intent` entries (19005-2/3 6.9). Each
damaged fixture differs from its clean control only in the defect under test.
"""

from make_pdfa_damaged import _pdf, _stream
from make_pdfa_validation4 import _base


def _cmap_table(entries):
    """A minimal `cmap` table whose encoding records name `(platform, encoding)`."""
    count = len(entries)
    table = b"\x00\x00" + count.to_bytes(2, "big")
    offset = 4 + 8 * count
    for platform, encoding in entries:
        table += (
            platform.to_bytes(2, "big")
            + encoding.to_bytes(2, "big")
            + offset.to_bytes(4, "big")
        )
        offset += 4
    return table + b"\x00\x00\x00\x00" * count


def _sfnt(tables):
    """A minimal sfnt program whose table directory names `tables`.

    An entry is a tag or a `(tag, data)` pair; a bare `cmap` tag gets one
    Microsoft Unicode `(3,1)` encoding record.
    """
    entries = []
    for item in tables:
        if isinstance(item, tuple):
            entries.append(item)
        elif item == b"cmap":
            entries.append((item, _cmap_table([(3, 1)])))
        else:
            entries.append((item, b"\x00" * 4))
    count = len(entries)
    header = b"\x00\x01\x00\x00" + bytes([count >> 8, count & 0xFF]) + b"\x00" * 6
    directory = b""
    body = b""
    offset = 12 + 16 * count
    for tag, data in entries:
        directory += (
            tag
            + b"\x00\x00\x00\x00"
            + offset.to_bytes(4, "big")
            + len(data).to_bytes(4, "big")
        )
        body += data
        offset += len(data)
    return header + directory + body


def _truetype_font(name, program, first=8, symbolic=False):
    descriptor = first + 1
    program_object = first + 2
    encoding = b"" if symbolic else b" /Encoding /WinAnsiEncoding"
    flags = b"4" if symbolic else b"32"
    base = b"/ABCDEF+" + name.encode()
    return [
        b"<< /Type /Font /Subtype /TrueType /BaseFont " + base + encoding
        + b" /FirstChar 0 /LastChar 0 /Widths [500] /FontDescriptor "
        + str(descriptor).encode() + b" 0 R >>",
        b"<< /Type /FontDescriptor /FontName " + base + b" /Flags " + flags
        + b" /FontFile2 " + str(program_object).encode() + b" 0 R >>",
        _stream(b"/Length1 %d" % len(program), program),
    ]


def make_pdfa_validation10(write):
    # Embedded TrueType cmap table: clean carries cmap+glyf; damaged carries
    # glyf+head and no cmap.
    header, objects = _base(
        b"q Q",
        resources=b"<< /Font << /F1 8 0 R >> >>",
        extra=_truetype_font("CmapTest", _sfnt([b"cmap", b"glyf"])),
    )
    _pdf(write, "pdfa2b-clean-truetype-cmap.pdf", header, objects)
    header, objects = _base(
        b"q Q",
        resources=b"<< /Font << /F1 8 0 R >> >>",
        extra=_truetype_font("CmapTest", _sfnt([b"glyf", b"head"])),
    )
    _pdf(write, "pdfa2b-damaged-truetype-cmap.pdf", header, objects)

    # TrueType cmap encoding records (6.2.11.6): clean pairs a non-symbolic
    # font with a Microsoft Unicode (3,1) subtable and a symbolic font with
    # one (3,0) encoding; damaged has a non-symbolic font with only (3,0) and
    # a symbolic font with two encodings and no (3,0) subtable.
    clean_fonts = _truetype_font(
        "CmapTest", _sfnt([(b"cmap", _cmap_table([(3, 1), (3, 0)])), b"glyf"])
    ) + _truetype_font(
        "CmapSym", _sfnt([(b"cmap", _cmap_table([(3, 0)])), b"glyf"]),
        first=11,
        symbolic=True,
    )
    header, objects = _base(
        b"q Q",
        resources=b"<< /Font << /F1 8 0 R /F2 11 0 R >> >>",
        extra=clean_fonts,
    )
    _pdf(write, "pdfa2b-clean-truetype-cmap-encoding.pdf", header, objects)
    damaged_fonts = _truetype_font(
        "CmapTest", _sfnt([(b"cmap", _cmap_table([(3, 0)])), b"glyf"])
    ) + _truetype_font(
        "CmapSym", _sfnt([(b"cmap", _cmap_table([(3, 1), (1, 0)])), b"glyf"]),
        first=11,
        symbolic=True,
    )
    header, objects = _base(
        b"q Q",
        resources=b"<< /Font << /F1 8 0 R /F2 11 0 R >> >>",
        extra=damaged_fonts,
    )
    _pdf(write, "pdfa2b-damaged-truetype-cmap-encoding.pdf", header, objects)

    # Optional-content groups (6.9): clean OCGs carry non-empty names and a
    # View/Design intent; damaged has an empty name and a bogus intent. Both
    # reference every OCG in /D /Order so only this group trips.
    oc_properties = (
        b"/OCProperties << /OCGs [8 0 R 9 0 R] /D << /Name (Default)"
        b" /Order [8 0 R 9 0 R] >> >>"
    )
    header, objects = _base(
        b"q Q",
        extra=[
            b"<< /Type /OCG /Name (A) >>",
            b"<< /Type /OCG /Name (B) /Intent /View >>",
        ],
    )
    objects[0] = objects[0][:-2] + b" " + oc_properties + b" >>"
    _pdf(write, "pdfa2b-clean-ocg-name.pdf", header, objects)
    header, objects = _base(
        b"q Q",
        extra=[
            b"<< /Type /OCG /Name () >>",
            b"<< /Type /OCG /Name (B) /Intent /Bogus >>",
        ],
    )
    objects[0] = objects[0][:-2] + b" " + oc_properties + b" >>"
    _pdf(write, "pdfa2b-damaged-ocg-name.pdf", header, objects)
