"""Generate clean and damaged PDF/A fixtures for the validation completeness checks.

Each group has a clean control and a damaged counterpart built from the same
skeleton, so the tests can prove the new clause fires on the defect and not on
a conforming document. Kept separate from `make_pdfa_damaged.py` so both
generators stay under the 500-line source gate.
"""

from make_pdfa_damaged import _pdf, _stream, _xmp

RGB_PROFILE = b"/N 3 /Alternate /DeviceRGB"
CMYK_PROFILE = b"/N 4 /Alternate /DeviceCMYK"


def _profile(entries=RGB_PROFILE):
    return _stream(entries, b"ICC")


def _catalog(extra=b""):
    out = b"<< /Type /Catalog /Pages 2 0 R /OutputIntents [5 0 R] /Metadata 7 0 R"
    if extra:
        out += b" " + extra
    return out + b" >>"


def _page(with_resources=b"<< >>"):
    return (
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 4 0 R "
        b"/Resources " + with_resources + b" >>"
    )


def _base(content, part=b"2", resources=b"<< >>", catalog_extra=b"", profile=RGB_PROFILE):
    return [
        _catalog(catalog_extra),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        _page(resources),
        _stream(b"", content),
        b"<< /Type /OutputIntent /S /GTS_PDFA1 /DestOutputProfile 6 0 R >>",
        _profile(profile),
        _xmp(part),
    ]


def make_pdfa_validation(write):
    # Device colour spaces: RGB content with an RGB profile is clean; the
    # damaged file has a CMYK output intent but paints with DeviceRGB.
    _pdf(
        write,
        "pdfa2b-clean-colour.pdf",
        b"%PDF-1.7",
        _base(b"1 0 0 rg 0 0 1 RG 0.5 g"),
    )
    _pdf(
        write,
        "pdfa2b-damaged-colour.pdf",
        b"%PDF-1.7",
        _base(
            b"1 0 0 rg /DeviceRGB CS 0 0 1 SC 0 0 0 1 k",
            profile=CMYK_PROFILE,
        ),
    )

    # Halftones: type 1 with no HalftoneName/TransferFunction is clean; the
    # damaged ExtGState names an indirect halftone with a bad type, a name and a
    # primary-colorant transfer function.
    _pdf(
        write,
        "pdfa2b-clean-halftone.pdf",
        b"%PDF-1.7",
        _base(
            b"/GS gs",
            resources=b"<< /ExtGState << /GS 8 0 R >> >>",
        )
        + [
            b"<< /Type /ExtGState /HT << /HalftoneType 1 /Frequency 60 /Angle 45 "
            b"/SpotFunction /Round >> >>",
        ],
    )
    _pdf(
        write,
        "pdfa2b-damaged-halftone.pdf",
        b"%PDF-1.7",
        _base(
            b"/GS gs",
            resources=b"<< /ExtGState << /GS 8 0 R >> >>",
        )
        + [
            b"<< /Type /ExtGState /HT 9 0 R >>",
            b"<< /HalftoneType 16 /HalftoneName (bad) /TransferFunction /Identity >>",
        ],
    )

    # Font dictionaries: a Type 1 font with Type/Font, Subtype/Type1, BaseFont
    # and a Type1C FontFile3 is clean; the damaged file has a missing /Type, a
    # bogus Subtype, an unsupported FontFile3 subtype and a font without
    # /BaseFont.
    _pdf(
        write,
        "pdfa2b-clean-font-dict.pdf",
        b"%PDF-1.7",
        _base(
            b"q Q",
            resources=b"<< /Font << /F1 8 0 R >> >>",
        )
        + [
            b"<< /Type /Font /Subtype /Type1 /BaseFont /Clean /FirstChar 65 /LastChar 65 /Widths [500] /FontDescriptor 9 0 R >>",
            b"<< /Type /FontDescriptor /FontName /Clean /FontFile3 10 0 R >>",
            _stream(b"/Subtype /Type1C", b""),
        ],
    )
    _pdf(
        write,
        "pdfa2b-damaged-font-dict.pdf",
        b"%PDF-1.7",
        _base(
            b"q Q",
            resources=b"<< /Font << /F1 8 0 R /F2 11 0 R >> >>",
        )
        + [
            b"<< /Subtype /Bogus /BaseFont /Bad /FontDescriptor 9 0 R >>",
            b"<< /Type /FontDescriptor /FontName /Bad /FontFile3 10 0 R >>",
            _stream(b"/Subtype /BogusCFF", b""),
            b"<< /Type /Font /Subtype /TrueType >>",
        ],
    )

    # PDF/A-3 embedded-file association: both files carry the same conforming
    # filespec and embedded stream; only the clean one lists it in the catalog
    # /AF array.
    files = [
        b"<< /Type /Filespec /F (ok.txt) /UF (ok.txt) /AFRelationship /Data "
        b"/EF << /F 9 0 R >> >>",
        _stream(b"/Type /EmbeddedFile /Subtype /text#2Fplain", b"x"),
    ]
    _pdf(
        write,
        "pdfa3b-clean-embedded-association.pdf",
        b"%PDF-1.7",
        _base(
            b"",
            part=b"3",
            catalog_extra=b"/Names << /EmbeddedFiles << /Names [(ok.txt) 8 0 R] >> >> /AF [8 0 R]",
        )
        + files,
    )
    _pdf(
        write,
        "pdfa3b-damaged-embedded-association.pdf",
        b"%PDF-1.7",
        _base(
            b"",
            part=b"3",
            catalog_extra=b"/Names << /EmbeddedFiles << /Names [(ok.txt) 8 0 R] >> >>",
        )
        + files,
    )

    # Optional-content Order: both files declare two OCGs; the clean Order
    # contains both and the damaged nested Order omits the second.
    oc_props = [
        b"<< /Type /OCG /Name (A) >>",
        b"<< /Type /OCG /Name (B) >>",
    ]
    _pdf(
        write,
        "pdfa2b-clean-oc-order.pdf",
        b"%PDF-1.7",
        _base(
            b"",
            catalog_extra=(
                b"/OCProperties << /OCGs [8 0 R 9 0 R] /D << /Name (Default) "
                b"/Order [8 0 R 9 0 R] >> >>"
            ),
        )
        + oc_props,
    )
    _pdf(
        write,
        "pdfa2b-damaged-oc-order.pdf",
        b"%PDF-1.7",
        _base(
            b"",
            catalog_extra=(
                b"/OCProperties << /OCGs [8 0 R 9 0 R] /D << /Name (Default) "
                b"/Order [[8 0 R]] >> >>"
            ),
        )
        + oc_props,
    )
