"""Generate clean and damaged PDF/A fixtures for wave-18 clause groups.

Groups: Type 3 font dictionary/glyph procedures, embedded font-program format
consistency, forbidden ExtGState black-generation keys, annotation dictionary
required entries and interactive form field types. Each damaged fixture
differs from its clean control only in the defects under test.
"""

from make_pdfa_damaged import _pdf, _stream
from make_pdfa_validation4 import _base


def make_pdfa_validation9(write):
    # Type 3 fonts (6.2.11.5): clean carries the required dictionary entries
    # and a path-only glyph procedure; damaged omits /FontBBox and /FontMatrix
    # and paints colour inside the glyph procedure.
    type3 = [
        b"<< /Type /Font /Subtype /Type3 /FontBBox [0 0 1 1] "
        b"/FontMatrix [0.001 0 0 0.001 0 0] /CharProcs 9 0 R "
        b"/Encoding << /Type /Encoding /Differences [0 /.notdef] >> "
        b"/FirstChar 0 /LastChar 0 /Widths [1] /Resources << >> >>",
        b"<< /.notdef 10 0 R >>",
        _stream(b"", b"10 0 d0 0 0 m 10 10 l S"),
    ]
    header, objects = _base(
        b"q /F1 12 Tf 10 10 Td (x) Tj Q",
        resources=b"<< /Font << /F1 8 0 R >> >>",
        extra=type3,
    )
    _pdf(write, "pdfa2b-clean-type3-font.pdf", header, objects)
    bad_type3 = [
        b"<< /Type /Font /Subtype /Type3 /CharProcs 9 0 R "
        b"/Encoding << /Type /Encoding /Differences [0 /.notdef] >> "
        b"/FirstChar 0 /LastChar 0 /Widths [1] /Resources << >> >>",
        b"<< /.notdef 10 0 R >>",
        _stream(b"", b"1 0 0 rg 10 0 d0 0 0 m 10 10 l S"),
    ]
    header, objects = _base(
        b"q /F1 12 Tf 10 10 Td (x) Tj Q",
        resources=b"<< /Font << /F1 8 0 R >> >>",
        extra=bad_type3,
    )
    _pdf(write, "pdfa2b-damaged-type3-font.pdf", header, objects)

    # Embedded font programs (6.2.11.4.2): clean pairs a Type 1 font with a
    # Type1C FontFile3 and a TrueType font with FontFile2; damaged swaps the
    # program formats.
    clean_programs = [
        b"<< /Type /Font /Subtype /Type1 /BaseFont /ABCDEF+CleanType1 "
        b"/Encoding /WinAnsiEncoding /FirstChar 0 /LastChar 0 /Widths [500] "
        b"/FontDescriptor 9 0 R >>",
        b"<< /Type /FontDescriptor /FontName /ABCDEF+CleanType1 /Flags 32 "
        b"/FontFile3 10 0 R >>",
        _stream(b"/Subtype /Type1C", b""),
        b"<< /Type /Font /Subtype /TrueType /BaseFont /GHIJKL+CleanTrue "
        b"/Encoding /WinAnsiEncoding /FirstChar 0 /LastChar 0 /Widths [500] "
        b"/FontDescriptor 12 0 R >>",
        b"<< /Type /FontDescriptor /FontName /GHIJKL+CleanTrue /Flags 32 "
        b"/FontFile2 13 0 R >>",
        _stream(b"/Length1 4", b"0000"),
    ]
    header, objects = _base(
        b"q Q",
        resources=b"<< /Font << /F1 8 0 R /F2 11 0 R >> >>",
        extra=clean_programs,
    )
    _pdf(write, "pdfa2b-clean-font-program.pdf", header, objects)
    bad_programs = [
        b"<< /Type /Font /Subtype /Type1 /BaseFont /ABCDEF+BadType1 "
        b"/Encoding /WinAnsiEncoding /FirstChar 0 /LastChar 0 /Widths [500] "
        b"/FontDescriptor 9 0 R >>",
        b"<< /Type /FontDescriptor /FontName /ABCDEF+BadType1 /Flags 32 "
        b"/FontFile2 10 0 R >>",
        _stream(b"/Length1 4", b"0000"),
        b"<< /Type /Font /Subtype /TrueType /BaseFont /GHIJKL+BadTrue "
        b"/Encoding /WinAnsiEncoding /FirstChar 0 /LastChar 0 /Widths [500] "
        b"/FontDescriptor 12 0 R >>",
        b"<< /Type /FontDescriptor /FontName /GHIJKL+BadTrue /Flags 32 "
        b"/FontFile 13 0 R >>",
        _stream(b"/Length1 4", b"0000"),
    ]
    header, objects = _base(
        b"q Q",
        resources=b"<< /Font << /F1 8 0 R /F2 11 0 R >> >>",
        extra=bad_programs,
    )
    _pdf(write, "pdfa2b-damaged-font-program.pdf", header, objects)

    # ExtGState black generation (6.2.5): clean has a Normal blend mode only;
    # damaged carries BG, BG2, UCR and UCR2.
    header, objects = _base(
        b"q /GS gs Q",
        resources=b"<< /ExtGState << /GS 8 0 R >> >>",
        extra=[b"<< /Type /ExtGState /BM /Normal >>"],
    )
    _pdf(write, "pdfa2b-clean-black-generation.pdf", header, objects)
    header, objects = _base(
        b"q /GS gs Q",
        resources=b"<< /ExtGState << /GS 8 0 R >> >>",
        extra=[b"<< /Type /ExtGState /BG << /FunctionType 2 /Domain [0 1] /C0 [0] /C1 [1] /N 1 >> /BG2 /Default /UCR /Default /UCR2 /Default >>"],
    )
    _pdf(write, "pdfa2b-damaged-black-generation.pdf", header, objects)

    # Annotation dictionaries (6.3.1): clean annotations carry Subtype and a
    # four-number Rect; damaged has a missing Rect, a three-number Rect and a
    # missing Subtype, each with an appearance stream so only this group trips.
    appearance = _stream(b"/Type /XObject /Subtype /Form /BBox [0 0 10 10]", b"")
    header, objects = _base(
        b"q Q",
        page_extra=b"/Annots [8 0 R 9 0 R]",
        extra=[
            b"<< /Type /Annot /Subtype /Link /Rect [0 0 10 10] /F 4 >>",
            b"<< /Type /Annot /Subtype /Text /Rect [10 10 10 10] /F 4 >>",
        ],
    )
    _pdf(write, "pdfa2b-clean-annotation-dict.pdf", header, objects)
    header, objects = _base(
        b"q Q",
        page_extra=b"/Annots [8 0 R 9 0 R 11 0 R]",
        extra=[
            b"<< /Type /Annot /Subtype /Link /F 4 /AP << /N 10 0 R >> >>",
            b"<< /Type /Annot /Subtype /Text /Rect [0 0 10] /F 4 /AP << /N 10 0 R >> >>",
            appearance,
            b"<< /Type /Annot /Rect [0 0 10 10] /F 4 /AP << /N 10 0 R >> >>",
        ],
    )
    _pdf(write, "pdfa2b-damaged-annotation-dict.pdf", header, objects)

    # Interactive form fields (6.4.1): clean fields carry /FT directly or
    # inherit it from /Parent; damaged has one without /FT and one with an
    # unknown field type.
    header, objects = _base(
        b"q Q",
        extra=[
            b"<< /FT /Tx /T (name) >>",
            b"<< /FT /Btn /T (check) /Kids [10 0 R] >>",
            b"<< /Parent 9 0 R /T (on) >>",
        ],
    )
    objects[0] = objects[0][:-2] + b" /AcroForm << /Fields [8 0 R 9 0 R] >> >>"
    _pdf(write, "pdfa2b-clean-form-field.pdf", header, objects)
    header, objects = _base(
        b"q Q",
        extra=[
            b"<< /T (no-type) >>",
            b"<< /FT /Bogus /T (bogus) >>",
        ],
    )
    objects[0] = objects[0][:-2] + b" /AcroForm << /Fields [8 0 R 9 0 R] >> >>"
    _pdf(write, "pdfa2b-damaged-form-field.pdf", header, objects)
