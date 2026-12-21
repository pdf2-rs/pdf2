"""Generate rotate-270.pdf for the page-rotation regression test.

Called from make_fixtures.py's `__main__`, which passes its `Writer` and
`write` helper.
"""

ROTATE_270_CONTENT = (
    b"q 1 0 0 rg 50 60 100 100 re f Q\n"
    b"q 0 0 1 rg 250 60 100 100 re f Q\n"
)


def make_rotation_270(Writer, write):
    """A `/Rotate 270` page whose box origin is not zero.

    `/MediaBox [50 60 350 160]` turns into a 100x300 raster. A clockwise 270°
    turn is a counterclockwise quarter turn, so user `(x, y)` maps to device
    `(y1 - y, x1 - x)`: the red band at user x 50..150 lands along the bottom
    (device y 200..300) and the blue band at x 250..350 along the top (device
    y 0..100). Mirroring the vertical axis swaps those bands, which is what the
    renderer used to do.
    """
    writer = Writer()
    writer.obj(1, b"<< /Type /Catalog /Pages 2 0 R >>")
    writer.obj(2, b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>")
    writer.obj(
        3,
        b"<< /Type /Page /Parent 2 0 R /MediaBox [50 60 350 160] /Rotate 270"
        b" /Contents 4 0 R >>",
    )
    writer.stream(4, b"", ROTATE_270_CONTENT)
    offsets = writer.offsets
    xref = len(writer.out)
    writer.out += b"xref\n0 %d\n" % (max(offsets) + 1)
    writer.out += b"0000000000 65535 f \n"
    for number in range(1, max(offsets) + 1):
        writer.out += b"%010d 00000 n \n" % offsets[number]
    writer.out += b"trailer\n<< /Size %d /Root 1 0 R >>\n" % (max(offsets) + 1)
    writer.out += b"startxref\n%d\n%%%%EOF\n" % xref
    write("rotate-270.pdf", bytes(writer.out))
