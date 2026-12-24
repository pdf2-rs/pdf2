"""Generate clean and damaged PDF/A fixtures for wave-22 clause groups.

Groups: signature `/SubFilter` (19005-2/3 6.4.3), appearance-stream `/BBox`
(19005-2/3/4 6.3.3), annotation `/CA` opacity range, annotation popup links
and annotation reply relations (ISO 32000-2 12.5.3). Each damaged fixture
differs from its clean control only in the defect under test.
"""

from make_pdfa_damaged import _pdf, _stream
from make_pdfa_validation4 import _base


def _serialize(header, objects):
    out = bytearray(header + b"\n%\xe2\xe3\xcf\xd3\n")
    offsets = []
    for number, body in enumerate(objects, 1):
        offsets.append(len(out))
        out += b"%d 0 obj\n" % number + body + b"\nendobj\n"
    count = len(objects) + 1
    xref = len(out)
    out += b"xref\n0 %d\n" % count
    out += b"0000000000 65535 f \n"
    for offset in offsets:
        out += b"%010d 00000 n \n" % offset
    out += (
        b"trailer\n<< /Size %d /Root 1 0 R "
        b"/ID [<00112233445566778899AABBCCDDEEFF><00112233445566778899AABBCCDDEEFF>] >>\n"
        % count
    )
    out += b"startxref\n%d\n%%%%EOF\n" % xref
    return out


def _signed_pdf(write, name, subfilter):
    objects = _base(
        b"q Q",
        extra=[
            b"<< /Type /Annot /Subtype /Widget /FT /Sig /T (Sig1) /Rect [0 0 10 10] "
            b"/F 4 /P 3 0 R /V 9 0 R /AP << /N 10 0 R >> >>",
            b"<< /Type /Sig /Filter /Adobe.PPKLite /SubFilter /" + subfilter
            + b" /ByteRange [" + b"0" + b" " * 33 + b"] "
            b" /Contents <" + b"AB" * 32 + b"> >>",
            _stream(b"/Type /XObject /Subtype /Form /BBox [0 0 10 10]", b""),
        ],
    )[1]
    objects[0] = objects[0][:-3] + b" /AcroForm << /Fields [8 0 R] >> >>"
    objects[2] = objects[2][:-3] + b" /Annots [8 0 R] >>"
    out = _serialize(b"%PDF-1.7", objects)
    start = out.find(b"/ByteRange [") + len(b"/ByteRange [")
    end = out.find(b"]", start)
    assert start >= 0 and end - start == 34, (start, end)
    contents = out.find(b"<" + b"AB" * 32 + b">")
    assert contents >= 0
    gap_start = contents
    gap_end = contents + 2 + 64
    file_length = len(out)
    length2 = file_length - gap_end
    out[start:end] = b"0 %10d %10d %10d" % (gap_start, gap_end, length2)
    write(name, bytes(out))


def make_pdfa_validation13(write):
    # Signature /SubFilter (6.4.3): clean uses detached PKCS#7; damaged names
    # the SHA-1 legacy subfilter that PDF/A-2/3 does not accept.
    _signed_pdf(write, "pdfa2b-clean-signature-subfilter.pdf", b"adbe.pkcs7.detached")
    _signed_pdf(write, "pdfa2b-damaged-signature-subfilter.pdf", b"adbe.pkcs7.sha1")

    # Appearance-stream /BBox (6.3.3): clean normal appearance is a Form
    # XObject with a four-number BBox; damaged omits the BBox.
    for name, bbox in [
        ("pdfa2b-clean-appearance-bbox.pdf", b" /BBox [0 0 10 10]"),
        ("pdfa2b-damaged-appearance-bbox.pdf", b""),
    ]:
        header, objects = _base(
            b"q Q",
            page_extra=b"/Annots [8 0 R]",
            extra=[
                b"<< /Type /Annot /Subtype /Text /Rect [0 0 10 10] /F 4 "
                b"/AP << /N 9 0 R >> >>",
                _stream(b"/Type /XObject /Subtype /Form" + bbox, b""),
            ],
        )
        _pdf(write, name, header, objects)

    # Annotation /CA opacity (12.5.3): clean is 0.5; damaged is outside 0..1.
    for name, ca in [
        ("pdfa2b-clean-annotation-opacity.pdf", b"0.5"),
        ("pdfa2b-damaged-annotation-opacity.pdf", b"1.5"),
    ]:
        header, objects = _base(
            b"q Q",
            page_extra=b"/Annots [8 0 R]",
            extra=[
                b"<< /Type /Annot /Subtype /Link /Rect [0 0 10 10] /F 4 /CA "
                + ca
                + b" >>"
            ],
        )
        _pdf(write, name, header, objects)

    # Popup links (12.5.3): clean has a Text annotation whose /Popup names a
    # Popup annotation with reciprocal /Parent; damaged points /Popup at a
    # Link annotation.
    for name, popup_subtype in [
        ("pdfa2b-clean-annotation-popup.pdf", b"Popup"),
        ("pdfa2b-damaged-annotation-popup.pdf", b"Link"),
    ]:
        extra = [
            b"<< /Type /Annot /Subtype /Text /Rect [0 0 10 10] /F 4 "
            b"/AP << /N 10 0 R >> /Popup 9 0 R >>",
            b"<< /Type /Annot /Subtype /" + popup_subtype
            + b" /Rect [0 0 10 10] /F 4",
        ]
        if popup_subtype == b"Popup":
            extra[1] += b" /Parent 8 0 R"
        extra[1] += b" >>"
        extra.append(_stream(b"/Type /XObject /Subtype /Form /BBox [0 0 10 10]", b""))
        header, objects = _base(
            b"q Q",
            page_extra=b"/Annots [8 0 R 9 0 R]",
            extra=extra,
        )
        _pdf(write, name, header, objects)

    # Reply relations (12.5.3): clean /IRT names another annotation and /RT
    # is /R; damaged uses an unknown /RT name.
    for name, rt in [
        ("pdfa2b-clean-annotation-reply.pdf", b"R"),
        ("pdfa2b-damaged-annotation-reply.pdf", b"X"),
    ]:
        header, objects = _base(
            b"q Q",
            page_extra=b"/Annots [8 0 R 9 0 R]",
            extra=[
                b"<< /Type /Annot /Subtype /Link /Rect [0 0 10 10] /F 4 "
                b"/IRT 9 0 R /RT /" + rt + b" >>",
                b"<< /Type /Annot /Subtype /Link /Rect [10 10 20 20] /F 4 >>",
            ],
        )
        _pdf(write, name, header, objects)
