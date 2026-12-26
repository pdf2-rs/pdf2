"""Generated reader-side default-annotation appearance coverage.

Called from make_fixtures.py with its shared Writer, xref and write helpers.
The five pages isolate shapes, paths, markup, icons/exclusions, and colour or
indirect reads. Most annotations omit `/AP`; objects 18 and 53/54 are explicit
appearances proving precedence and `/AS`-miss behavior. Objects 50/51 carry
unusable `/N` entries that exercise default synthesis; object 55 combines an
explicit empty `/N` state dictionary with an `/AS` miss to suppress synthesis.
"""


def _annot(subtype, rect, extra=b""):
    return (
        b"<< /Type /Annot /Subtype /"
        + subtype
        + b" /Rect ["
        + rect
        + b"] "
        + extra
        + b">>"
    )


def _page(writer, number, annotations):
    refs = b" ".join(b"%d 0 R" % number for number in annotations)
    writer.obj(
        number,
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 200] /Contents "
        + b"%d 0 R" % (number + 1)
        + b" /Annots ["
        + refs
        + b"] >>",
    )
    writer.stream(number + 1, b"", b"")


def make_annotation_defaults(Writer, classic_table, write):
    writer = Writer()
    writer.obj(1, b"<< /Type /Catalog /Pages 2 0 R >>")
    writer.obj(
        2,
        b"<< /Type /Pages /Kids [3 0 R 5 0 R 7 0 R 9 0 R 41 0 R] /Count 5 >>",
    )
    _page(writer, 3, [11, 12, 13, 14, 15, 16, 17, 19, 20])
    _page(writer, 5, [21, 22, 23, 24])
    _page(writer, 7, [25, 26, 27, 28, 29])
    _page(writer, 9, list(range(30, 41)))
    _page(writer, 41, [43, 44, 45, 46, 50, 51, 53, 55])

    # Shapes: ellipse geometry, solid/beveled/inset interior fills, BS and
    # legacy Border dashes, rounded corners, zero-width fill and explicit AP.
    writer.obj(11, _annot(b"Circle", b"10 120 60 170", b"/C [1 0 0] "))
    for number, x, style in [(12, 70, b"S"), (13, 130, b"B"), (14, 190, b"I")]:
        writer.obj(
            number,
            _annot(
                b"Square",
                b"%d 120 %d 170" % (x, x + 50),
                b"/C [1 0 0] /IC [0 0 1] /BS << /W 4 /S /" + style + b" >> ",
            ),
        )
    writer.obj(
        15,
        _annot(
            b"Square",
            b"250 120 290 170",
            b"/C [1 0 0] /BS << /W 2 /S /D /D [4 3] >> ",
        ),
    )
    writer.obj(
        16,
        _annot(
            b"Line",
            b"10 20 110 70",
            b"/L [20 45 100 45] /C [0 0 0] /Border [0 0 2 [6 4]] ",
        ),
    )
    writer.obj(
        17,
        _annot(
            b"Circle",
            b"130 20 180 70",
            b"/C [1 0 0] /AP << /N 18 0 R >> ",
        ),
    )
    writer.stream(
        18,
        b"/Type /XObject /Subtype /Form /BBox [0 0 50 50]",
        b"0 0 1 rg 0 0 50 50 re f",
    )
    writer.obj(
        19,
        _annot(
            b"Square",
            b"200 20 280 70",
            b"/C [1 0 0] /IC [0 0 1] /Border [10 8 2 [5 4]] ",
        ),
    )
    writer.obj(
        20,
        _annot(
            b"Square",
            b"70 80 120 110",
            b"/C [1 0 0] /IC [0 1 0] /Border [0 0 0] ",
        ),
    )

    # Paths: closed filled polygon, standard and writer-spelled open polylines,
    # and a multi-stroke ink path. All geometry is in page user space.
    writer.obj(
        21,
        _annot(
            b"Polygon",
            b"10 120 100 190",
            b"/Vertices [20 130 90 130 90 180 20 180] /C [1 0 0] "
            b"/IC [0 0 1] /BS << /W 2 /S /D /D [5 3] >> ",
        ),
    )
    writer.obj(
        22,
        _annot(
            b"PolyLine",
            b"110 120 290 190",
            b"/Vertices [120 130 280 130 280 180] /C [0 0.5 0] "
            b"/BS << /W 3 /S /S >> ",
        ),
    )
    writer.obj(
        23,
        _annot(
            b"Polyline",
            b"110 20 290 100",
            b"/Vertices [120 30 280 30 280 90] /C [0 0 1] "
            b"/BS << /W 3 /S /S >> ",
        ),
    )
    writer.obj(
        24,
        _annot(
            b"Ink",
            b"10 10 100 110",
            b"/InkList [[20 20 90 20] [20 20 20 90]] /C [0 0 1] "
            b"/BS << /W 2 /S /D /D [4 2] >> ",
        ),
    )

    # Markup: three highlight quads, Rect-default underline/strikeout/squiggly,
    # and an underline with two explicit quads.
    writer.obj(
        25,
        _annot(
            b"Highlight",
            b"10 120 290 180",
            b"/C [1 0 0] /QuadPoints [20 170 80 170 20 130 80 130 "
            b"110 170 170 170 110 130 170 130 "
            b"200 170 280 170 200 130 280 130] ",
        ),
    )
    writer.obj(26, _annot(b"Underline", b"10 80 90 110", b"/C [0 0 1] "))
    writer.obj(27, _annot(b"StrikeOut", b"110 80 190 110", b"/C [0 0.5 0] "))
    writer.obj(28, _annot(b"Squiggly", b"200 80 290 110", b"/C [1 0 0] "))
    writer.obj(
        29,
        _annot(
            b"Underline",
            b"10 20 290 60",
            b"/C [0 0 0] /QuadPoints [20 50 80 50 20 30 80 30 "
            b"120 50 180 50 120 30 180 30] ",
        ),
    )

    # Icons paint; Link/Widget/FreeText/Stamp/Redact/Popup and hidden/NoView
    # defaults remain completely unpainted even with tempting colour entries.
    writer.obj(30, _annot(b"Text", b"10 130 50 170", b"/C [1 0.8 0] "))
    writer.obj(31, _annot(b"FileAttachment", b"60 130 100 170", b"/C [1 0 0] "))
    writer.obj(32, _annot(b"Caret", b"110 130 150 170", b"/C [0 0 1] "))
    for number, subtype, rect in [
        (33, b"Link", b"170 130 210 170"),
        (34, b"Widget", b"220 130 260 170"),
        (35, b"FreeText", b"270 130 290 170"),
        (36, b"Stamp", b"10 70 50 110"),
        (37, b"Redact", b"60 70 100 110"),
        (38, b"Popup", b"110 70 150 110"),
    ]:
        writer.obj(number, _annot(subtype, rect, b"/C [1 0 0] /IC [1 0 0] "))
    writer.obj(39, _annot(b"Text", b"170 70 210 110", b"/C [1 0 0] /F 2 "))
    writer.obj(40, _annot(b"Circle", b"220 70 260 110", b"/C [1 0 0] /F 32 "))

    # Default black, DeviceGray and DeviceCMYK, plus indirect path geometry,
    # colour and border style arrays through the same bounded readers.
    writer.obj(43, _annot(b"Circle", b"10 120 60 170"))
    writer.obj(
        44,
        _annot(b"Square", b"70 120 120 170", b"/C [0.5] /Border [0 0 2] "),
    )
    writer.obj(
        45,
        _annot(
            b"Square",
            b"130 120 180 170",
            b"/C [0 0 0 1] /IC [0 1 1 0] /Border [0 0 0] ",
        ),
    )
    writer.obj(
        46,
        _annot(
            b"Polygon",
            b"190 120 290 170",
            b"/Vertices 47 0 R /C 48 0 R /IC 48 0 R /BS 49 0 R ",
        ),
    )
    writer.obj(47, b"[200 130 280 130 280 160 200 160]")
    writer.obj(48, b"[0 0 1]")
    writer.obj(49, b"<< /W 2 /S /S >>")
    writer.obj(
        50,
        _annot(b"Circle", b"10 20 60 70", b"/C [1 0 0] /AP << >> "),
    )
    writer.obj(
        51,
        _annot(
            b"Square",
            b"70 20 120 70",
            b"/C [1 0 0] /IC [0 0 1] /Border [0 0 0] /AP << /N 52 0 R >> ",
        ),
    )
    writer.obj(52, b"null")
    writer.obj(
        53,
        _annot(
            b"Text",
            b"130 20 170 70",
            b"/C [1 0 0] /AP << /N << /On 54 0 R >> >> /AS /Off ",
        ),
    )
    writer.stream(
        54,
        b"/Type /XObject /Subtype /Form /BBox [0 0 40 50]",
        b"0 0 1 rg 0 0 40 50 re f",
    )
    writer.obj(
        55,
        _annot(
            b"Square",
            b"180 20 230 70",
            b"/C [1 0 0] /IC [0 0 1] /Border [0 0 0] /AP << /N << >> >> /AS /Off ",
        ),
    )

    classic_table(writer.out, writer.offsets, b"/Root 1 0 R", len(writer.out))
    write("annotation-defaults.pdf", bytes(writer.out))
