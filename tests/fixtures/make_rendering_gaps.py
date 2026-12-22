"""Generate fixtures for the rendering-completeness additions.

Called from make_fixtures.py's ``__main__`` with the shared Writer, xref and
write helpers so each fixture stays small and reviewable.
"""


def make_rendering_gaps(Writer, classic_table, write):
    _make_oc_ve(Writer, classic_table, write)
    _make_image_matte(Writer, classic_table, write)
    _make_soft_mask_transform(Writer, classic_table, write)
    _make_form_group(Writer, classic_table, write)
    _make_group_blend(Writer, classic_table, write)
    _make_smask_independent(Writer, classic_table, write)
    _make_extgstate_bm_array(Writer, classic_table, write)
    _make_radial_domain(Writer, classic_table, write)
    _make_annotation_missing_state(Writer, classic_table, write)
    _make_annotation_bm_array(Writer, classic_table, write)


def _finish(writer, classic_table, name):
    classic_table(writer.out, writer.offsets, b"/Root 1 0 R", len(writer.out))


def _make_oc_ve(Writer, classic_table, write):
    """Optional-content membership dictionaries with `/VE` and a single OCG."""
    writer = Writer()
    writer.obj(
        1,
        b"<< /Type /Catalog /Pages 2 0 R /OCProperties"
        b" << /OCGs [5 0 R 6 0 R]"
        b" /D << /BaseState /ON /ON [5 0 R] /OFF [6 0 R] >> >> >>",
    )
    writer.obj(2, b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>")
    writer.obj(
        3,
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 240 200] /Contents 4 0 R >>",
    )
    content = (
        b"/P << /OC << /Type /OCMD /VE [/And 5 0 R [/Not 6 0 R]] >> >> BDC\n"
        b"1 0 0 rg 5 80 25 40 re f EMC\n"
        b"/P << /OC << /Type /OCMD /VE [/And 5 0 R 6 0 R] >> >> BDC\n"
        b"1 0 0 rg 38 80 25 40 re f EMC\n"
        b"/P << /OC << /Type /OCMD /VE [/Not 6 0 R] >> >> BDC\n"
        b"1 0 0 rg 71 80 25 40 re f EMC\n"
        b"/P << /OC << /Type /OCMD /OCGs 5 0 R /P /AllOn >> >> BDC\n"
        b"1 0 0 rg 104 80 25 40 re f EMC\n"
        b"/P << /OC << /Type /OCMD /OCGs 6 0 R /P /AllOn >> >> BDC\n"
        b"1 0 0 rg 137 80 25 40 re f EMC\n"
        b"/P << /OC << /Type /OCMD /OCGs [6 0 R] /P /AllOn"
        b" /VE [/Or 5 0 R 6 0 R] >> >> BDC\n"
        b"1 0 0 rg 170 80 25 40 re f EMC\n"
        b"/P << /OC << /Type /OCMD"
        b" /VE [/Or [/And 5 0 R 6 0 R] [/Not 6 0 R]] >> >> BDC\n"
        b"1 0 0 rg 203 80 25 40 re f EMC\n"
    )
    writer.stream(4, b"", content)
    writer.obj(5, b"<< /Type /OCG /Name (On) >>")
    writer.obj(6, b"<< /Type /OCG /Name (Off) >>")
    _finish(writer, classic_table, "oc-ve.pdf")
    write("oc-ve.pdf", bytes(writer.out))


def _make_image_matte(Writer, classic_table, write):
    """An image pre-blended with a black `/Matte` against its `/SMask`."""
    writer = Writer()
    writer.obj(1, b"<< /Type /Catalog /Pages 2 0 R >>")
    writer.obj(2, b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>")
    writer.obj(
        3,
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 4 0 R"
        b" /Resources << /XObject << /Im 5 0 R >> >> >>",
    )
    writer.stream(4, b"", b"q 200 0 0 200 0 0 cm /Im Do Q")
    # Original red (1, 0, 0), matte black, alpha 128/255:
    # c' = m + a(c - m) = (128/255, 0, 0), byte 128.
    colour = b"/Type /XObject /Subtype /Image /Width 8 /Height 8"
    colour += b" /ColorSpace /DeviceRGB /BitsPerComponent 8 /SMask 6 0 R"
    writer.stream(5, colour, bytes([128, 0, 0] * 64))
    mask = b"/Type /XObject /Subtype /Image /Width 8 /Height 8"
    mask += b" /ColorSpace /DeviceGray /BitsPerComponent 8 /Matte [0 0 0]"
    writer.stream(6, mask, bytes([128] * 64))
    _finish(writer, classic_table, "image-matte.pdf")
    write("image-matte.pdf", bytes(writer.out))


def _make_soft_mask_transform(Writer, classic_table, write):
    """A luminosity soft-mask group with a `/Matrix` and `/BBox`."""
    writer = Writer()
    writer.obj(1, b"<< /Type /Catalog /Pages 2 0 R >>")
    writer.obj(2, b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>")
    writer.obj(
        3,
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 200] /Contents 4 0 R"
        b" /Resources << /ExtGState << /GS 5 0 R >> /XObject << /G 6 0 R >> >> >>",
    )
    writer.stream(
        4,
        b"",
        b"0 1 0 rg 0 0 300 200 re f\n"
        b"q /GS gs 1 0 0 rg 0 0 300 200 re f Q\n",
    )
    writer.obj(5, b"<< /Type /ExtGState /SMask << /S /Luminosity /G 6 0 R >> >>")
    writer.stream(
        6,
        b"/Type /XObject /Subtype /Form /BBox [0 0 100 100]"
        b" /Matrix [1 0 0 1 50 0] /Group << /S /Transparency /CS /DeviceGray >>",
        b"1 g 0 0 150 100 re f",
    )
    _finish(writer, classic_table, "soft-mask-transform.pdf")
    write("soft-mask-transform.pdf", bytes(writer.out))


def _make_form_group(Writer, classic_table, write):
    """Isolated and non-isolated Form XObject transparency groups."""
    writer = Writer()
    writer.obj(1, b"<< /Type /Catalog /Pages 2 0 R >>")
    writer.obj(2, b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>")
    writer.obj(
        3,
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 4 0 R"
        b" /Resources << /ExtGState << /GS 5 0 R >>"
        b" /XObject << /Iso 6 0 R /NonIso 7 0 R >> >> >>",
    )
    writer.stream(
        4,
        b"",
        b"1 0 0 rg 0 0 200 200 re f\n"
        b"q 1 0 0 1 20 20 cm /Iso Do Q\n"
        b"q 1 0 0 1 100 20 cm /NonIso Do Q\n",
    )
    writer.obj(5, b"<< /Type /ExtGState /BM /Multiply >>")
    iso = (
        b"/Type /XObject /Subtype /Form /BBox [0 0 60 60]"
        b" /Group << /S /Transparency /I true /CS /DeviceRGB >>"
        b" /Resources << /ExtGState << /GS 5 0 R >> >>"
    )
    non = (
        b"/Type /XObject /Subtype /Form /BBox [0 0 60 60]"
        b" /Group << /S /Transparency /I false /CS /DeviceRGB >>"
        b" /Resources << /ExtGState << /GS 5 0 R >> >>"
    )
    content = b"q /GS gs 0 0 1 rg 0 0 60 60 re f Q"
    writer.stream(6, iso, content)
    writer.stream(7, non, content)
    _finish(writer, classic_table, "form-group.pdf")
    write("form-group.pdf", bytes(writer.out))


def _make_group_blend(Writer, classic_table, write):
    """A blend mode painted into a transparent group backdrop (11.3.3)."""
    writer = Writer()
    writer.obj(1, b"<< /Type /Catalog /Pages 2 0 R >>")
    writer.obj(2, b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>")
    writer.obj(
        3,
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 4 0 R"
        b" /Resources << /ExtGState << /GS 5 0 R >> >> >>",
    )
    writer.stream(
        4,
        b"",
        b"1 1 1 rg 0 0 200 200 re f\n"
        b"q 1 0 0 1 20 20 cm\n"
        b"/P << /Group << /Type /Transparency /I true >> >> BDC\n"
        b"/GS gs 0 0 1 rg 0 0 60 60 re f EMC\n"
        b"Q\n",
    )
    writer.obj(5, b"<< /Type /ExtGState /BM /Multiply >>")
    _finish(writer, classic_table, "group-blend.pdf")
    write("group-blend.pdf", bytes(writer.out))


def _make_smask_independent(Writer, classic_table, write):
    """An 8x8 image with a 2x2 `/SMask` mapped across the unit square."""
    writer = Writer()
    writer.obj(1, b"<< /Type /Catalog /Pages 2 0 R >>")
    writer.obj(2, b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>")
    writer.obj(
        3,
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 4 0 R"
        b" /Resources << /XObject << /Im 5 0 R >> >> >>",
    )
    writer.stream(4, b"", b"q 200 0 0 200 0 0 cm /Im Do Q")
    colour = b"/Type /XObject /Subtype /Image /Width 8 /Height 8"
    colour += b" /ColorSpace /DeviceRGB /BitsPerComponent 8 /SMask 6 0 R"
    writer.stream(5, colour, bytes([255, 0, 0] * 64))
    mask = b"/Type /XObject /Subtype /Image /Width 2 /Height 2"
    mask += b" /ColorSpace /DeviceGray /BitsPerComponent 8"
    writer.stream(6, mask, bytes([255, 0, 255, 0]))
    _finish(writer, classic_table, "smask-independent.pdf")
    write("smask-independent.pdf", bytes(writer.out))


def _make_extgstate_bm_array(Writer, classic_table, write):
    """`/BM` array uses the first blend mode it recognizes (11.6.3)."""
    writer = Writer()
    writer.obj(1, b"<< /Type /Catalog /Pages 2 0 R >>")
    writer.obj(2, b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>")
    writer.obj(
        3,
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 4 0 R"
        b" /Resources << /ExtGState << /GS 5 0 R >> >> >>",
    )
    writer.stream(
        4,
        b"",
        b"1 0 0 rg 0 0 200 200 re f\n"
        b"q /GS gs 0 0 1 rg 50 50 100 100 re f Q\n",
    )
    writer.obj(5, b"<< /Type /ExtGState /BM [/Bogus /Multiply] >>")
    _finish(writer, classic_table, "extgstate-bm-array.pdf")
    write("extgstate-bm-array.pdf", bytes(writer.out))


def _make_radial_domain(Writer, classic_table, write):
    """A radial shading with `/Domain [0 0.5]` and an off-centre axis."""
    writer = Writer()
    writer.obj(1, b"<< /Type /Catalog /Pages 2 0 R >>")
    writer.obj(2, b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>")
    writer.obj(
        3,
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 4 0 R"
        b" /Resources << /Shading << /Sh 5 0 R >> >> >>",
    )
    writer.stream(4, b"", b"q /Sh sh Q")
    writer.obj(
        5,
        b"<< /ShadingType 3 /ColorSpace /DeviceRGB"
        b" /Coords [50.5 99.5 0 50.5 99.5 100] /Domain [0 0.5]"
        b" /Function 6 0 R /Extend [true true] >>",
    )
    writer.obj(
        6,
        b"<< /FunctionType 2 /Domain [0 1] /C0 [1 0 0] /C1 [0 0 1] /N 1 >>",
    )
    _finish(writer, classic_table, "radial-domain.pdf")
    write("radial-domain.pdf", bytes(writer.out))


def _make_annotation_missing_state(Writer, classic_table, write):
    """An annotation `/AS` naming an absent appearance state draws nothing."""
    writer = Writer()
    writer.obj(1, b"<< /Type /Catalog /Pages 2 0 R >>")
    writer.obj(2, b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>")
    writer.obj(
        3,
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 4 0 R"
        b" /Annots [7 0 R 8 0 R 9 0 R] >>",
    )
    writer.stream(4, b"", b"")
    writer.stream(
        5,
        b"/Type /XObject /Subtype /Form /BBox [0 0 40 40] /Resources << >>",
        b"0 1 0 rg 0 0 40 40 re f",
    )
    writer.stream(
        6,
        b"/Type /XObject /Subtype /Form /BBox [0 0 40 40] /Resources << >>",
        b"1 0 0 rg 0 0 40 40 re f",
    )
    states = b"/AP << /N << /On 5 0 R /Off 6 0 R >> >>"
    writer.obj(
        7,
        b"<< /Type /Annot /Subtype /Square /Rect [20 20 60 60] /AS /Missing "
        + states
        + b" >>",
    )
    writer.obj(
        8,
        b"<< /Type /Annot /Subtype /Square /Rect [80 20 120 60] /AS /On "
        + states
        + b" >>",
    )
    writer.obj(
        9,
        b"<< /Type /Annot /Subtype /Square /Rect [140 20 180 60] /AS /Off "
        + states
        + b" >>",
    )
    _finish(writer, classic_table, "annotation-missing-state.pdf")
    write("annotation-missing-state.pdf", bytes(writer.out))


def _make_annotation_bm_array(Writer, classic_table, write):
    """An annotation `/BM` array uses its first recognized blend mode (11.6.3)."""
    writer = Writer()
    writer.obj(1, b"<< /Type /Catalog /Pages 2 0 R >>")
    writer.obj(2, b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>")
    writer.obj(
        3,
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 4 0 R"
        b" /Annots [6 0 R] >>",
    )
    writer.stream(4, b"", b"1 1 0 rg 0 0 200 200 re f")
    writer.stream(
        5,
        b"/Type /XObject /Subtype /Form /BBox [0 0 100 50] /Resources << >>",
        b"0 1 1 rg 0 0 100 50 re f",
    )
    writer.obj(
        6,
        b"<< /Type /Annot /Subtype /Square /Rect [50 75 150 125]"
        b" /BM [/Bogus /Multiply] /AP << /N 5 0 R >> >>",
    )
    _finish(writer, classic_table, "annotation-bm-array.pdf")
    write("annotation-bm-array.pdf", bytes(writer.out))
