"""Wave-17 fixtures: text extraction through Form XObjects and indirect
ExtGState parameters, DCT-image `/Matte` un-blending, and a terminal CCITT
fax stage behind an ASCIIHex filter."""

import base64

# An 8x8 solid (128, 0, 0) JPEG: the source red un-blended against /Matte black.
MATTE_JPEG = base64.b64decode(
    "/9j/4AAQSkZJRgABAQAAAQABAAD/2wBDAAEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQH/2wBDAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQH/wAARCAAIAAgDAREAAhEBAxEB/8QAHwAAAQUBAQEBAQEAAAAAAAAAAAECAwQFBgcICQoL/8QAtRAAAgEDAwIEAwUFBAQAAAF9AQIDAAQRBRIhMUEGE1FhByJxFDKBkaEII0KxwRVS0fAkM2JyggkKFhcYGRolJicoKSo0NTY3ODk6Q0RFRkdISUpTVFVWV1hZWmNkZWZnaGlqc3R1dnd4eXqDhIWGh4iJipKTlJWWl5iZmqKjpKWmp6ipqrKztLW2t7i5usLDxMXGx8jJytLT1NXW19jZ2uHi4+Tl5ufo6erx8vP09fb3+Pn6/8QAHwEAAwEBAQEBAQEBAQAAAAAAAAECAwQFBgcICQoL/8QAtREAAgECBAQDBAcFBAQAAQJ3AAECAxEEBSExBhJBUQdhcRMiMoEIFEKRobHBCSMzUvAVYnLRChYkNOEl8RcYGRomJygpKjU2Nzg5OkNERUZHSElKU1RVVldYWVpjZGVmZ2hpanN0dXZ3eHl6goOEhYaHiImKkpOUlZaXmJmaoqOkpaanqKmqsrO0tba3uLm6wsPExcbHyMnK0tPU1dbX2Nna4uPk5ebn6Onq8vP09fb3+Pn6/9oADAMBAAIRAxEAPwD+S+v5PP8AoAP/2Q=="
)

# Eight rows of an 8-column all-white G3 1-D image: white run 8 is `10011`.
FAX_HEX = b"9CE739CE73>"

# An 8x8 solid (128, 64, 0, 0) CMYK JPEG (Adobe APP14 transform 2), written
# by ImageMagick 7 with `-colorspace CMYK -quality 95`. The YCCK transform and
# the /Matte un-blending must land on the expected light cyan.
YCCK_MATTE_JPEG = base64.b64decode(
    b"/9j/7gAOQWRvYmUAZAAAAAAC/9sAQwACAQEBAQECAQEBAgICAgIEAwICAgIFBAQDBAYFBgYGBQYG"
    b"BgcJCAYHCQcGBggLCAkKCgoKCgYICwwLCgwJCgoK/9sAQwECAgICAgIFAwMFCgcGBwoKCgoKCgoK"
    b"CgoKCgoKCgoKCgoKCgoKCgoKCgoKCgoKCgoKCgoKCgoKCgoKCgoKCgoK/8AAFAgACAAIBAERAAIR"
    b"AQMRAQQRAP/EABUAAQEAAAAAAAAAAAAAAAAAAAgJ/8QAFBABAAAAAAAAAAAAAAAAAAAAAP/EABQB"
    b"AQAAAAAAAAAAAAAAAAAAAAj/xAAUEQEAAAAAAAAAAAAAAAAAAAAA/9oADgQBAAIRAxEEAAA/ABeK"
    b"ZKL+P//Z"
)


def make_rendering_w17(Writer, classic_table, write):
    _form_text(Writer, classic_table, write)
    _extgstate_indirect(Writer, classic_table, write)
    _dct_matte(Writer, classic_table, write)
    _ycck_matte(Writer, classic_table, write)
    _fax_chain(Writer, classic_table, write)


def _finish(writer, classic_table, write, name):
    classic_table(writer.out, writer.offsets, b"/Root 1 0 R", len(writer.out))
    write(name, bytes(writer.out))


def _form_text(Writer, classic_table, write):
    """Text in a Form XObject with its own /Matrix and /Resources, nested."""
    writer = Writer()
    writer.obj(1, b"<< /Type /Catalog /Pages 2 0 R >>")
    writer.obj(2, b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>")
    writer.obj(
        3,
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 4 0 R"
        b" /Resources << /Font << /F1 5 0 R >> /XObject << /Outer 6 0 R"
        b" /Inner 7 0 R >> >> >>",
    )
    writer.stream(4, b"", b"BT /F1 12 Tf 10 180 Td (Top) Tj ET /Outer Do")
    writer.obj(5, b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>")
    outer = (
        b"/Type /XObject /Subtype /Form /BBox [0 0 200 200]"
        b" /Matrix [1 0 0 1 0 -20] /Resources << /Font << /F2 8 0 R >>"
        b" /XObject << /Inner 7 0 R >> >>"
    )
    writer.stream(
        6,
        outer,
        b"BT /F2 12 Tf 10 180 Td (Outer) Tj ET /Inner Do",
    )
    writer.obj(8, b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>")
    writer.stream(
        7,
        b"/Type /XObject /Subtype /Form /BBox [0 0 200 200] /Matrix [1 0 0 1 0 -20]",
        b"BT /F1 12 Tf 10 180 Td (Inner) Tj ET",
    )
    _finish(writer, classic_table, write, "form-text.pdf")


def _extgstate_indirect(Writer, classic_table, write):
    """ExtGState parameters stored as indirect objects (Table 58)."""
    writer = Writer()
    writer.obj(1, b"<< /Type /Catalog /Pages 2 0 R >>")
    writer.obj(2, b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>")
    writer.obj(
        3,
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 4 0 R"
        b" /Resources << /ExtGState << /GS1 5 0 R /GS2 6 0 R >> >> >>",
    )
    writer.stream(
        4,
        b"",
        b"q /GS1 gs 1 0 0 rg 10 10 40 40 re f Q\n"
        b"q /GS2 gs 0 0 1 RG 10 70 m 70 70 l S Q",
    )
    writer.obj(
        5,
        b"<< /Type /ExtGState /ca 7 0 R /BM 8 0 R >>",
    )
    writer.obj(
        6,
        b"<< /Type /ExtGState /LW 9 0 R /LC 10 0 R /LJ 11 0 R /ML 12 0 R"
        b" /FL 13 0 R /D 14 0 R >>",
    )
    writer.obj(7, b"0.5")
    writer.obj(8, b"/Normal")
    writer.obj(9, b"2")
    writer.obj(10, b"1")
    writer.obj(11, b"0")
    writer.obj(12, b"4")
    writer.obj(13, b"1")
    writer.obj(14, b"[[5 5] 0]")
    _finish(writer, classic_table, write, "extgstate-indirect.pdf")


def _dct_matte(Writer, classic_table, write):
    """A DCT image whose `/SMask` carries a black `/Matte` (11.6.5.2)."""
    writer = Writer()
    writer.obj(1, b"<< /Type /Catalog /Pages 2 0 R >>")
    writer.obj(2, b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>")
    writer.obj(
        3,
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 80 80] /Contents 4 0 R"
        b" /Resources << /XObject << /Im 5 0 R >> >> >>",
    )
    writer.stream(4, b"", b"q 80 0 0 80 0 0 cm /Im Do Q")
    writer.stream(
        5,
        b"/Type /XObject /Subtype /Image /Width 8 /Height 8"
        b" /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /DCTDecode"
        b" /SMask 6 0 R",
        MATTE_JPEG,
    )
    writer.stream(
        6,
        b"/Type /XObject /Subtype /Image /Width 8 /Height 8"
        b" /ColorSpace /DeviceGray /BitsPerComponent 8 /Matte [0 0 0]",
        bytes([128] * 64),
    )
    _finish(writer, classic_table, write, "dct-matte.pdf")


def _ycck_matte(Writer, classic_table, write):
    """A YCCK DCT image whose `/SMask` carries a CMYK `/Matte` (11.6.5.2)."""
    writer = Writer()
    writer.obj(1, b"<< /Type /Catalog /Pages 2 0 R >>")
    writer.obj(2, b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>")
    writer.obj(
        3,
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 80 80] /Contents 4 0 R"
        b" /Resources << /XObject << /Im 5 0 R >> >> >>",
    )
    writer.stream(4, b"", b"q 80 0 0 80 0 0 cm /Im Do Q")
    writer.stream(
        5,
        b"/Type /XObject /Subtype /Image /Width 8 /Height 8"
        b" /ColorSpace /DeviceCMYK /BitsPerComponent 8 /Filter /DCTDecode"
        b" /Decode [1 0 1 0 1 0 1 0] /SMask 6 0 R",
        YCCK_MATTE_JPEG,
    )
    writer.stream(
        6,
        b"/Type /XObject /Subtype /Image /Width 8 /Height 8"
        b" /ColorSpace /DeviceGray /BitsPerComponent 8"
        b" /Matte [0.25 0.5 0 0.75]",
        bytes([128] * 64),
    )
    _finish(writer, classic_table, write, "ycck-matte.pdf")


def _fax_chain(Writer, classic_table, write):
    """A CCITT fax image behind an ASCIIHex byte filter (7.4.6)."""
    writer = Writer()
    writer.obj(1, b"<< /Type /Catalog /Pages 2 0 R >>")
    writer.obj(2, b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>")
    writer.obj(
        3,
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 8 8] /Contents 4 0 R"
        b" /Resources << /XObject << /Im 5 0 R >> >> >>",
    )
    writer.stream(4, b"", b"q 8 0 0 8 0 0 cm /Im Do Q")
    writer.stream(
        5,
        b"/Type /XObject /Subtype /Image /Width 8 /Height 8"
        b" /ColorSpace /DeviceGray /BitsPerComponent 1"
        b" /Filter [ /ASCIIHexDecode /CCITTFaxDecode ]"
        b" /DecodeParms [ null << /K 0 /Columns 8 /Rows 8 /EndOfBlock false >> ]",
        FAX_HEX,
    )
    _finish(writer, classic_table, write, "fax-chained.pdf")
