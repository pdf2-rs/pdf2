"""Generate the wave-10 rendering fixtures (ISO 32000-2 clauses):

- lab-image.pdf: `/Lab` image colour space with the Table 90 default /Decode
  `[0 100 amin amax bmin bmax]`, an explicit /Decode, and a malformed /Lab
  refused cleanly by the page report;
- tiling-negative.pdf: a legal negative `/XStep`/`/YStep` lattice and a zero
  step still reported as `pattern`;
- odd-dash.pdf: one- and three-entry dash arrays repeated once to even length;
- vertical-w2.pdf: vertical writing with `/DW2` and `/W2` displacements, and a
  hostile W2 range kept compact;
- composite-word-spacing.pdf: word spacing on single-byte code 32 in an
  embedded CMap, but not on 32 inside a two-byte code.
"""


def make_rendering_w10(Writer, classic_table, write, truetype_font):
    _make_lab_image(Writer, classic_table, write)
    _make_tiling_negative(Writer, classic_table, write)
    _make_odd_dash(Writer, classic_table, write)
    _make_vertical_w2(Writer, classic_table, write, truetype_font)
    _make_composite_word_spacing(Writer, classic_table, write, truetype_font)


def _finish(writer, classic_table, write, name):
    classic_table(writer.out, writer.offsets, b"/Root 1 0 R", len(writer.out))
    write(name, bytes(writer.out))


def _make_lab_image(Writer, classic_table, write):
    writer = Writer()
    writer.obj(1, b"<< /Type /Catalog /Pages 2 0 R >>")
    writer.obj(2, b"<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>")
    writer.obj(
        3,
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 5 0 R"
        b" /Resources << /XObject << /Im1 6 0 R /Im2 7 0 R >> >> >>",
    )
    writer.obj(
        4,
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 8 0 R"
        b" /Resources << /XObject << /Bad 9 0 R >> >> >>",
    )
    writer.stream(
        5,
        b"",
        b"q 60 0 0 60 20 20 cm /Im1 Do Q\n"
        b"q 60 0 0 60 110 20 cm /Im2 Do Q\n",
    )
    lab = (
        b"[/Lab << /WhitePoint [0.9642 1 0.8249]"
        b" /Range [-128 127 -128 127] >>]"
    )
    writer.stream(
        6,
        b"/Type /XObject /Subtype /Image /Width 3 /Height 1"
        b" /ColorSpace " + lab + b" /BitsPerComponent 8",
        bytes([255, 128, 128, 0, 128, 128, 128, 128, 128]),
    )
    # /Decode reverses L: sample 255 maps to 0, sample 0 to 100.
    writer.stream(
        7,
        b"/Type /XObject /Subtype /Image /Width 2 /Height 1"
        b" /ColorSpace " + lab + b" /BitsPerComponent 8"
        b" /Decode [100 0 -128 127 -128 127]",
        bytes([255, 128, 128, 0, 128, 128]),
    )
    writer.stream(8, b"", b"q 60 0 0 60 20 20 cm /Bad Do Q\n")
    writer.stream(
        9,
        b"/Type /XObject /Subtype /Image /Width 1 /Height 1"
        b" /ColorSpace [/Lab] /BitsPerComponent 8",
        bytes([128]),
    )
    _finish(writer, classic_table, write, "lab-image.pdf")


def _make_tiling_negative(Writer, classic_table, write):
    writer = Writer()
    writer.obj(1, b"<< /Type /Catalog /Pages 2 0 R >>")
    writer.obj(2, b"<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>")
    writer.obj(
        3,
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 6 0 R"
        b" /Resources << /Pattern << /P 5 0 R >> >> >>",
    )
    writer.obj(
        4,
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 8 0 R"
        b" /Resources << /Pattern << /PZero 7 0 R >> >> >>",
    )
    writer.stream(
        5,
        b"/Type /Pattern /PatternType 1 /PaintType 1 /TilingType 1"
        b" /BBox [0 0 10 10] /XStep -10 /YStep -10",
        b"0 0 0 rg 0 0 5 10 re f",
    )
    writer.stream(
        6,
        b"",
        b"/Pattern cs /P scn 20 20 40 40 re f\n",
    )
    writer.stream(
        7,
        b"/Type /Pattern /PatternType 1 /PaintType 1 /TilingType 1"
        b" /BBox [0 0 10 10] /XStep 0 /YStep 10",
        b"0 0 0 rg 0 0 5 10 re f",
    )
    writer.stream(8, b"", b"/Pattern cs /PZero scn 20 20 40 40 re f\n")
    _finish(writer, classic_table, write, "tiling-negative.pdf")


def _make_odd_dash(Writer, classic_table, write):
    writer = Writer()
    writer.obj(1, b"<< /Type /Catalog /Pages 2 0 R >>")
    writer.obj(2, b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>")
    writer.obj(
        3,
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 4 0 R >>",
    )
    writer.stream(
        4,
        b"",
        b"0 0 0 RG 4 w\n"
        b"[5] 0 d 20 120 m 120 120 l S\n"
        b"[6 2 4] 0 d 20 80 m 120 80 l S\n",
    )
    _finish(writer, classic_table, write, "odd-dash.pdf")


def _make_vertical_w2(Writer, classic_table, write, truetype_font):
    program = truetype_font()
    writer = Writer()
    writer.obj(1, b"<< /Type /Catalog /Pages 2 0 R >>")
    writer.obj(2, b"<< /Type /Pages /Kids [3 0 R 9 0 R] /Count 2 >>")
    writer.obj(
        3,
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 400] /Contents 4 0 R"
        b" /Resources << /Font << /F1 5 0 R >> >> >>",
    )
    content = b"BT /F1 100 Tf 40 360 Td <0001 0002 0001> Tj ET"
    writer.stream(4, b"", content)
    writer.obj(
        5,
        b"<< /Type /Font /Subtype /Type0 /BaseFont /Pdf2Fixture"
        b" /Encoding /Identity-V /DescendantFonts [6 0 R] >>",
    )
    writer.obj(
        6,
        b"<< /Type /Font /Subtype /CIDFontType2 /BaseFont /Pdf2Fixture"
        b" /CIDSystemInfo << /Registry (Adobe) /Ordering (Identity) /Supplement 0 >>"
        b" /FontDescriptor 7 0 R /CIDToGIDMap /Identity /DW 1000"
        b" /W [1 [600 600]] /DW2 [880 -1200] /W2 [2 [-1500 0 0]] >>",
    )
    writer.obj(
        7,
        b"<< /Type /FontDescriptor /FontName /Pdf2Fixture /Flags 4"
        b" /FontBBox [0 -200 600 750] /ItalicAngle 0 /Ascent 800 /Descent -200"
        b" /CapHeight 700 /StemV 80 /MissingWidth 600 /FontFile2 8 0 R >>",
    )
    writer.stream(
        8,
        b"/Length1 %d" % len(program),
        program,
    )
    # Page 2: a hostile W2 range over billions of CIDs must stay compact; the
    # valid rules for CID 2 and the DW2 default still resolve.
    writer.obj(
        9,
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 400] /Contents 10 0 R"
        b" /Resources << /Font << /F1 11 0 R >> >> >>",
    )
    writer.stream(10, b"", content)
    writer.obj(
        11,
        b"<< /Type /Font /Subtype /Type0 /BaseFont /Pdf2Fixture"
        b" /Encoding /Identity-V /DescendantFonts [12 0 R] >>",
    )
    writer.obj(
        12,
        b"<< /Type /Font /Subtype /CIDFontType2 /BaseFont /Pdf2Fixture"
        b" /CIDSystemInfo << /Registry (Adobe) /Ordering (Identity) /Supplement 0 >>"
        b" /FontDescriptor 7 0 R /CIDToGIDMap /Identity /DW 1000"
        b" /W [1 [600 600]] /DW2 [880 -700]"
        b" /W2 [100 4294967294 -900 0 0 2 2 -1400 0 0] >>",
    )
    _finish(writer, classic_table, write, "vertical-w2.pdf")


def _make_composite_word_spacing(Writer, classic_table, write, truetype_font):
    program = truetype_font()
    writer = Writer()
    writer.obj(1, b"<< /Type /Catalog /Pages 2 0 R >>")
    writer.obj(2, b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>")
    writer.obj(
        3,
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 200] /Contents 4 0 R"
        b" /Resources << /Font << /F1 5 0 R >> >> >>",
    )
    content = (
        b"BT /F1 100 Tf 20 Tw 40 160 Td <41 20 42> Tj ET\n"
        b"BT /F1 100 Tf 0 Tw 40 100 Td <41 8120 42> Tj ET\n"
    )
    writer.stream(4, b"", content)
    writer.obj(
        5,
        b"<< /Type /Font /Subtype /Type0 /BaseFont /Pdf2Fixture"
        b" /Encoding 9 0 R /DescendantFonts [6 0 R] >>",
    )
    writer.obj(
        6,
        b"<< /Type /Font /Subtype /CIDFontType2 /BaseFont /Pdf2Fixture"
        b" /CIDSystemInfo << /Registry (Adobe) /Ordering (Identity) /Supplement 0 >>"
        b" /FontDescriptor 7 0 R /CIDToGIDMap /Identity /DW 1000"
        b" /W [1 [300] 2 [500]] >>",
    )
    writer.obj(
        7,
        b"<< /Type /FontDescriptor /FontName /Pdf2Fixture /Flags 4"
        b" /FontBBox [0 -200 600 750] /ItalicAngle 0 /Ascent 800 /Descent -200"
        b" /CapHeight 700 /StemV 80 /MissingWidth 600 /FontFile2 8 0 R >>",
    )
    writer.stream(8, b"/Length1 %d" % len(program), program)
    cmap = (
        b"/CIDInit /ProcSet findresource begin\n12 dict begin\nbegincmap\n"
        b"/CMapName /W10-H def\n"
        b"2 begincodespacerange\n<00> <7F>\n<8000> <FFFF>\nendcodespacerange\n"
        b"4 begincidchar\n<20> 1\n<41> 2\n<42> 1\n<8120> 2\nendcidchar\n"
        b"endcmap\nend\nend\n"
    )
    writer.stream(9, b"", cmap)
    _finish(writer, classic_table, write, "composite-word-spacing.pdf")
