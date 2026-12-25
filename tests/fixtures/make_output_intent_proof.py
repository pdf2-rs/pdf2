"""Renderer-local output-intent proofs, outside the root benchmark corpus."""

import os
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


def make_output_intent_proof(Writer, classic_table, srgb):
    """Write managed and naive PDFs beside the renderer's own tests."""
    directory = os.path.abspath(
        os.path.join(
            os.path.dirname(__file__),
            "..",
            "..",
            "crates",
            "pdf2-render",
            "tests",
            "fixtures",
        )
    )
    os.makedirs(directory, exist_ok=True)
    cmyk = minimal_cmyk_profile(135)

    def fixture(name, managed):
        writer = Writer()
        output_intents = b" /OutputIntents [16 0 R 17 0 R 18 0 R]" if managed else b""
        writer.obj(1, b"<< /Type /Catalog /Pages 2 0 R" + output_intents + b" >>")
        writer.obj(2, b"<< /Type /Pages /Kids [3 0 R 5 0 R 7 0 R 9 0 R 11 0 R] /Count 5 >>")
        writer.obj(3, b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 2 2] /Contents 4 0 R >>")
        writer.stream(4, b"", b"0.5 0.25 0.75 rg 0 0 2 2 re f")
        writer.obj(5, b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 2 2] /Contents 6 0 R /Resources << /ColorSpace << /Cs1 [/ICCBased 13 0 R] >> >> >>")
        writer.stream(6, b"", b"/Cs1 cs 0.5 0.25 0.75 sc 0 0 2 2 re f")
        writer.obj(7, b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 2 2] /Contents 8 0 R /Resources << /ColorSpace << /Cs1 [/ICCBased 14 0 R] >> >> >>")
        writer.stream(8, b"", b"/Cs1 cs 0.5 0.25 0.75 sc 0 0 2 2 re f")
        writer.obj(9, b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 2 2] /Contents 10 0 R >>")
        writer.stream(10, b"", b"0.1 0.2 0.3 0.4 k 0 0 2 2 re f")
        writer.obj(11, b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 2 2] /Contents 12 0 R /Resources << /ColorSpace << /Cs1 [/ICCBased 15 0 R] >> >> >>")
        writer.stream(12, b"", b"/Cs1 cs 0.1 0.2 0.3 0.4 scn 0 0 2 2 re f")
        writer.stream(13, b"/N 3", srgb)
        writer.stream(14, b"/N 3", DISPLAY_P3)
        writer.stream(15, b"/N 4", cmyk)
        writer.obj(16, b"<< /Type /OutputIntent /S /GTS_PDFX /DestOutputProfile 14 0 R >>")
        writer.obj(17, b"<< /Type /OutputIntent /S /GTS_PDFA1 /DestOutputProfile 13 0 R >>")
        writer.obj(18, b"<< /Type /OutputIntent /S /GTS_PDFA1 /DestOutputProfile 15 0 R >>")
        classic_table(writer.out, writer.offsets, b"/Root 1 0 R", len(writer.out))
        with open(os.path.join(directory, name), "wb") as handle:
            handle.write(writer.out)

    fixture("output-intent-proof.pdf", True)
    fixture("output-intent-proof-control.pdf", False)
