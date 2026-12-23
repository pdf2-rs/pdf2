"""Generate the wave-14 rendering fixtures (ISO 32000-2 clauses):

- opentype-truetype.pdf: `/FontFile3` with `/Subtype /OpenType` carrying
  TrueType outlines on a simple font and a CIDFontType2 (7.4.9, 9.6.2);
- oc-usage.pdf: optional-content `/Usage /View /ViewState /OFF` hides a group
  even when `/D /ON` lists it, for declared groups and direct OCG/OCMD
  dictionaries (8.11.4.4);
- type1-seac.pdf: `seac` accent displacements are in glyph space and scaled
  by 1/1000 em (Type 1 Font Format §10.4, 9.6.2);
- jpx-alpha.pdf: `/JPXDecode` alpha channel via `/DecodeParms /SMaskInData`
  values 1 (straight) and 2 (premultiplied) (7.4.9).
"""

import base64

# A 2x1 lossless RGBA JPEG 2000 image: (0, 128, 0, alpha 128), then opaque red.
RGBA_JP2 = base64.b64decode(
    "AAAADGpQICANCocKAAAAFGZ0eXBqcDIgAAAAAGpwMiAAAABPanAyaAAAABZpaGRyAAAAAQAAAAIABAcHAAAAAAAPY29scgEAAAAAABAAAAAiY2RlZgAEAAAAAAABAAEAAAACAAIAAAADAAMAAQAAAAAAnmpwMmP/T/9RADIAAAAAAAIAAAABAAAAAAAAAAAAAAACAAAAAQAAAAAAAAAAAAQHAQEHAQEHAQEHAQH/UgAMAAAAAQAABAQAAf9cAARAQP9kACUAAUNyZWF0ZWQgYnkgT3BlbkpQRUcgdmVyc2lvbiAyLjUuNP+QAAoAAAAAACMAAf+T34AYBaLd34AQDF/fgBAJP8+0CAsX/9k="
)


def make_rendering_w14(
    Writer,
    classic_table,
    write,
    truetype_font,
    type1_encrypt,
    type1_number,
    type1_charstring,
):
    _opentype_truetype(Writer, classic_table, write, truetype_font)
    _oc_usage(Writer, classic_table, write)
    _type1_seac(Writer, classic_table, write, type1_encrypt, type1_number, type1_charstring)
    _jpx_alpha(Writer, classic_table, write)


def _finish(writer, classic_table, write, name):
    classic_table(writer.out, writer.offsets, b"/Root 1 0 R", len(writer.out))
    write(name, bytes(writer.out))


def _opentype_truetype(Writer, classic_table, write, truetype_font):
    font = truetype_font()
    writer = Writer()
    writer.obj(1, b"<< /Type /Catalog /Pages 2 0 R >>")
    writer.obj(2, b"<< /Type /Pages /Kids [3 0 R 8 0 R] /Count 2 >>")
    writer.obj(
        3,
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 120 100] /Contents 4 0 R"
        b" /Resources << /Font << /F1 5 0 R >> >> >>",
    )
    writer.stream(4, b"", b"BT /F1 80 Tf 10 10 Td (AB) Tj ET")
    writer.obj(
        5,
        b"<< /Type /Font /Subtype /TrueType /BaseFont /Fixture"
        b" /FirstChar 65 /LastChar 66 /Widths [600 600] /Encoding /WinAnsiEncoding"
        b" /FontDescriptor 6 0 R >>",
    )
    writer.obj(
        6,
        b"<< /Type /FontDescriptor /FontName /Fixture /Flags 32"
        b" /FontBBox [0 0 600 800] /ItalicAngle 0 /Ascent 800 /Descent -200"
        b" /CapHeight 700 /StemV 80 /FontFile3 7 0 R >>",
    )
    writer.stream(
        7,
        b"/Subtype /OpenType /Length1 %d" % len(font),
        font,
    )
    writer.obj(
        8,
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 120 100] /Contents 9 0 R"
        b" /Resources << /Font << /F1 10 0 R >> >> >>",
    )
    writer.stream(9, b"", b"BT /F1 80 Tf 10 10 Td <00010002> Tj ET")
    writer.obj(
        10,
        b"<< /Type /Font /Subtype /Type0 /BaseFont /Fixture /Encoding /Identity-H"
        b" /DescendantFonts [11 0 R] >>",
    )
    writer.obj(
        11,
        b"<< /Type /Font /Subtype /CIDFontType2 /BaseFont /Fixture"
        b" /CIDSystemInfo << /Registry (Adobe) /Ordering (Identity) /Supplement 0 >>"
        b" /FontDescriptor 12 0 R /DW 600 /CIDToGIDMap /Identity >>",
    )
    writer.obj(
        12,
        b"<< /Type /FontDescriptor /FontName /Fixture /Flags 32"
        b" /FontBBox [0 0 600 800] /ItalicAngle 0 /Ascent 800 /Descent -200"
        b" /CapHeight 700 /StemV 80 /FontFile3 13 0 R >>",
    )
    writer.stream(
        13,
        b"/Subtype /OpenType /Length1 %d" % len(font),
        font,
    )
    _finish(writer, classic_table, write, "opentype-truetype.pdf")


def _oc_usage(Writer, classic_table, write):
    writer = Writer()
    writer.obj(
        1,
        b"<< /Type /Catalog /Pages 2 0 R /OCProperties"
        b" << /OCGs [5 0 R 6 0 R 7 0 R]"
        b" /D << /BaseState /ON /ON [5 0 R 7 0 R] /OFF [6 0 R]"
        b" /Order [5 0 R 6 0 R 7 0 R] >> >> >>",
    )
    writer.obj(2, b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>")
    writer.obj(
        3,
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 170 60] /Contents 4 0 R"
        b" /Annots [10 0 R] /Resources << /Properties << /A 5 0 R /B 6 0 R /C 7 0 R"
        b" /D 8 0 R /E 9 0 R >> >> >>",
    )
    writer.stream(
        4,
        b"",
        b"/P /A BDC 1 0 0 rg 10 20 20 20 re f EMC\n"
        b"/P /B BDC 0 1 0 rg 40 20 20 20 re f EMC\n"
        b"/P /C BDC 0 0 1 rg 70 20 20 20 re f EMC\n"
        b"/P /D BDC 1 1 0 rg 100 20 20 20 re f EMC\n"
        b"/P /E BDC 1 0 1 rg 130 20 20 20 re f EMC\n",
    )
    writer.obj(
        5,
        b"<< /Type /OCG /Name (ViewOff)"
        b" /Usage << /View << /ViewState /OFF >> >> >>",
    )
    writer.obj(
        6,
        b"<< /Type /OCG /Name (ConfigOff)"
        b" /Usage << /View << /ViewState /ON >> >> >>",
    )
    writer.obj(
        7,
        b"<< /Type /OCG /Name (ViewOn)"
        b" /Usage << /View << /ViewState /ON >> >> >>",
    )
    writer.obj(
        8,
        b"<< /Type /OCMD /OCGs 5 0 R"
        b" /Usage << /View << /ViewState /OFF >> >> >>",
    )
    writer.obj(
        9,
        b"<< /Type /OCG /Name (Direct)"
        b" /Usage << /View << /ViewState /OFF >> >> >>",
    )
    writer.obj(
        10,
        b"<< /Type /Annot /Subtype /Square /Rect [10 40 30 55] /F 4 /OC 8 0 R"
        b" /AP << /N 11 0 R >> >>",
    )
    writer.stream(
        11,
        b"/Type /XObject /Subtype /Form /BBox [0 0 20 15]",
        b"0 0 0 rg 0 0 20 15 re f",
    )
    _finish(writer, classic_table, write, "oc-usage.pdf")


def _type1_seac(Writer, classic_table, write, type1_encrypt, type1_number, type1_charstring):
    hsbw, rmoveto, rlineto, closepath, endchar = (
        b"\x0d", b"\x15", b"\x05", b"\x09", b"\x0e"
    )
    seac = b"\x0c\x06"
    box = lambda width: type1_charstring(
        [0, width, hsbw, 0, 0, rmoveto, 300, 0, rlineto, 0, 300, rlineto,
         -300, 0, rlineto, closepath, endchar]
    )
    base = box(1000)
    accent = type1_charstring(
        [0, 0, hsbw, 0, 0, rmoveto, 100, 0, rlineto, 0, 100, rlineto,
         -100, 0, rlineto, closepath, endchar]
    )
    # asb 0, adx 100 (0.1 em), ady 500 (0.5 em), base A (65), accent grave (193).
    composed = type1_charstring([0, 100, 500, 65, 193, seac, endchar])
    notdef = box(500)
    private = (
        b"/Private 5 dict dup begin\n"
        b"/lenIV -1 def\n"
        b"/BlueValues [] def\n"
        b"/CharStrings 4 dict dup begin\n"
        b"/.notdef %d RD " % len(notdef) + notdef + b" ND\n"
        b"/A %d RD " % len(base) + base + b" ND\n"
        b"/grave %d RD " % len(accent) + accent + b" ND\n"
        b"/agrave %d RD " % len(composed) + composed + b" ND\n"
        b"end\nend\n"
    )
    encrypted = type1_encrypt(b"\x00\x00\x00\x00" + private, 55665)
    program = (
        b"%!PS-AdobeFont-1.0: SeacFixture 1.0\n"
        b"%%CreationDate: 2026-12-23\n"
        b"9 dict begin\n"
        b"/FontName /SeacFixture def\n"
        b"/PaintType 0 def\n"
        b"/FontType 1 def\n"
        b"/FontMatrix [0.001 0 0 0.001 0 0] readonly def\n"
        b"/FontBBox [0 0 1000 800] readonly def\n"
        b"/Encoding StandardEncoding def\n"
        b"currentdict end\n"
        b"currentfile eexec\n"
        + encrypted.hex().encode()
        + b"\n0000000000000000\ncleartomark\n"
    )
    writer = Writer()
    writer.obj(1, b"<< /Type /Catalog /Pages 2 0 R >>")
    writer.obj(2, b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>")
    writer.obj(
        3,
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 4 0 R"
        b" /Resources << /Font << /F1 5 0 R >> >> >>",
    )
    writer.stream(4, b"", b"BT /F1 100 Tf 20 20 Td (A) Tj ET")
    writer.obj(
        5,
        b"<< /Type /Font /Subtype /Type1 /BaseFont /SeacFixture"
        b" /FirstChar 65 /LastChar 65 /Widths [1000]"
        b" /Encoding << /Type /Encoding /Differences [65 /agrave] >>"
        b" /FontDescriptor 6 0 R >>",
    )
    writer.obj(
        6,
        b"<< /Type /FontDescriptor /FontName /SeacFixture /Flags 4"
        b" /FontBBox [0 0 1000 800] /ItalicAngle 0 /Ascent 800 /Descent 0"
        b" /CapHeight 700 /StemV 80 /FontFile 7 0 R >>",
    )
    writer.stream(7, b"/Length1 %d /Length3 0" % len(program), program)
    _finish(writer, classic_table, write, "type1-seac.pdf")


def _jpx_alpha(Writer, classic_table, write):
    writer = Writer()
    writer.obj(1, b"<< /Type /Catalog /Pages 2 0 R >>")
    writer.obj(2, b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>")
    writer.obj(
        3,
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 80 20] /Contents 4 0 R"
        b" /Resources << /XObject << /Im1 5 0 R /Im2 6 0 R >> >> >>",
    )
    writer.stream(
        4,
        b"",
        b"q 40 0 0 20 0 0 cm /Im1 Do Q\n"
        b"q 40 0 0 20 40 0 cm /Im2 Do Q\n",
    )
    writer.stream(
        5,
        b"/Type /XObject /Subtype /Image /Width 2 /Height 1 /Filter /JPXDecode"
        b" /DecodeParms << /SMaskInData 1 >>",
        RGBA_JP2,
    )
    writer.stream(
        6,
        b"/Type /XObject /Subtype /Image /Width 2 /Height 1 /Filter /JPXDecode"
        b" /DecodeParms << /SMaskInData 2 >>",
        RGBA_JP2,
    )
    _finish(writer, classic_table, write, "jpx-alpha.pdf")
