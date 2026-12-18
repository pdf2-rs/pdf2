"""Fixture for an array `/Mask` on a `/DCTDecode` image."""

import base64


def make_dct_colour_key(Writer, CMYK_JPEG, classic_table, write):
    """A CMYK JPEG whose cyan quadrant is masked by a colour key."""
    writer = Writer()
    writer.obj(1, b"<< /Type /Catalog /Pages 2 0 R >>")
    writer.obj(2, b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>")
    writer.obj(
        3,
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 32 32] /Contents 4 0 R "
        b"/Resources << /XObject << /Im1 5 0 R >> >> >>",
    )
    writer.stream(4, b"", b"q 32 0 0 32 0 0 cm /Im1 Do Q")
    writer.stream(
        5,
        b"/Type /XObject /Subtype /Image /Width 16 /Height 16"
        b" /ColorSpace /DeviceCMYK /BitsPerComponent 8"
        b" /Mask [245 255 0 10 0 10 0 10] /Filter /DCTDecode",
        base64.b64decode(CMYK_JPEG),
    )
    classic_table(writer.out, writer.offsets, b"/Root 1 0 R", len(writer.out))
    write("dct-colour-key.pdf", bytes(writer.out))
