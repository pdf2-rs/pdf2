"""Generate clean and damaged PDF/A fixtures for wave-12 clause groups.

Groups: PDF/A-2/3 permissions dictionaries, signature /ByteRange coverage,
JPEG2000 image header rules (PDF/A-2/3/4) and the ICCBased CMYK overprint-mode
rule. Each damaged fixture differs from its clean control only in the defects
under test.
"""

from make_pdfa_damaged import _pdf, _stream
from make_pdfa_validation4 import _base, _profile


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


def _signed_pdf(write, name, bad):
    objects = _base(
        b"q Q",
        extra=[
            b"<< /Type /Annot /Subtype /Widget /FT /Sig /T (Sig1) /Rect [0 0 10 10] "
            b"/F 4 /P 3 0 R /V 9 0 R /AP << /N 10 0 R >> >>",
            b"<< /Type /Sig /Filter /Adobe.PPKLite /SubFilter /adbe.pkcs7.detached "
            b"/ByteRange [" + b"0" + b" " * 33 + b"] "
            b" /Contents <" + b"AB" * 32 + b"> >>",
            _stream(b"/Type /XObject /Subtype /Form /BBox [0 0 10 10]", b""),
        ],
    )[1]
    objects[0] = objects[0][:-3] + b" /AcroForm << /Fields [8 0 R] >> >>"
    objects[2] = objects[2][:-3] + b" /Annots [8 0 R] >>"
    out = _serialize(b"%PDF-1.7", objects)
    start = out.find(b"/ByteRange [") + len(b"/ByteRange [")
    end = out.find(b"]", start)
    assert end - start == 34, (start, end)
    contents = out.find(b"<" + b"AB" * 32 + b">")
    assert contents >= 0
    gap_start = contents
    gap_end = contents + 2 + 64
    file_length = len(out)
    length2 = file_length - gap_end - (1 if bad else 0)
    out[start:end] = b"0 %10d %10d %10d" % (gap_start, gap_end, length2)
    write(name, bytes(out))


def _box(kind, body):
    return (len(body) + 8).to_bytes(4, "big") + kind + body


def _colr(method, approx, enum=16):
    body = bytes([method, 0, approx])
    if method == 1:
        body += enum.to_bytes(4, "big")
    return _box(b"colr", body)


def _jp2(channels, bpc, bpcc, colrs):
    signature = _box(b"jP  ", b"\x0d\x0a\x87\x0a")
    ftyp = _box(b"ftyp", b"jp2 \x00\x00\x00\x00jp2 ")
    ihdr = _box(
        b"ihdr",
        (1).to_bytes(4, "big")
        + (1).to_bytes(4, "big")
        + channels.to_bytes(2, "big")
        + bytes([bpc, 7, 0, 0]),
    )
    bpcc_box = _box(b"bpcc", bpcc) if bpcc else b""
    jp2h = _box(b"jp2h", ihdr + bpcc_box + b"".join(colrs))
    jp2c = _box(b"jp2c", b"\xff\x4f\xff\x51")
    return signature + ftyp + jp2h + jp2c


def _image_base(jp2_data):
    return _base(
        b"q /Im0 Do Q",
        resources=b"<< /XObject << /Im0 8 0 R >> >>",
        extra=[
            _stream(
                b"/Type /XObject /Subtype /Image /Width 1 /Height 1 "
                b"/ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /JPXDecode",
                jp2_data,
            )
        ],
    )


def make_pdfa_validation5(write):
    # Permissions dictionaries (PDF/A-2/3 §6.1.12): clean has only /DocMDP
    # and /UR3 with a clean signature reference; damaged adds another key and
    # Digest* keys in the DocMDP signature reference.
    header, objects = _base(b"q Q")
    objects[0] = objects[0][:-3] + b" /Perms << /DocMDP 8 0 R /UR3 << >> >> >>"
    objects.extend([
        b"<< /Type /Sig /Reference [9 0 R] >>",
        b"<< /TransformMethod /DocMDP /TransformParams << /P 2 >> >>",
    ])
    _pdf(write, "pdfa2b-clean-perms.pdf", header, objects)
    header, objects = _base(b"q Q")
    objects[0] = objects[0][:-3] + b" /Perms << /DocMDP 8 0 R /UR3 << >> /Bogus << >> >> >>"
    objects.extend([
        b"<< /Type /Sig /Reference [9 0 R] >>",
        b"<< /TransformMethod /DocMDP /DigestMethod /SHA1 /DigestValue <0011> >>",
    ])
    _pdf(write, "pdfa2b-damaged-perms.pdf", header, objects)

    # Signature ByteRange coverage (§6.4.3-1): clean covers the whole file;
    # damaged stops one byte before EOF.
    _signed_pdf(write, "pdfa2b-clean-signature.pdf", bad=False)
    _signed_pdf(write, "pdfa2b-damaged-signature.pdf", bad=True)

    # JPEG2000 image headers (§6.2.8.3 / §6.2.7.3): clean has three 8-bit
    # channels and one sRGB colr box; damaged has five channels, mixed and
    # out-of-range bit depths, an invalid METH, CIEJab and two APPROX-1 colr.
    clean = _jp2(3, 7, b"", [_colr(1, 1, 16)])
    damaged = _jp2(
        5,
        255,
        bytes([39, 7, 7, 7, 8]),
        [_colr(1, 1, 19), _colr(0, 1, 16)],
    )
    header, objects = _image_base(clean)
    _pdf(write, "pdfa2b-clean-jpeg2000.pdf", header, objects)
    header, objects = _image_base(damaged)
    _pdf(write, "pdfa2b-damaged-jpeg2000.pdf", header, objects)

    # ICCBased CMYK overprint mode (§6.2.4.2-2): clean sets OPM 0 with fill
    # overprinting and OPM 1 without overprinting; damaged sets OPM 1 with
    # overprinting for both fill and stroke in ICCBased CMYK.
    cmyk_profile = _stream(b"/N 4 /Alternate /DeviceCMYK", _profile(b"PROF"))
    clean_resources = (
        b"<< /ColorSpace << /CS1 [/ICCBased 10 0 R] >> "
        b"/ExtGState << /GS 8 0 R /GS2 9 0 R >> >>"
    )
    clean_extra = [
        b"<< /Type /ExtGState /OPM 0 /op true >>",
        b"<< /Type /ExtGState /OPM 1 >>",
        cmyk_profile,
    ]
    header, objects = _base(
        b"q /GS gs /CS1 cs 0 0 0 1 scn Q q /GS2 gs /CS1 cs 0 0 0 1 scn Q",
        resources=clean_resources,
        extra=clean_extra,
    )
    _pdf(write, "pdfa2b-clean-overprint.pdf", header, objects)
    damaged_resources = (
        b"<< /ColorSpace << /CS1 [/ICCBased 10 0 R] >> "
        b"/ExtGState << /GS 8 0 R /GS2 9 0 R >> >>"
    )
    damaged_extra = [
        b"<< /Type /ExtGState /OPM 1 /op true >>",
        b"<< /Type /ExtGState /OPM 1 /OP true >>",
        cmyk_profile,
    ]
    header, objects = _base(
        b"q /GS gs /CS1 cs 0 0 0 1 scn Q q /GS2 gs /CS1 CS 0 0 0 1 SCN Q",
        resources=damaged_resources,
        extra=damaged_extra,
    )
    _pdf(write, "pdfa2b-damaged-overprint.pdf", header, objects)
