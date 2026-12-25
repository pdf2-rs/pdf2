"""Generated catalog output-intent colour swatches."""


def make_output_intent(Writer, classic_table, write, srgb, grey):
    # Replace each RGB TRC tag in place; later tag offsets stay unchanged.
    rgb_gamma = bytearray(srgb)
    for index in range(int.from_bytes(rgb_gamma[128:132], "big")):
        entry = 132 + index * 12
        if bytes(rgb_gamma[entry:entry + 4]) not in (b"rTRC", b"gTRC", b"bTRC"):
            continue
        offset = int.from_bytes(rgb_gamma[entry + 4:entry + 8], "big")
        rgb_gamma[entry + 8:entry + 12] = (16).to_bytes(4, "big")
        rgb_gamma[offset:offset + 16] = (
            b"curv\x00\x00\x00\x00\x00\x00\x00\x01\x01\xcd\x00\x00"
        )
    rgb_linear = bytearray(rgb_gamma)
    for index in range(int.from_bytes(rgb_linear[128:132], "big")):
        entry = 132 + index * 12
        if bytes(rgb_linear[entry:entry + 4]) in (b"rTRC", b"gTRC", b"bTRC"):
            offset = int.from_bytes(rgb_linear[entry + 4:entry + 8], "big")
            rgb_linear[offset + 12:offset + 14] = b"\x01\x00"

    def fixture(name, managed, unusable=False):
        writer = Writer()
        if unusable:
            output_intents = b" /OutputIntents [6 0 R]"
        else:
            output_intents = b" /OutputIntents [9 0 R 6 0 R 12 0 R]" if managed else b""
        writer.obj(1, b"<< /Type /Catalog /Pages 2 0 R" + output_intents + b" >>")
        writer.obj(2, b"<< /Type /Pages /Kids [3 0 R 7 0 R 13 0 R 15 0 R 17 0 R 19 0 R 22 0 R 25 0 R 27 0 R 29 0 R 31 0 R 33 0 R] /Count 12 >>")
        writer.obj(3, b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 2 2] /Contents 4 0 R >>")
        writer.stream(4, b"", b"0.5 0.25 0.75 rg 0 0 2 2 re f")
        writer.stream(5, b"/N 3", b"not an ICC profile" if unusable else bytes(rgb_gamma))
        writer.obj(6, b"<< /Type /OutputIntent /S /GTS_PDFA1 /DestOutputProfile 5 0 R >>")
        writer.obj(7, b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 2 2] /Contents 8 0 R /Resources << /ColorSpace << /Cs1 [/ICCBased 5 0 R] >> >> >>")
        writer.stream(8, b"", b"/Cs1 cs 0.5 0.25 0.75 sc 0 0 2 2 re f")
        # A non-PDF/A intent declared first must not beat the PDF/A profile.
        writer.stream(10, b"/N 3", bytes(rgb_linear))
        writer.obj(9, b"<< /Type /OutputIntent /S /GTS_PDFX /DestOutputProfile 10 0 R >>")
        writer.stream(11, b"/N 1", grey)
        writer.obj(12, b"<< /Type /OutputIntent /S /GTS_PDFA1 /DestOutputProfile 11 0 R >>")

        def page(number, resources=b""):
            resources = b" /Resources << " + resources + b" >>" if resources else b""
            writer.obj(number, b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 2 2] /Contents " + str(number + 1).encode() + b" 0 R" + resources + b" >>")
            return number + 1

        writer.stream(page(13), b"", b"0.5 g 0 0 2 2 re f")
        writer.stream(page(15, b"/ColorSpace << /Cs1 [/ICCBased 11 0 R] >>"), b"", b"/Cs1 cs 0.5 sc 0 0 2 2 re f")
        writer.stream(page(17), b"", b"0.1 0.2 0.3 0.4 k 0 0 2 2 re f")

        def image_page(page_number, image_number, colour_space):
            resources = b"/XObject << /Im1 " + str(image_number).encode() + b" 0 R >>"
            writer.stream(page(page_number, resources), b"", b"q 2 0 0 2 0 0 cm /Im1 Do Q")
            writer.stream(image_number, b"/Type /XObject /Subtype /Image /Width 1 /Height 1 /ColorSpace " + colour_space + b" /BitsPerComponent 8", bytes([128, 64, 191]))

        image_page(19, 21, b"/DeviceRGB")
        image_page(22, 24, b"[/ICCBased 5 0 R]")

        def shading(colour_space):
            return b"/Shading << /Sh1 << /ShadingType 2 /ColorSpace " + colour_space + b" /Coords [0 0 2 0] /Function << /FunctionType 2 /Domain [0 1] /C0 [0.5 0.25 0.75] /C1 [0.5 0.25 0.75] /N 1 >> >> >>"

        writer.stream(page(25, shading(b"/DeviceRGB")), b"", b"/Sh1 sh")
        writer.stream(page(27, shading(b"[/ICCBased 5 0 R]")), b"", b"/Sh1 sh")
        writer.stream(page(29, b"/ColorSpace << /DefaultRGB [/ICCBased 10 0 R] >>"), b"", b"0.5 0.25 0.75 rg 0 0 2 2 re f")
        writer.stream(page(31, b"/ColorSpace << /Cs1 [/ICCBased 10 0 R] >>"), b"", b"/Cs1 cs 0.5 0.25 0.75 sc 0 0 2 2 re f")
        writer.stream(page(33, b"/ColorSpace << /Cs1 /DeviceRGB >>"), b"", b"/Cs1 cs 0.5 0.25 0.75 sc 0 0 2 2 re f")
        classic_table(writer.out, writer.offsets, b"/Root 1 0 R", len(writer.out))
        write(name, bytes(writer.out))

    fixture("output-intent.pdf", True)
    fixture("output-intent-control.pdf", False)
    fixture("output-intent-unusable.pdf", False, True)

    from make_output_intent_proof import make_output_intent_proof
    make_output_intent_proof(Writer, classic_table, srgb)
