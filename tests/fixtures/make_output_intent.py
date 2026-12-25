"""Generated catalog output-intent colour swatches."""

import struct


# Display P3 v2 micro from saucecontrol/Compact-ICC-Profiles, CC0 1.0:
# https://github.com/saucecontrol/Compact-ICC-Profiles/blob/master/profiles/DisplayP3-v2-micro.icc
DISPLAY_P3 = bytes.fromhex(
    "000001c86c636d73021000006d6e74725247422058595a2007e2000300140009000e001d616373704d53465400000000736177736374726c0000000000000000000000000000f6d6000100000000d32d68616e64b4aadd1f13c8033cf5511445287a98e20000000000000000000000000000000000000000"
    "00000000000000000000000964657363000000f00000005e637072740000010c0000000c7774707400000118000000147258595a0000012c000000146758595a00000140000000146258595a0000015400000014725452430000016800000060675452430000016800000060625452430000016800000060"
    "6465736300000000000000047550330000000000000000000000000074657874000000004343300058595a20000000000000f35100010000000116cc58595a2000000000000083df00003dbfffffffbb58595a200000000000004abf0000b13700000ab958595a2000000000000028380000110a0000c8b9"
    "63757276000000000000002a0000007c00f8019c0275038304c9064e08120a180c620ef411cf14f6186a1c2e204324ac296a2e7e33eb39b33fd646574d3654765c17641d6c8675567e8d882c92369caba78cb2dbbe99cac7d765e477f1f9ffff"
)


def lut8(input_channels, output_channels, grid_values):
    """Build an identity-table, constant-CLUT mft1 lookup."""
    lut = bytearray(b"mft1" + bytes(4) + bytes([input_channels, output_channels, 2, 0]))
    for value in [0x00010000, 0, 0, 0, 0x00010000, 0, 0, 0, 0x00010000]:
        lut += struct.pack(">I", value)
    for _ in range(input_channels):
        lut += bytes(range(256))
    for _ in range(2 ** input_channels):
        lut += bytes(grid_values)
    for _ in range(output_channels):
        lut += bytes(range(256))
    return bytes(lut)


def minimal_cmyk_profile(target_l):
    """Build a deterministic CMYK <-> Lab output profile with both directions."""
    description = b"pdf2 output-intent proof\x00"
    tags = [
        (b"A2B0", lut8(4, 3, [target_l, 128, 128])),
        (b"B2A0", lut8(3, 4, [0, 0, 0, 0])),
        (b"cprt", b"text" + bytes(4) + b"CC0\x00"),
        (b"desc", b"desc" + bytes(4) + struct.pack(">I", len(description)) + description),
        (
            b"wtpt",
            b"XYZ "
            + bytes(4)
            + struct.pack(">III", 0x0000F6D6, 0x00010000, 0x0000D32D),
        ),
    ]
    out = bytearray(128)
    out[8:12] = bytes([2, 0x40, 0, 0])
    out[12:16] = b"prtr"
    out[16:20] = b"CMYK"
    out[20:24] = b"Lab "
    out[36:40] = b"acsp"
    out[68:72] = struct.pack(">I", 0x0000F6D6)
    out[72:76] = struct.pack(">I", 0x00010000)
    out[76:80] = struct.pack(">I", 0x0000D32D)
    out += struct.pack(">I", len(tags))
    offset = 128 + 4 + 12 * len(tags)
    payload = bytearray()
    for signature, data in tags:
        out += signature + struct.pack(">II", offset, len(data))
        payload += data
        padding = (-len(data)) % 4
        payload += bytes(padding)
        offset += len(data) + padding
    out += payload
    out[0:4] = struct.pack(">I", len(out))
    return bytes(out)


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
    cmyk = minimal_cmyk_profile(135)

    def fixture(name, managed, unusable=False):
        writer = Writer()
        if unusable:
            output_intents = b" /OutputIntents [6 0 R]"
        else:
            output_intents = b" /OutputIntents [9 0 R 6 0 R 12 0 R 36 0 R]" if managed else b""
        writer.obj(1, b"<< /Type /Catalog /Pages 2 0 R" + output_intents + b" >>")
        writer.obj(2, b"<< /Type /Pages /Kids [3 0 R 7 0 R 13 0 R 15 0 R 17 0 R 19 0 R 22 0 R 25 0 R 27 0 R 29 0 R 31 0 R 33 0 R 37 0 R 39 0 R] /Count 14 >>")
        writer.obj(3, b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 2 2] /Contents 4 0 R >>")
        writer.stream(4, b"", b"0.5 0.25 0.75 rg 0 0 2 2 re f")
        writer.stream(5, b"/N 3", b"not an ICC profile" if unusable else bytes(rgb_gamma))
        writer.obj(6, b"<< /Type /OutputIntent /S /GTS_PDFA1 /DestOutputProfile 5 0 R >>")
        writer.obj(7, b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 2 2] /Contents 8 0 R /Resources << /ColorSpace << /Cs1 [/ICCBased 5 0 R] >> >> >>")
        writer.stream(8, b"", b"/Cs1 cs 0.5 0.25 0.75 sc 0 0 2 2 re f")
        # A non-PDF/A intent declared first must not beat the PDF/A profile.
        writer.stream(10, b"/N 3", DISPLAY_P3)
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
        writer.stream(35, b"/N 4", cmyk)
        writer.obj(36, b"<< /Type /OutputIntent /S /GTS_PDFA1 /DestOutputProfile 35 0 R >>")
        writer.stream(page(37), b"", b"0.1 0.2 0.3 0.4 k 0 0 2 2 re f")
        writer.stream(page(39, b"/ColorSpace << /Cs1 [/ICCBased 35 0 R] >>"), b"", b"/Cs1 cs 0.1 0.2 0.3 0.4 scn 0 0 2 2 re f")
        classic_table(writer.out, writer.offsets, b"/Root 1 0 R", len(writer.out))
        write(name, bytes(writer.out))

    fixture("output-intent.pdf", True)
    fixture("output-intent-control.pdf", False)
    fixture("output-intent-unusable.pdf", False, True)
