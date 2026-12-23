"""Wave-18 rendering, text and filter conformance fixtures.

Four generated pages, each isolating one clause from the wave-18 ledger:

1. `tounicode-invalid.pdf` — a simple font whose `/ToUnicode` value is the
   encoding name `/Identity-H`, not a stream. The value is not a map (9.10.3):
   extraction keeps the encoding's characters (`ABCdef`) instead of refusing
   the page.
2. `mask-imagemask.pdf` — a stream `/Mask` stencil declared `/ImageMask true`
   with no `/ColorSpace` (8.9.6.3). Its top-left sample is 0 (hide), the other
   three are 1 (show), over a 2x2 red image.
3. `pattern-indirect-resources.pdf` — a tiling pattern whose `/Resources` is an
   indirect object; the cell's `/GS1 gs` states `/ca 0.5`, so the blue cell is
   half covered over the white page (8.7.3).
4. `extgstate-font-indirect.pdf` — `/ExtGState /Font [font size]` whose size
   element is an indirect number (8.4.5, Table 58): the text draws at 24 pt.
"""


def _page(writer, content, resources, media=b"[0 0 20 20]"):
    writer.obj(1, b"<< /Type /Catalog /Pages 2 0 R >>")
    writer.obj(2, b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>")
    writer.obj(
        3,
        b"<< /Type /Page /Parent 2 0 R /MediaBox " + media + b" /Contents 4 0 R"
        b" /Resources " + resources + b" >>",
    )
    writer.stream(4, b"", content)


def make_tounicode_invalid(Writer, classic_table, write):
    writer = Writer()
    _page(
        writer,
        b"BT /F1 12 Tf 10 20 Td (ABCdef) Tj ET",
        b"<< /Font << /F1 5 0 R >> >>",
        b"[0 0 200 50]",
    )
    writer.obj(
        5,
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica"
        b" /Encoding /WinAnsiEncoding /ToUnicode /Identity-H >>",
    )
    classic_table(writer.out, writer.offsets, b"/Root 1 0 R", len(writer.out))
    write("tounicode-invalid.pdf", bytes(writer.out))


def make_mask_imagemask(Writer, classic_table, write):
    writer = Writer()
    _page(
        writer,
        b"q 20 0 0 20 0 0 cm /Im1 Do Q",
        b"<< /XObject << /Im1 5 0 R >> >>",
    )
    writer.stream(
        5,
        b"/Type /XObject /Subtype /Image /Width 2 /Height 2 /ColorSpace /DeviceRGB"
        b" /BitsPerComponent 8 /Mask 6 0 R",
        bytes([255, 0, 0] * 4),
    )
    # 2x2, one bit per sample: row 0 = 0 1, row 1 = 1 1 (0 hides, 1 shows).
    writer.stream(
        6,
        b"/Type /XObject /Subtype /Image /Width 2 /Height 2 /ImageMask true"
        b" /BitsPerComponent 1",
        bytes([0b0100_0000, 0b1100_0000]),
    )
    classic_table(writer.out, writer.offsets, b"/Root 1 0 R", len(writer.out))
    write("mask-imagemask.pdf", bytes(writer.out))


def make_pattern_indirect_resources(Writer, classic_table, write):
    writer = Writer()
    _page(
        writer,
        b"/Pattern cs /P1 scn 0 0 20 20 re f",
        b"<< /Pattern << /P1 5 0 R >> >>",
    )
    writer.stream(
        5,
        b"/Type /Pattern /PatternType 1 /PaintType 1 /TilingType 1"
        b" /BBox [0 0 10 10] /XStep 10 /YStep 10 /Resources 6 0 R",
        b"/GS1 gs 0 0 1 rg 0 0 10 10 re f",
    )
    writer.obj(6, b"<< /ExtGState << /GS1 << /ca 0.5 >> >> >>")
    classic_table(writer.out, writer.offsets, b"/Root 1 0 R", len(writer.out))
    write("pattern-indirect-resources.pdf", bytes(writer.out))


def make_extgstate_font_indirect(Writer, classic_table, write):
    writer = Writer()
    _page(
        writer,
        b"/GS1 gs BT 10 20 Td (A) Tj ET",
        b"<< /Font << /F1 5 0 R >> /ExtGState << /GS1 6 0 R >> >>",
        b"[0 0 100 100]",
    )
    writer.obj(
        5,
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica"
        b" /Encoding /WinAnsiEncoding >>",
    )
    writer.obj(6, b"<< /Font [5 0 R 7 0 R] >>")
    writer.obj(7, b"24")
    classic_table(writer.out, writer.offsets, b"/Root 1 0 R", len(writer.out))
    write("extgstate-font-indirect.pdf", bytes(writer.out))


def make_rendering_w18(Writer, classic_table, write):
    make_tounicode_invalid(Writer, classic_table, write)
    make_mask_imagemask(Writer, classic_table, write)
    make_pattern_indirect_resources(Writer, classic_table, write)
    make_extgstate_font_indirect(Writer, classic_table, write)
