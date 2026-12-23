"""Generate the wave-13 rendering fixtures (ISO 32000-2 clauses):

- simple-tounicode.pdf: a simple font's `/ToUnicode` map replaces the
  encoding's characters, including one code mapping to several characters
  (9.10.3);
- type3-font-matrix.pdf: a Type 3 font's `/FontMatrix` scales its glyphs and
  `/Widths` into text space (9.6.5);
- type1-font-matrix.pdf: a Type 1 program's `/FontMatrix` scales glyph outlines
  (9.6.2, Type 1 Font Format §5.2);
- glyph-names.pdf: Annex D / Adobe Glyph List names in `/Differences` resolve
  to Unicode characters (9.6.6.1, Annex D);
- flatness.pdf: `i` and ExtGState `/FL` set the curve flatness tolerance
  (8.4.4, Table 58).
"""


def make_rendering_w13(
    Writer,
    classic_table,
    write,
    type1_encrypt,
    type1_number,
    type1_charstring,
    zlib=None,
):
    _simple_tounicode(Writer, classic_table, write)
    _type3_font_matrix(Writer, classic_table, write)
    _type1_font_matrix(
        Writer, classic_table, write, type1_encrypt, type1_number, type1_charstring
    )
    _glyph_names(Writer, classic_table, write)
    _flatness(Writer, classic_table, write)


def _finish(writer, classic_table, write, name):
    classic_table(writer.out, writer.offsets, b"/Root 1 0 R", len(writer.out))
    write(name, bytes(writer.out))


def _simple_tounicode(Writer, classic_table, write):
    cmap = (
        b"/CIDInit /ProcSet findresource begin\n"
        b"12 dict begin\n"
        b"begincmap\n"
        b"/CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def\n"
        b"/CMapName /Adobe-Identity-UCS def\n"
        b"/CMapType 2 def\n"
        b"1 begincodespacerange\n<00> <FF>\nendcodespacerange\n"
        b"2 beginbfchar\n"
        b"<41> <03A9>\n"
        b"<42> <00660069>\n"
        b"endbfchar\n"
        b"1 beginbfrange\n"
        b"<43> <44> <0061>\n"
        b"endbfrange\n"
        b"endcmap\nCMapName currentdict /CMap defineresource pop\nend\nend\n"
    )
    writer = Writer()
    writer.obj(1, b"<< /Type /Catalog /Pages 2 0 R >>")
    writer.obj(2, b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>")
    writer.obj(
        3,
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Contents 4 0 R"
        b" /Resources << /Font << /F1 5 0 R >> >> >>",
    )
    writer.stream(4, b"", b"BT /F1 20 Tf 10 50 Td (ABCD) Tj ET")
    writer.obj(
        5,
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding"
        b" /FirstChar 65 /LastChar 68 /Widths [600 600 600 600] /ToUnicode 6 0 R >>",
    )
    writer.stream(6, b"", cmap)
    _finish(writer, classic_table, write, "simple-tounicode.pdf")


def _type3_font_matrix(Writer, classic_table, write):
    writer = Writer()
    writer.obj(1, b"<< /Type /Catalog /Pages 2 0 R >>")
    writer.obj(2, b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>")
    writer.obj(
        3,
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Contents 4 0 R"
        b" /Resources << /Font << /F1 5 0 R >> >> >>",
    )
    writer.stream(4, b"", b"0 1 0 rg BT /F1 50 Tf 20 20 Td (AB) Tj ET")
    writer.obj(
        5,
        b"<< /Type /Font /Subtype /Type3 /Name /F1"
        b" /FontBBox [0 0 500 500] /FontMatrix [0.002 0 0 0.002 0 0]"
        b" /CharProcs << /A 6 0 R /B 7 0 R >>"
        b" /Encoding << /Type /Encoding /Differences [65 /A 66 /B] >>"
        b" /FirstChar 65 /LastChar 66 /Widths [500 500] >>",
    )
    # FontMatrix 0.002 at 50 pt: 250 glyph units = 25 pt, and width 500 = 50 pt.
    writer.stream(6, b"", b"0 0 250 250 re f")
    writer.stream(7, b"", b"0 0 100 500 re f")
    _finish(writer, classic_table, write, "type3-font-matrix.pdf")


def _type1_font_matrix(
    Writer, classic_table, write, type1_encrypt, type1_number, type1_charstring
):
    hsbw, rmoveto, rlineto, closepath, endchar = (
        b"\x0d", b"\x15", b"\x05", b"\x09", b"\x0e"
    )
    # 500-unit advance, box 0..250 in glyph space; FontMatrix 0.002 makes the
    # box 0.5 em (25 pt at 50 pt) and the width 1.0 em.
    glyph = type1_charstring(
        [0, 500, hsbw, 0, 0, rmoveto, 250, 0, rlineto, 0, 250, rlineto,
         -250, 0, rlineto, closepath, endchar]
    )
    notdef = type1_charstring(
        [0, 500, hsbw, 0, 0, rmoveto, 100, 0, rlineto, 0, 100, rlineto,
         -100, 0, rlineto, closepath, endchar]
    )
    private = (
        b"/Private 5 dict dup begin\n"
        b"/lenIV -1 def\n"
        b"/BlueValues [] def\n"
        b"/CharStrings 2 dict dup begin\n"
        b"/.notdef %d RD " % len(notdef)
        + notdef
        + b" ND\n/A %d RD " % len(glyph)
        + glyph
        + b" ND\nend\nend\n"
    )
    encrypted = type1_encrypt(b"\x00\x00\x00\x00" + private, 55665)
    program = (
        b"%!PS-AdobeFont-1.0: FixtureMatrix 1.0\n"
        b"%%CreationDate: 2026-12-23\n"
        b"9 dict begin\n"
        b"/FontName /FixtureMatrix def\n"
        b"/PaintType 0 def\n"
        b"/FontType 1 def\n"
        b"/FontMatrix [0.002 0 0 0.002 0 0] readonly def\n"
        b"/FontBBox [0 0 250 250] readonly def\n"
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
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 150 100] /Contents 4 0 R"
        b" /Resources << /Font << /F1 5 0 R >> >> >>",
    )
    writer.stream(4, b"", b"1 0 0 rg BT /F1 50 Tf 20 20 Td (A) Tj ET")
    writer.obj(
        5,
        b"<< /Type /Font /Subtype /Type1 /BaseFont /FixtureMatrix"
        b" /FirstChar 65 /LastChar 65 /Widths [1000]"
        b" /Encoding << /Type /Encoding /Differences [65 /A] >>"
        b" /FontDescriptor 6 0 R >>",
    )
    writer.obj(
        6,
        b"<< /Type /FontDescriptor /FontName /FixtureMatrix /Flags 4"
        b" /FontBBox [0 0 250 250] /ItalicAngle 0 /Ascent 250 /Descent 0"
        b" /CapHeight 250 /StemV 80 /FontFile 7 0 R >>",
    )
    writer.stream(7, b"/Length1 %d /Length3 0" % len(program), program)
    _finish(writer, classic_table, write, "type1-font-matrix.pdf")


def _glyph_names(Writer, classic_table, write):
    writer = Writer()
    writer.obj(1, b"<< /Type /Catalog /Pages 2 0 R >>")
    writer.obj(2, b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>")
    writer.obj(
        3,
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 100] /Contents 4 0 R"
        b" /Resources << /Font << /F1 5 0 R >> >> >>",
    )
    writer.stream(4, b"", b"BT /F1 24 Tf 10 40 Td (ABCDEFGHIJ) Tj ET")
    writer.obj(
        5,
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica"
        b" /Encoding << /Type /Encoding /BaseEncoding /WinAnsiEncoding"
        b" /Differences [65 /Lslash /oe /florin /guilsinglleft /perthousand"
        b" /Euro /minus /AE /bullet /registered] >> >>",
    )
    _finish(writer, classic_table, write, "glyph-names.pdf")


def _flatness(Writer, classic_table, write):
    path = (
        b"0 0 m 100 0 l 100 80 0 80 0 100 c h f\n"
    )
    writer = Writer()
    writer.obj(1, b"<< /Type /Catalog /Pages 2 0 R >>")
    writer.obj(2, b"<< /Type /Pages /Kids [3 0 R 5 0 R 7 0 R] /Count 3 >>")
    writer.obj(
        3,
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 4 0 R >>",
    )
    writer.stream(4, b"", path)
    writer.obj(
        5,
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 6 0 R >>",
    )
    writer.stream(6, b"", b"100 i\n" + path)
    writer.obj(
        7,
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 9 0 R"
        b" /Resources << /ExtGState << /F 8 0 R >> >> >>",
    )
    writer.obj(8, b"<< /Type /ExtGState /FL 100 >>")
    writer.stream(9, b"", b"/F gs\n" + path)
    _finish(writer, classic_table, write, "flatness.pdf")
