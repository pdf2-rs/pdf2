"""Generate the wave-11 rendering fixtures (ISO 32000-2 clauses):

- compat-section.pdf: unknown operators inside `BX` … `EX` are ignored and
  unreported (7.8.2), while the same operator outside is reported;
- default-colour-space.pdf: `sc`/`scn`/`SC` before any `cs`/`CS` use the
  initial DeviceGray space (8.6.8);
- indexed-colour.pdf: an `/Indexed` colour space used with `cs`/`CS` and as a
  shading's `/ColorSpace`, including a rounded real index (8.6.6.3);
- inline-resource-colour.pdf: an inline image whose `/CS` names a colour space
  in the current `/Resources /ColorSpace` dictionary (8.9.7);
"""


def make_rendering_w11(Writer, classic_table, write):
    _make_compat_section(Writer, classic_table, write)
    _make_default_colour_space(Writer, classic_table, write)
    _make_indexed_colour(Writer, classic_table, write)
    _make_inline_resource_colour(Writer, classic_table, write)


def _finish(writer, classic_table, write, name):
    classic_table(writer.out, writer.offsets, b"/Root 1 0 R", len(writer.out))
    write(name, bytes(writer.out))


def _make_compat_section(Writer, classic_table, write):
    writer = Writer()
    writer.obj(1, b"<< /Type /Catalog /Pages 2 0 R >>")
    writer.obj(2, b"<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>")
    writer.obj(
        3,
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 40 40] /Contents 5 0 R >>",
    )
    writer.obj(
        4,
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 40 40] /Contents 6 0 R >>",
    )
    writer.stream(
        5,
        b"",
        b"BX 1 2 Gnarg EX 0 0 1 rg 0 0 20 20 re f\n",
    )
    writer.stream(
        6,
        b"",
        b"1 2 Gnarg 1 0 0 rg 0 0 20 20 re f\n",
    )
    _finish(writer, classic_table, write, "compat-section.pdf")


def _make_default_colour_space(Writer, classic_table, write):
    writer = Writer()
    writer.obj(1, b"<< /Type /Catalog /Pages 2 0 R >>")
    writer.obj(2, b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>")
    writer.obj(
        3,
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 60 60] /Contents 4 0 R >>",
    )
    writer.stream(
        4,
        b"",
        b"0.5 sc 0 0 20 20 re f\n"
        b"0.25 scn 20 0 20 20 re f\n"
        b"0.25 SC 4 w 0 40 m 40 40 l S\n",
    )
    _finish(writer, classic_table, write, "default-colour-space.pdf")


def _make_indexed_colour(Writer, classic_table, write):
    palette = b"[/Indexed /DeviceRGB 2 <FF000000FF000000FF>]"
    writer = Writer()
    writer.obj(1, b"<< /Type /Catalog /Pages 2 0 R >>")
    writer.obj(2, b"<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>")
    writer.obj(
        3,
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 80] /Contents 9 0 R"
        b" /Resources << /ColorSpace << /I1 " + palette + b" >> >> >>",
    )
    writer.stream(
        9,
        b"",
        b"/I1 cs\n"
        b"0 sc 0 0 20 20 re f\n"
        b"1 sc 20 0 20 20 re f\n"
        b"2 sc 40 0 20 20 re f\n"
        b"1.6 sc 60 0 20 20 re f\n"
        b"/I1 CS\n"
        b"1 SC 4 w 0 40 m 80 40 l S\n",
    )
    writer.obj(
        4,
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 60 20] /Contents 8 0 R"
        b" /Resources << /ColorSpace << /I1 " + palette + b" >>"
        b" /Shading << /Sh1 5 0 R >> >> >>",
    )
    writer.obj(
        5,
        b"<< /ShadingType 2 /ColorSpace 6 0 R /Coords [0 0 60 0]"
        b" /Function 7 0 R /Extend [true true] >>",
    )
    writer.obj(6, palette)
    writer.obj(
        7,
        b"<< /FunctionType 2 /Domain [0 1] /Range [0 2]"
        b" /C0 [0] /C1 [2] /N 1 >>",
    )
    writer.stream(8, b"", b"/Sh1 sh\n")
    _finish(writer, classic_table, write, "indexed-colour.pdf")


def _make_inline_resource_colour(Writer, classic_table, write):
    palette = b"[/Indexed /DeviceRGB 1 <FF000000FF00>]"
    writer = Writer()
    writer.obj(1, b"<< /Type /Catalog /Pages 2 0 R >>")
    writer.obj(2, b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>")
    writer.obj(
        3,
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 40 40] /Contents 4 0 R"
        b" /Resources << /ColorSpace << /Pal " + palette + b" >> >> >>",
    )
    content = (
        b"q 20 0 0 20 0 20 cm\n"
        b"BI /W 2 /H 1 /BPC 8 /CS /Pal ID " + bytes([0, 1]) + b"\nEI Q\n"
    )
    writer.stream(4, b"", content)
    _finish(writer, classic_table, write, "inline-resource-colour.pdf")


