"""Generate clean and damaged PDF/A fixtures for wave-19 clause groups.

Groups: an embedded TrueType program's `cmap` table (19005-2/3 6.2.11.4.2)
and optional-content group `/Name`/`/Intent` entries (19005-2/3 6.9). Each
damaged fixture differs from its clean control only in the defect under test.
"""

from make_pdfa_damaged import _pdf, _stream
from make_pdfa_validation4 import _base


def _sfnt(tags):
    """A minimal sfnt program whose table directory names `tags`."""
    count = len(tags)
    header = b"\x00\x01\x00\x00" + bytes([count >> 8, count & 0xFF]) + b"\x00" * 6
    directory = b""
    body = b""
    offset = 12 + 16 * count
    for tag in tags:
        data = b"\x00" * 4
        directory += (
            tag
            + b"\x00\x00\x00\x00"
            + offset.to_bytes(4, "big")
            + len(data).to_bytes(4, "big")
        )
        body += data
        offset += len(data)
    return header + directory + body


def _truetype_font(name, program):
    return [
        b"<< /Type /Font /Subtype /TrueType /BaseFont /ABCDEF+CmapTest"
        b" /Encoding /WinAnsiEncoding /FirstChar 0 /LastChar 0 /Widths [500]"
        b" /FontDescriptor 9 0 R >>",
        b"<< /Type /FontDescriptor /FontName /ABCDEF+CmapTest /Flags 32"
        b" /FontFile2 10 0 R >>",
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
