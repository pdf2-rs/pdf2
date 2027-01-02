"""Generated ICC rendering-intent proofs: one profile, two AToB tables.

The profile is a deterministic RGB -> XYZ display profile whose AToB0
(Perceptual) and AToB2 (Saturation) tables map every sample to different
constants, so the two intents render different pixels. RelativeColorimetric
and AbsoluteColorimetric have no table of their own and fall back to AToB0
(ICC.1:2022 8.10.2 c)), which is the difference no fallback can fake.
"""

import struct


def lut8_constant(input_channels, output_channels, grid_values):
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


def rgb_profile(a2b0, a2b2):
    """Build a deterministic RGB -> XYZ profile whose AToB0 and AToB2 differ."""
    description = b"pdf2 icc intent proof\x00"
    tags = [
        (b"A2B0", lut8_constant(3, 3, a2b0)),
        (b"A2B2", lut8_constant(3, 3, a2b2)),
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
    out[12:16] = b"mntr"
    out[16:20] = b"RGB "
    out[20:24] = b"XYZ "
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


def make_icc_intent(Writer, classic_table, write):
    """Write the rendering-intent fixture beside the renderer's own tests."""
    # AToB0 maps every sample to a green, AToB2 to a magenta: far enough apart
    # that the two intents cannot render the same pixel by accident.
    profile = rgb_profile([0x33, 0xCC, 0x33], [0xCC, 0x33, 0xCC])
    writer = Writer()
    writer.obj(1, b"<< /Type /Catalog /Pages 2 0 R >>")
    writer.obj(
        2,
        b"<< /Type /Pages /Kids [4 0 R 6 0 R 8 0 R 10 0 R 12 0 R 14 0 R 16 0 R 18 0 R 20 0 R 22 0 R 24 0 R] /Count 11 >>",
    )
    writer.stream(3, b"/N 3", profile)
    contents = [
        # The default intent is Perceptual.
        b"/Cs1 cs 0.5 0.25 0.75 sc 0 0 2 2 re f",
        # `ri` before `cs`.
        b"/Saturation ri /Cs1 cs 0.5 0.25 0.75 sc 0 0 2 2 re f",
        # `ri` after `cs`: the intent is read when the colour is converted.
        b"/Cs1 cs /Saturation ri 0.5 0.25 0.75 sc 0 0 2 2 re f",
        # No AToB1/AToB2 of their own: both fall back to AToB0.
        b"/RelativeColorimetric ri /Cs1 cs 0.5 0.25 0.75 sc 0 0 2 2 re f",
        b"/AbsoluteColorimetric ri /Cs1 cs 0.5 0.25 0.75 sc 0 0 2 2 re f",
        # An unrecognized name is RelativeColorimetric, so AToB0 again.
        b"/Bogus ri /Cs1 cs 0.5 0.25 0.75 sc 0 0 2 2 re f",
        # ExtGState /RI selects the same transform as the operator.
        b"/GS1 gs /Cs1 cs 0.5 0.25 0.75 sc 0 0 2 2 re f",
        # q/Q save and restore the intent: the left half is the inner
        # Perceptual, the right half the restored Saturation.
        b"/Saturation ri q /Perceptual ri /Cs1 cs 0.5 0.25 0.75 sc 0 0 1 2 re f Q /Cs1 cs 0.5 0.25 0.75 sc 1 0 1 2 re f",
        # A non-name operand is malformed and leaves the intent alone.
        b"42 ri /Cs1 cs 0.5 0.25 0.75 sc 0 0 2 2 re f",
        # One selected space, two intents: the transform cache is keyed by
        # intent, so both transforms are built and reused.
        b"/Cs1 cs /Saturation ri 0.5 0.25 0.75 sc 0 0 1 2 re f /Perceptual ri 0.5 0.25 0.75 sc 1 0 1 2 re f",
        # The unmanaged control: the same samples through /DeviceRGB.
        b"0.5 0.25 0.75 rg 0 0 2 2 re f",
    ]
    resources = (
        b"/Resources << /ColorSpace << /Cs1 [/ICCBased 3 0 R] >>"
        b" /ExtGState << /GS1 << /RI /Saturation >> >> >>"
    )
    for index, content in enumerate(contents):
        page = 4 + index * 2
        writer.obj(
            page,
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 2 2] /Contents "
            + str(page + 1).encode()
            + b" 0 R"
            + resources
            + b" >>",
        )
        writer.stream(page + 1, b"", content)
    classic_table(writer.out, writer.offsets, b"/Root 1 0 R", len(writer.out))
    write("icc-intent.pdf", bytes(writer.out))
