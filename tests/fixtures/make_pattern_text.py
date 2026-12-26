"""Generated embedded-font pages for pattern-painted outline text.

The fractional text origins are intentional: edge pixels have partial coverage,
so constant-pattern/solid equality also checks anti-aliasing. All pattern
coordinates are in page user space; moving a text matrix must not move the paint.
"""


def _text(paint, mode=0, string=b"(AB)"):
    rendering_mode = b"" if mode == 0 else b"%d Tr " % mode
    return (
        paint
        + b" BT /F1 100 Tf "
        + rendering_mode
        + b"20.25 100.25 Td "
        + string
        + b" Tj ET\n"
    )


def make_pattern_text(Writer, classic_table, write, truetype_font):
    contents = [
        _text(b"/Pattern cs /PConstant scn"),
        _text(b"0.25 0.5 0.75 rg"),
        _text(b"/Pattern CS /PConstant SCN 2 w", 1, b"(A)"),
        _text(b"0.25 0.5 0.75 RG 2 w", 1, b"(A)"),
        (
            b"/Pattern cs /PGradient scn BT /F1 100 Tf "
            b"1 0 0 1 20.25 100.25 Tm (A) Tj "
            b"1 0 0 1 140.25 100.25 Tm (A) Tj ET\n"
        ),
        _text(b"/Pattern cs /PTile scn"),
        _text(b"/Pattern CS /PGradient SCN 2 w", 1, b"(A)"),
        _text(
            b"/Pattern cs /PGradient scn /Pattern CS /PStroke SCN 2 w",
            2,
            b"(A)",
        ),
        _text(b"/Pattern cs"),
        _text(b"/Pattern CS 2 w", 1, b"(A)"),
        (
            b"0.25 0.25 0.25 rg 0 0 240 240 re f "
            b"/Pattern cs /PBlend scn BT /F1 100 Tf -9.973 Tc "
            b"20.753 100.25 Td (AB) Tj ET\n"
        ),
        (
            b"0.25 0.25 0.25 rg 0 0 240 240 re f "
            b"/Pattern cs /PBlend scn BT /F1 100 Tf 0 Tc "
            b"1 0 0 1 20.753 100.25 Tm (A) Tj "
            b"1 0 0 1 70.78 100.25 Tm (B) Tj ET\n"
        ),
        (
            b"0.25 0.25 0.25 rg 0 0 240 240 re f "
            b"/Pattern cs /PBlend scn BT /F1 100 Tf -110.027 Tc "
            b"70.78 100.25 Td (BA) Tj ET\n"
        ),
        (
            b"0.25 0.25 0.25 rg 0 0 240 240 re f "
            b"/Pattern cs /PBlend scn BT /F1 100 Tf 0 Tc "
            b"1 0 0 1 70.78 100.25 Tm (B) Tj "
            b"1 0 0 1 20.753 100.25 Tm (A) Tj ET\n"
        ),
        (
            b"/Pattern cs /PSparse scn BT /F1 20 Tf 468 Tc "
            b"20.25 20 Td (AB) Tj ET\n"
        ),
        _text(b"/Pattern cs /PCmyk scn", string=b"(A)"),
        _text(b"0.1 0.2 0.3 0.4 k", string=b"(A)"),
    ]
    page_ids = [21 + 2 * index for index in range(len(contents))]
    kids = b" ".join(b"%d 0 R" % number for number in page_ids)

    writer = Writer()
    writer.obj(1, b"<< /Type /Catalog /Pages 2 0 R >>")
    writer.obj(
        2,
        b"<< /Type /Pages /Kids [" + kids + b"] /Count %d >>" % len(contents),
    )
    widths = [0] * (66 - 32 + 1)
    widths[32 - 32] = 300
    widths[65 - 32] = 600
    widths[66 - 32] = 600
    writer.obj(
        3,
        b"<< /Type /Font /Subtype /TrueType /BaseFont /Pdf2Fixture"
        b" /Encoding /WinAnsiEncoding /FirstChar 32 /LastChar 66 /Widths ["
        + b" ".join(b"%d" % width for width in widths)
        + b"] /FontDescriptor 4 0 R >>",
    )
    writer.obj(
        4,
        b"<< /Type /FontDescriptor /FontName /Pdf2Fixture /Flags 32"
        b" /FontBBox [0 -200 600 750] /ItalicAngle 0 /Ascent 800"
        b" /Descent -200 /CapHeight 700 /StemV 80 /MissingWidth 600"
        b" /FontFile2 5 0 R >>",
    )
    program = truetype_font()
    writer.stream(5, b"/Length1 %d" % len(program), program, compress=True)

    writer.obj(
        6,
        b"<< /Type /Pattern /PatternType 2 /Shading 7 0 R"
        b" /Matrix [1 0 0 1 0 0] >>",
    )
    writer.obj(
        7,
        b"<< /ShadingType 2 /ColorSpace /DeviceRGB /Coords [0 0 240 0]"
        b" /Extend [true true] /Function 8 0 R >>",
    )
    writer.obj(
        8,
        b"<< /FunctionType 2 /Domain [0 1] /C0 [0.25 0.5 0.75]"
        b" /C1 [0.25 0.5 0.75] /N 1 >>",
    )
    writer.obj(
        9,
        b"<< /Type /Pattern /PatternType 2 /Shading 10 0 R"
        b" /Matrix [1 0 0 1 0 0] >>",
    )
    writer.obj(
        10,
        b"<< /ShadingType 2 /ColorSpace /DeviceRGB /Coords [0 0 240 0]"
        b" /Extend [true true] /Function 11 0 R >>",
    )
    writer.obj(
        11,
        b"<< /FunctionType 2 /Domain [0 1] /C0 [1 0 0]"
        b" /C1 [0 0 1] /N 1 >>",
    )
    writer.obj(
        12,
        b"<< /Type /Pattern /PatternType 2 /Shading 13 0 R"
        b" /Matrix [1 0 0 1 0 0] >>",
    )
    writer.obj(
        13,
        b"<< /ShadingType 2 /ColorSpace /DeviceRGB /Coords [0 0 240 0]"
        b" /Extend [true true] /Function 14 0 R >>",
    )
    writer.obj(
        14,
        b"<< /FunctionType 2 /Domain [0 1] /C0 [0 1 0]"
        b" /C1 [0 0 1] /N 1 >>",
    )
    writer.stream(
        15,
        b"/Type /Pattern /PatternType 1 /PaintType 1 /TilingType 1"
        b" /BBox [0 0 20 20] /XStep 20 /YStep 20 /Resources << >>",
        b"1 0 0 rg 0 0 10 20 re f 0 0 1 rg 10 0 10 20 re f",
    )
    writer.obj(
        16,
        b"<< /Type /Pattern /PatternType 2 /Shading 17 0 R"
        b" /Matrix [1 0 0 1 0 0] >>",
    )
    writer.obj(
        17,
        b"<< /ShadingType 2 /ColorSpace /DeviceCMYK /Coords [0 0 240 0]"
        b" /Extend [true true] /Function 18 0 R >>",
    )
    writer.obj(
        18,
        b"<< /FunctionType 2 /Domain [0 1]"
        b" /C0 [0.1 0.2 0.3 0.4] /C1 [0.1 0.2 0.3 0.4] /N 1 >>",
    )
    writer.stream(
        19,
        b"/Type /Pattern /PatternType 1 /PaintType 1 /TilingType 2"
        b" /BBox [0 0 20 20] /XStep 20 /YStep 20"
        b" /Resources << /ExtGState << /GS << /BM /ColorDodge >> >> >>",
        b"/GS gs 0.627 0.627 0.627 rg 0 0 20 20 re f",
    )
    writer.stream(
        20,
        b"/Type /Pattern /PatternType 1 /PaintType 1 /TilingType 2"
        b" /BBox [0 0 1 1] /XStep 1 /YStep 1 /Resources << >>",
        b"1 0 0 rg 0 0 1 1 re f",
    )

    resources = (
        b"<< /Font << /F1 3 0 R >> /Pattern << /PConstant 6 0 R"
        b" /PGradient 9 0 R /PStroke 12 0 R /PTile 15 0 R /PCmyk 16 0 R"
        b" /PBlend 19 0 R /PSparse 20 0 R >> >>"
    )
    for index, content in enumerate(contents):
        page = 21 + 2 * index
        media = b"[0 0 600 100]" if index == 14 else b"[0 0 240 240]"
        writer.obj(
            page,
            b"<< /Type /Page /Parent 2 0 R /MediaBox " + media
            + b" /Contents "
            + b"%d 0 R" % (page + 1)
            + b" /Resources "
            + resources
            + b" >>",
        )
        writer.stream(page + 1, b"", content)

    classic_table(writer.out, writer.offsets, b"/Root 1 0 R", len(writer.out))
    write("pattern-text.pdf", bytes(writer.out))
