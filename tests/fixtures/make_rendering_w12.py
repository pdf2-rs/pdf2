"""Generate the wave-12 rendering fixtures (ISO 32000-2 clauses):

- colour-operator-space.pdf: direct /Device* and /Pattern names in cs/CS
  (8.6.3, 8.6.8 Table 74) and the initial colour each selected space gets;
- default-device-spaces.pdf: /DefaultGray and /DefaultRGB remap content
  operators, images, shadings and inline images (8.6.5.6);
- stroke-hairline.pdf: a zero line width draws the one-device-pixel thinnest
  line (8.4.3.2);
- type3-base-encoding.pdf: a Type 3 font with a named base encoding selects
  /CharProcs by character name without /Differences (9.6.5).
"""


def make_rendering_w12(Writer, classic_table, write):
    _make_colour_operator_space(Writer, classic_table, write)
    _make_default_device_spaces(Writer, classic_table, write)
    _make_stroke_hairline(Writer, classic_table, write)
    _make_type3_base_encoding(Writer, classic_table, write)


def _finish(writer, classic_table, write, name):
    classic_table(writer.out, writer.offsets, b"/Root 1 0 R", len(writer.out))
    write(name, bytes(writer.out))


def _make_colour_operator_space(Writer, classic_table, write):
    writer = Writer()
    writer.obj(1, b"<< /Type /Catalog /Pages 2 0 R >>")
    writer.obj(2, b"<< /Type /Pages /Kids [3 0 R 5 0 R] /Count 2 >>")
    writer.obj(
        3,
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 160 60] /Contents 4 0 R"
        b" /Resources << /Pattern << /P 6 0 R >> >> >>",
    )
    writer.stream(
        4,
        b"",
        b"1 0 0 rg /DeviceRGB cs 0 0 20 20 re f\n"
        b"/DeviceGray cs 0.25 sc 20 0 20 20 re f\n"
        b"/DeviceCMYK cs 40 0 20 20 re f\n"
        b"/DeviceCMYK cs 1 0 0 0 sc 60 0 20 20 re f\n"
        b"0 0 1 rg /Pattern cs 80 0 20 20 re f\n"
        b"/Pattern cs /P scn 100 0 20 20 re f\n",
    )
    writer.stream(
        6,
        b"/Type /Pattern /PatternType 1 /PaintType 1 /TilingType 1"
        b" /BBox [0 0 10 10] /XStep 10 /YStep 10",
        b"1 0 0 rg 0 0 10 10 re f",
    )
    writer.obj(
        5,
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 80 20] /Contents 7 0 R"
        b" /Resources << /ColorSpace << /Sep 8 0 R /I 9 0 R >> >> >>",
    )
    writer.stream(
        7,
        b"",
        b"0 0 1 rg\n"
        b"/Sep cs 0 0 20 20 re f\n"
        b"/I cs 20 0 20 20 re f\n",
    )
    writer.obj(8, b"[/Separation /Spot /DeviceRGB 10 0 R]")
    writer.obj(9, b"[/Indexed /DeviceRGB 1 <FF000000FF00>]")
    writer.obj(
        10,
        b"<< /FunctionType 2 /Domain [0 1] /Range [0 1 0 1 0 1]"
        b" /C0 [0 0 0] /C1 [0 1 0] /N 1 >>",
    )
    _finish(writer, classic_table, write, "colour-operator-space.pdf")


def _defaults():
    gray = b"[/CalGray << /WhitePoint [0.95047 1 1.08883] /Gamma 1 >>]"
    rgb = (
        b"[/CalRGB << /WhitePoint [0.95047 1 1.08883] /Gamma [1 1 1]"
        b" /Matrix [0.4124564 0.2126729 0.0193339 0.3575761 0.7151522"
        b" 0.1191920 0.1804375 0.0721750 0.9503041] >>]"
    )
    return b" << /DefaultGray " + gray + b" /DefaultRGB " + rgb + b" >>"


def _make_default_device_spaces(Writer, classic_table, write):
    defaults = _defaults()
    writer = Writer()
    writer.obj(1, b"<< /Type /Catalog /Pages 2 0 R >>")
    writer.obj(2, b"<< /Type /Pages /Kids [3 0 R 5 0 R 7 0 R 9 0 R] /Count 4 >>")
    writer.obj(
        3,
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 80 20] /Contents 4 0 R"
        b" /Resources << /ColorSpace" + defaults + b" >> >>",
    )
    writer.stream(
        4,
        b"",
        b"0.5 g 0 0 20 20 re f\n"
        b"0.5 0.5 0.5 rg 20 0 20 20 re f\n"
        b"0.5 0.5 0.5 0.5 k 40 0 20 20 re f\n",
    )
    writer.obj(
        5,
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 20 20] /Contents 6 0 R"
        b" /Resources << /ColorSpace" + defaults + b" /XObject << /Im1 10 0 R >> >> >>",
    )
    writer.stream(6, b"", b"q 20 0 0 20 0 0 cm /Im1 Do Q\n")
    writer.obj(
        7,
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 20 20] /Contents 8 0 R"
        b" /Resources << /ColorSpace" + defaults + b" /Shading << /Sh1 11 0 R >> >> >>",
    )
    writer.stream(8, b"", b"/Sh1 sh\n")
    writer.obj(
        9,
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 20 20] /Contents 12 0 R"
        b" /Resources << /ColorSpace" + defaults + b" >> >>",
    )
    writer.stream(
        10,
        b"/Type /XObject /Subtype /Image /Width 1 /Height 1"
        b" /ColorSpace /DeviceRGB /BitsPerComponent 8",
        bytes([128, 128, 128]),
    )
    writer.obj(
        11,
        b"<< /ShadingType 2 /ColorSpace /DeviceRGB /Coords [0 0 20 0]"
        b" /Function 13 0 R /Extend [true true] >>",
    )
    writer.stream(
        12,
        b"",
        b"q 20 0 0 20 0 0 cm\n"
        b"BI /W 1 /H 1 /BPC 8 /CS /RGB ID " + bytes([128, 128, 128]) + b"\nEI Q\n",
    )
    writer.obj(
        13,
        b"<< /FunctionType 2 /Domain [0 1] /Range [0 1 0 1 0 1]"
        b" /C0 [0.5 0.5 0.5] /C1 [0.5 0.5 0.5] /N 1 >>",
    )
    _finish(writer, classic_table, write, "default-device-spaces.pdf")


def _make_stroke_hairline(Writer, classic_table, write):
    writer = Writer()
    writer.obj(1, b"<< /Type /Catalog /Pages 2 0 R >>")
    writer.obj(2, b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>")
    writer.obj(
        3,
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 30 20] /Contents 4 0 R >>",
    )
    writer.stream(
        4,
        b"",
        b"0 w\n"
        b"2 0.5 m 10 0.5 l S\n"
        b"2 5.5 m 10 5.5 l S\n",
    )
    _finish(writer, classic_table, write, "stroke-hairline.pdf")


def _make_type3_base_encoding(Writer, classic_table, write):
    writer = Writer()
    writer.obj(1, b"<< /Type /Catalog /Pages 2 0 R >>")
    writer.obj(2, b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>")
    writer.obj(
        3,
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 140 80] /Contents 4 0 R"
        b" /Resources << /Font << /F1 5 0 R >> >> >>",
    )
    writer.stream(4, b"", b"BT /F1 100 Tf 10 10 Td (AB) Tj ET\n")
    writer.obj(
        5,
        b"<< /Type /Font /Subtype /Type3 /Name /F1 /FontBBox [0 0 500 500]"
        b" /FontMatrix [0.001 0 0 0.001 0 0]"
        b" /CharProcs << /A 6 0 R /B 7 0 R >>"
        b" /Encoding /WinAnsiEncoding /FirstChar 65 /LastChar 66 /Widths [500 500] >>",
    )
    writer.stream(6, b"", b"500 0 0 0 500 500 d1 1 0 0 rg 0 0 500 500 re f")
    writer.stream(7, b"", b"500 0 0 0 500 500 d1 0 0 1 rg 0 0 500 500 re f")
    _finish(writer, classic_table, write, "type3-base-encoding.pdf")
