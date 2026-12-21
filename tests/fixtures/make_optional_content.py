"""Generate optional-content.pdf for the optional content tests.

Called from make_fixtures.py's `__main__`, which passes its `Writer` and
`write` helper so this file stays within the 500-line source limit.
"""


def make_optional_content(Writer, write):
    """Optional content: named properties, a direct OCG and Form XObjects.

    Two groups: `Visible Layer` is `/ON` and `Hidden Layer` is `/OFF` in the
    default configuration. The page paints a red square in the visible group
    through a named `/Properties` entry holding a property list, a blue square
    in the hidden group through a named `/Properties` entry naming the OCG
    directly, and green/yellow Form XObjects whose streams carry `/OC`.
    """
    writer = Writer()
    writer.obj(
        1,
        b"<< /Type /Catalog /Pages 2 0 R /OCProperties"
        b" << /OCGs [5 0 R 6 0 R]"
        b" /D << /BaseState /ON /ON [5 0 R] /OFF [6 0 R]"
        b" /Order [5 0 R 6 0 R] /RBGroups [] >> >> >>",
    )
    writer.obj(2, b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>")
    writer.obj(
        3,
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 4 0 R"
        b" /Resources <<"
        b" /Properties << /Visible 7 0 R /Hidden 6 0 R >>"
        b" /XObject << /VisibleForm 8 0 R /HiddenForm 9 0 R >> >> >>",
    )
    writer.stream(
        4,
        b"",
        b"/Layer /Visible BDC\n"
        b"1 0 0 rg q 1 0 0 1 20 20 cm 0 0 60 60 re f Q EMC\n"
        b"/Layer /Hidden BDC\n"
        b"0 0 1 rg q 1 0 0 1 100 20 cm 0 0 60 60 re f Q EMC\n"
        b"q 1 0 0 1 20 110 cm /VisibleForm Do Q\n"
        b"q 1 0 0 1 100 110 cm /HiddenForm Do Q\n",
    )
    writer.obj(
        5,
        b"<< /Type /OCG /Name (Visible Layer) /Intent /View >>",
    )
    writer.obj(
        6,
        b"<< /Type /OCG /Name (Hidden Layer) /Intent [/View /Design] >>",
    )
    writer.obj(7, b"<< /OC 5 0 R >>")
    writer.stream(
        8,
        b"/Type /XObject /Subtype /Form /BBox [0 0 60 60] /OC 5 0 R /Resources << >>",
        b"0 1 0 rg 0 0 60 60 re f",
    )
    writer.stream(
        9,
        b"/Type /XObject /Subtype /Form /BBox [0 0 60 60] /OC 6 0 R /Resources << >>",
        b"1 1 0 rg 0 0 60 60 re f",
    )
    offsets = writer.offsets
    xref = len(writer.out)
    writer.out += b"xref\n0 %d\n" % (max(offsets) + 1)
    writer.out += b"0000000000 65535 f \n"
    for number in range(1, max(offsets) + 1):
        writer.out += b"%010d 00000 n \n" % offsets[number]
    writer.out += b"trailer\n<< /Size %d /Root 1 0 R >>\n" % (max(offsets) + 1)
    writer.out += b"startxref\n%d\n%%%%EOF\n" % xref
    write("optional-content.pdf", bytes(writer.out))
