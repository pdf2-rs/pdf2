"""Generate rendering-completeness.pdf.

Pages, each with arithmetic expectations in crates/pdf2-render/tests/
rendering_completeness.rs:

1. Luminosity soft mask with `/BC [1]`: the unpainted half of the mask group
   takes the white backdrop and shows, the black half hides.
2. The same mask with `/TR` inverting 0..1, so the halves swap.
3. An `/Alpha` soft mask with `/TR` inverting the group alpha.
4. `sh` with `/BBox [50 50 150 150]`: outside the box stays white even though
   `/Background` is set, because `sh` ignores `/Background` (Table 78 NOTE).
5. A shading pattern with the same `/BBox` and `/Background [1 0 0]`: outside
   the box red, inside the green-to-blue gradient.
6. Control page: text selected with `Tf`.
7. Same text selected through `/ExtGState /Font [font 24]` (Table 58).
8. Axial shading whose sampled function uses 32-bit `/BitsPerSample`.
"""


def make_rendering_completeness(Writer, classic_table, write):
    writer = Writer()
    writer.obj(1, b"<< /Type /Catalog /Pages 2 0 R >>")
    kids = b" ".join(b"%d 0 R" % number for number in range(3, 19, 2))
    writer.obj(2, b"<< /Type /Pages /Kids [" + kids + b"] /Count 8 >>")

    def page(number, content, resources, width=200):
        writer.obj(
            number,
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 %d 200] /Contents %d 0 R "
            b"/Resources << %s >> >>" % (width, number + 1, resources),
        )
        writer.stream(number + 1, b"", content)

    # 1-3: soft-mask /BC and /TR.
    page(
        3,
        b"q /GS1 gs 1 0 1 rg 20 20 160 160 re f Q",
        b"/ExtGState << /GS1 31 0 R >>",
    )
    page(
        5,
        b"q /GS2 gs 1 0 1 rg 20 20 160 160 re f Q",
        b"/ExtGState << /GS2 32 0 R >>",
    )
    page(
        7,
        b"q /GS3 gs 1 0 1 rg 20 20 160 160 re f Q",
        b"/ExtGState << /GS3 33 0 R >>",
    )
    form = b"/Type /XObject /Subtype /Form /BBox [0 0 200 200] /Group << /S /Transparency /CS /DeviceGray >>"
    writer.stream(19, form, b"0 g 0 0 100 200 re f")
    writer.stream(20, form, b"1 g 100 0 100 200 re f")
    writer.obj(
        21,
        b"<< /FunctionType 2 /Domain [0 1] /Range [0 1] /C0 [1] /C1 [0] /N 1 >>",
    )
    writer.obj(
        31,
        b"<< /Type /ExtGState /SMask << /S /Luminosity /G 19 0 R /BC [1] >> >>",
    )
    writer.obj(
        32,
        b"<< /Type /ExtGState /SMask << /S /Luminosity /G 19 0 R /BC [1] /TR 21 0 R >> >>",
    )
    writer.obj(
        33,
        b"<< /Type /ExtGState /SMask << /S /Alpha /G 20 0 R /TR 21 0 R >> >>",
    )

    # 4: sh with /BBox and /Background (the background is ignored by sh).
    page(9, b"/Sh sh", b"/Shading << /Sh 22 0 R >>")
    writer.obj(
        22,
        b"<< /ShadingType 2 /ColorSpace /DeviceRGB /Coords [0 0 200 0] "
        b"/Function 23 0 R /Extend [true true] /BBox [50 50 150 150] "
        b"/Background [0 1 0] >>",
    )
    writer.obj(
        23,
        b"<< /FunctionType 2 /Domain [0 1] /C0 [1 0 0] /C1 [0 0 1] /N 1 >>",
    )

    # 5: shading pattern with /BBox and /Background.
    page(
        11,
        b"/Pattern cs /P1 scn 0 0 200 200 re f",
        b"/Pattern << /P1 24 0 R >>",
    )
    writer.obj(
        24,
        b"<< /Type /Pattern /PatternType 2 /Shading 25 0 R /Matrix [1 0 0 1 0 0] >>",
    )
    writer.obj(
        25,
        b"<< /ShadingType 2 /ColorSpace /DeviceRGB /Coords [0 0 200 0] "
        b"/Function 26 0 R /Extend [true true] /BBox [50 50 150 150] "
        b"/Background [1 0 0] >>",
    )
    writer.obj(
        26,
        b"<< /FunctionType 2 /Domain [0 1] /C0 [0 1 0] /C1 [0 0 1] /N 1 >>",
    )

    # 6-7: Tf control vs /ExtGState /Font.
    page(
        13,
        b"BT /F1 24 Tf 20 150 Td (Completeness) Tj ET",
        b"/Font << /F1 27 0 R >>",
        width=300,
    )
    page(
        15,
        b"q /GSF gs BT 20 150 Td (Completeness) Tj ET Q",
        b"/ExtGState << /GSF 28 0 R >>",
        width=300,
    )
    writer.obj(
        27,
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>",
    )
    writer.obj(28, b"<< /Type /ExtGState /Font [27 0 R 24] >>")

    # 8: sampled shading function at 32 bits per sample.
    page(17, b"/Sh sh", b"/Shading << /Sh 29 0 R >>")
    writer.obj(
        29,
        b"<< /ShadingType 2 /ColorSpace /DeviceRGB /Coords [0 0 200 0] "
        b"/Function 30 0 R /Extend [true true] >>",
    )
    samples = b"\x00" * 12 + b"\xff" * 12
    writer.stream(
        30,
        b"/FunctionType 0 /Domain [0 1] /Range [0 1 0 1 0 1] /Size [2] "
        b"/BitsPerSample 32 /Encode [0 1] /Decode [0 1 0 1 0 1]",
        samples,
    )
    classic_table(writer.out, writer.offsets, b"/Root 1 0 R", len(writer.out))
    write("rendering-completeness.pdf", bytes(writer.out))
