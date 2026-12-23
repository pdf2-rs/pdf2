"""Generate clean and damaged PDF/A fixtures for wave-14 clause groups.

Groups: file syntax (xref formatting, indirect-object spacing and stream EOL
markers), inline image properties (Interpolate and Intent), and image device
colour spaces. Each damaged fixture differs from its clean control only in
the defects under test.
"""

from make_pdfa_damaged import _pdf, _stream
from make_pdfa_validation4 import _base


def _write_chunks(write, name, header, objects, chunks=(), xref_prefix=b"xref\n"):
    out = bytearray(header + b"\n%\xe2\xe3\xcf\xd3\n")
    records = [b"%d 0 obj\n" % number + body + b"\nendobj\n"
               for number, body in enumerate(objects, 1)]
    records.extend(chunks)
    offsets = []
    for record in records:
        offsets.append(len(out))
        out += record
    count = len(records) + 1
    xref = len(out)
    out += xref_prefix + b"0 %d\n" % count
    out += b"0000000000 65535 f \n"
    for offset in offsets:
        out += b"%010d 00000 n \n" % offset
    out += (
        b"trailer\n<< /Size %d /Root 1 0 R "
        b"/ID [<00112233445566778899AABBCCDDEEFF><00112233445566778899AABBCCDDEEFF>] >>\n"
        % count
    )
    out += b"startxref\n%d\n%%%%EOF\n" % xref
    write(name, bytes(out))


def make_pdfa_validation7(write):
    # File-syntax clean control: standard objects, xref table, stream EOLs.
    header, objects = _base(b"q Q")
    _pdf(write, "pdfa2b-clean-file-syntax.pdf", header, objects)

    # Cross-reference table formatting: whitespace before the EOL after xref,
    # and a second EOL before the subsection header.
    _write_chunks(write, "pdfa2b-damaged-xref-space.pdf", header, objects,
                  xref_prefix=b"xref \n")
    _write_chunks(write, "pdfa2b-damaged-xref-double-eol.pdf", header, objects,
                  xref_prefix=b"xref\n\n")

    # Indirect-object syntax: double spacing in the header, obj without EOL,
    # endobj without its preceding/following EOL, and an object number not
    # preceded by an EOL. The extra objects are unreferenced, so the file
    # still opens.
    chunks = [
        b"8  0 obj\n<< >>\nendobj\n",
        b"9 0  obj\n<< >>\nendobj\n",
        b"10 0 obj << >>\nendobj\n",
        b"11 0 obj\n<< >> endobj\n",
        b"12 0 obj\n<< >>\nendobj ",
        b"13 0 obj\n<< >>\nendobj\n",
    ]
    _write_chunks(write, "pdfa2b-damaged-indirect-object.pdf", header, objects,
                  chunks)

    # Stream syntax: extra space before the EOL after stream, CR alone after
    # stream, and endstream not preceded by an EOL.
    chunks = [
        b"8 0 obj\n<< /Length 4 >>\nstream \nDATA\nendstream\nendobj\n",
        b"9 0 obj\n<< /Length 4 >>\nstream\rDATA\r\nendstream\nendobj\n",
        b"10 0 obj\n<< /Length 4 >>\nstream\nDATAendstream\nendobj\n",
    ]
    _write_chunks(write, "pdfa2b-damaged-stream-syntax.pdf", header, objects,
                  chunks)

    # Inline image properties: clean has Interpolate false and a standard
    # Intent; damaged has Interpolate true and a Custom Intent.
    image = b"BI /W 1 /H 1 /CS /G /BPC 8 /I false /Intent /Perceptual ID \x00 EI"
    header, objects = _base(b"q " + image + b" Q")
    _pdf(write, "pdfa2b-clean-inline-props.pdf", header, objects)
    image = b"BI /W 1 /H 1 /CS /G /BPC 8 /I true /Intent /Custom ID \x00 EI"
    header, objects = _base(b"q " + image + b" Q")
    _pdf(write, "pdfa2b-damaged-inline-props.pdf", header, objects)

    # Image device colour spaces: clean uses DeviceRGB against the RGB output
    # intent; damaged uses DeviceCMYK in an Image XObject and in an inline
    # image against that same RGB output intent.
    resources = b"<< /XObject << /Im0 8 0 R >> >>"
    image = _stream(
        b"/Type /XObject /Subtype /Image /Width 1 /Height 1 "
        b"/ColorSpace /DeviceRGB /BitsPerComponent 8",
        b"\x00\x00\x00",
    )
    header, objects = _base(b"q /Im0 Do Q", resources=resources, extra=[image])
    _pdf(write, "pdfa2b-clean-image-colour.pdf", header, objects)
    image = _stream(
        b"/Type /XObject /Subtype /Image /Width 1 /Height 1 "
        b"/ColorSpace /DeviceCMYK /BitsPerComponent 8",
        b"\x00\x00\x00\x00",
    )
    content = b"q /Im0 Do Q\nBI /W 1 /H 1 /CS /CMYK /BPC 8 ID \x00\x00\x00\x00 EI"
    header, objects = _base(content, resources=resources, extra=[image])
    _pdf(write, "pdfa2b-damaged-image-colour.pdf", header, objects)
