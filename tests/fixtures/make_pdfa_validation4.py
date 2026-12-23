"""Generate clean and damaged PDF/A fixtures for wave-11 clause groups.

Groups: content-stream operators, content-stream resource dictionaries,
UTF-8 names, implementation-limit values and the PDF/A-4 ICCBased
profile-identity rule. Each damaged fixture differs from its clean control
only in the defects under test.
"""

from make_pdfa_damaged import _pdf, _stream, _xmp
from make_pdfa_validation3 import _xmp4, _icc_header


def _base(
    content,
    part=b"2",
    header=b"%PDF-1.7",
    resources=b"<< >>",
    page_extra=b"",
    extra=(),
):
    catalog = b"<< /Type /Catalog /Pages 2 0 R /OutputIntents [5 0 R] /Metadata 7 0 R >>"
    page = (
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 4 0 R "
        b"/Resources " + resources
    )
    if page_extra:
        page += b" " + page_extra
    page += b" >>"
    objects = [
        catalog,
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        page,
        _stream(b"", content),
        b"<< /Type /OutputIntent /S /GTS_PDFA1 /DestOutputProfile 6 0 R >>",
        _stream(b"/N 3 /Alternate /DeviceRGB", _icc_header()),
        _xmp4() if part == b"4" else _xmp(part),
    ]
    objects.extend(extra)
    return header, objects


def _profile(tag=b"PROF"):
    header = bytearray(_icc_header(b"prtr", b"CMYK ", 4, 0x30))
    header[4:8] = tag
    return bytes(header)


def _names(prefix, count):
    return b" ".join(b"/" + prefix + str(index).encode() for index in range(1, count + 1))


def make_pdfa_validation4(write):
    # Content-stream operators: clean uses defined operators; damaged also uses
    # an undefined operator inside BX/EX, which still counts.
    header, objects = _base(
        b"q 1 0 0 1 0 0 cm 0 0 m 10 10 l S Q",
    )
    _pdf(write, "pdfa2b-clean-operators.pdf", header, objects)
    header, objects = _base(b"q BX NotAnOperator EX Q")
    _pdf(write, "pdfa2b-damaged-operators.pdf", header, objects)

    # Content-stream resources: clean defines the ExtGState it names; damaged
    # page has no Resources dictionary, and the PDF/A-4 damaged page has an
    # empty Resources dictionary without the named entry.
    header, objects = _base(
        b"q /GS gs Q",
        resources=b"<< /ExtGState << /GS 8 0 R >> >>",
        extra=[b"<< /Type /ExtGState >>"],
    )
    _pdf(write, "pdfa2b-clean-resources.pdf", header, objects)
    header, objects = _base(b"q /GS gs Q")
    page_without_resources = (
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 4 0 R >>"
    )
    objects[2] = page_without_resources
    _pdf(write, "pdfa2b-damaged-resources.pdf", header, objects)
    header, objects = _base(
        b"q /GS gs Q",
        part=b"4",
        header=b"%PDF-2.0",
        resources=b"<< /ExtGState << /GS 8 0 R >> >>",
        extra=[b"<< /Type /ExtGState >>"],
    )
    _pdf(write, "pdfa4-clean-resources.pdf", header, objects)
    header, objects = _base(b"q /GS gs Q", part=b"4", header=b"%PDF-2.0")
    _pdf(write, "pdfa4-damaged-resources.pdf", header, objects)

    # UTF-8 names: clean font, Separation colorant and structure type are
    # ASCII; damaged spells each with a #FF escape (invalid UTF-8).
    def utf8_objects(bad):
        suffix = b"#FF" if bad else b""
        return [
            b"<< /Type /Font /Subtype /Type1 /BaseFont /Clean" + suffix + b"Font "
            b"/FirstChar 65 /LastChar 65 /Widths [500] /FontDescriptor 9 0 R >>",
            b"<< /Type /FontDescriptor /FontName /Clean" + suffix + b"Font "
            b"/Flags 32 /FontFile 10 0 R >>",
            _stream(b"/Length1 4", b"0000"),
            b"[ /Separation /Spot" + suffix + b" /DeviceGray 12 0 R ]",
            b"<< /FunctionType 2 /Domain [0 1] /C0 [0] /C1 [1] /N 1 >>",
            b"<< /Type /StructElem /S /P" + suffix + b" /P 3 0 R >>",
        ]

    for name, bad in [("pdfa2b-clean-utf8-names.pdf", False), ("pdfa2b-damaged-utf8-names.pdf", True)]:
        header, objects = _base(
            b"q Q",
            resources=b"<< /Font << /F1 8 0 R >> /ColorSpace << /Spot 11 0 R >> >>",
            extra=utf8_objects(bad),
        )
        _pdf(write, name, header, objects)

    # Implementation-limit values (PDF/A-2): clean has small values; damaged
    # has an out-of-range integer, two out-of-range reals, an overlong string
    # and name, and a 33-component DeviceN space.
    function = b"<< /FunctionType 2 /Domain [0 1] /C0 [0] /C1 [1] /N 1 >>"
    header, objects = _base(
        b"q Q",
        extra=[
            b"[ /DeviceN [ /C1 /C2 ] /DeviceGray 9 0 R ]",
            function,
        ],
    )
    _pdf(write, "pdfa2b-clean-values.pdf", header, objects)
    tiny = b"0." + b"0" * 38 + b"1"
    huge = b"4" + b"0" * 38 + b".0"
    header, objects = _base(
        b"q Q",
        extra=[
            b"<< /BigInt 3000000000 /BigReal " + huge + b" /TinyReal " + tiny
            + b" /LongName /" + b"A" * 150 + b" >>",
            b"(" + b"A" * 32_768 + b")",
            b"[ /DeviceN [ " + _names(b"C", 33) + b" ] /DeviceGray 11 0 R ]",
            function,
        ],
    )
    _pdf(write, "pdfa2b-damaged-values.pdf", header, objects)

    # Implementation-limit values (PDF/A-1): lower real ceiling, longer
    # string, array and dictionary capacities and an 8-component DeviceN cap.
    header, objects = _base(
        b"q Q", part=b"1", header=b"%PDF-1.4",
        extra=[
            b"[ /DeviceN [ /C1 /C2 ] /DeviceGray 9 0 R ]",
            function,
        ],
    )
    _pdf(write, "pdfa1b-clean-values.pdf", header, objects)
    big_dict = b"<< " + b" ".join(
        b"/K" + str(index).encode() + b" 0" for index in range(5000)
    ) + b" >>"
    header, objects = _base(
        b"q Q", part=b"1", header=b"%PDF-1.4",
        extra=[
            b"<< /BigInt 3000000000 /BigReal 40000.0 /LongName /" + b"A" * 150 + b" >>",
            b"(" + b"A" * 70_000 + b")",
            b"[ " + b"0 " * 9000 + b"]",
            big_dict,
            b"[ /DeviceN [ " + _names(b"C", 9) + b" ] /DeviceGray 13 0 R ]",
            function,
        ],
    )
    _pdf(write, "pdfa1b-damaged-values.pdf", header, objects)

    # PDF/A-4 ICCBased profile identity: clean uses two distinct CMYK
    # destination profiles; damaged reuses the output-intent profile and the
    # page transparency blending profile for ICCBased colour spaces.
    header, objects = _base(
        b"q Q",
        part=b"4",
        header=b"%PDF-2.0",
        resources=b"<< /ColorSpace << /CS1 8 0 R >> >>",
        extra=[
            b"[ /ICCBased 9 0 R ]",
            _stream(b"/N 4 /Alternate /DeviceCMYK", _profile(b"SPCE")),
        ],
    )
    objects[5] = _stream(b"/N 4 /Alternate /DeviceCMYK", _profile(b"OUTC"))
    _pdf(write, "pdfa4-clean-icc-identity.pdf", header, objects)
    header, objects = _base(
        b"q Q",
        part=b"4",
        header=b"%PDF-2.0",
        resources=b"<< /ColorSpace << /CS1 8 0 R /CS2 9 0 R >> >>",
        page_extra=b"/Group << /S /Transparency /CS 9 0 R >>",
        extra=[
            b"[ /ICCBased 6 0 R ]",
            b"[ /ICCBased 10 0 R ]",
            _stream(b"/N 4 /Alternate /DeviceCMYK", _profile(b"BLND")),
        ],
    )
    objects[5] = _stream(b"/N 4 /Alternate /DeviceCMYK", _profile(b"OUTC"))
    _pdf(write, "pdfa4-damaged-icc-identity.pdf", header, objects)
