"""Generate clean and damaged fixtures for wave-21 PDF 2.0 conformance checks.

Groups: page-label number trees (ISO 32000-2 12.4.2), sibling form field
names (12.7.3.2), choice-field options (12.7.4.4), stream filter entries
(7.3.8.2) and annotation quadrant points (12.5.6.5). Each damaged fixture
differs from its clean control only in the defect under test.
"""

from make_pdfa_damaged import _pdf, _stream
from make_pdfa_validation4 import _base


def _with_catalog_entry(objects, entry):
    objects[0] = objects[0][:-2] + b" " + entry + b" >>"
    return objects


def make_pdfa_validation12(write):
    # Page labels: clean keys increase (0 then 1) and each label dictionary
    # carries a valid style, positive start and text prefix; damaged repeats
    # key 1, then names an invalid style, start 0 and a numeric prefix.
    header, objects = _base(
        b"q Q",
        extra=[
            b"<< /Nums [0 9 0 R 1 10 0 R] >>",
            b"<< /S /D /P (Cover ) /St 1 >>",
            b"<< /S /r >>",
        ],
    )
    _with_catalog_entry(objects, b"/PageLabels 8 0 R")
    _pdf(write, "pdfa2b-clean-page-labels.pdf", header, objects)
    header, objects = _base(
        b"q Q",
        extra=[
            b"<< /Nums [1 9 0 R 1 10 0 R] >>",
            b"<< /S /D >>",
            b"<< /S /Q /St 0 /P 5 >>",
        ],
    )
    _with_catalog_entry(objects, b"/PageLabels 8 0 R")
    _pdf(write, "pdfa2b-damaged-page-labels.pdf", header, objects)

    # Sibling field names: clean AcroForm fields carry distinct /T values;
    # damaged gives both sibling fields the same partial name `Alpha`.
    def field(name):
        return (
            b"<< /Type /Annot /Subtype /Widget /Rect [0 0 10 10] /F 4 "
            b"/FT /Tx /T (" + name + b") >>"
        )

    header, objects = _base(
        b"q Q",
        extra=[
            b"<< /Fields [9 0 R 10 0 R] >>",
            field(b"Alpha"),
            field(b"Beta"),
        ],
    )
    _with_catalog_entry(objects, b"/AcroForm 8 0 R")
    _pdf(write, "pdfa2b-clean-form-field-name.pdf", header, objects)
    header, objects = _base(
        b"q Q",
        extra=[
            b"<< /Fields [9 0 R 10 0 R] >>",
            field(b"Alpha"),
            field(b"Alpha"),
        ],
    )
    _with_catalog_entry(objects, b"/AcroForm 8 0 R")
    _pdf(write, "pdfa2b-damaged-form-field-name.pdf", header, objects)

    # Choice options: clean lists two text options and an in-range /I; damaged
    # includes a numeric and a three-string option and an out-of-range index.
    header, objects = _base(
        b"q Q",
        extra=[
            b"<< /Fields [9 0 R] >>",
            b"<< /Type /Annot /Subtype /Widget /Rect [0 0 10 10] /F 4 "
            b"/FT /Ch /T (Choice) /Opt [(One) (Two)] /I [1] >>",
        ],
    )
    _with_catalog_entry(objects, b"/AcroForm 8 0 R")
    _pdf(write, "pdfa2b-clean-choice-options.pdf", header, objects)
    header, objects = _base(
        b"q Q",
        extra=[
            b"<< /Fields [9 0 R] >>",
            b"<< /Type /Annot /Subtype /Widget /Rect [0 0 10 10] /F 4 "
            b"/FT /Ch /T (Choice) /Opt [(One) 7 [(a) (b) (c)]] /I [1 5] >>",
        ],
    )
    _with_catalog_entry(objects, b"/AcroForm 8 0 R")
    _pdf(write, "pdfa2b-damaged-choice-options.pdf", header, objects)

    # Stream filters: the clean unreferenced stream names two filters with a
    # matching two-entry /DecodeParms array; the damaged streams have a
    # numeric /Filter and a /DecodeParms array shorter than /Filter.
    header, objects = _base(
        b"q Q",
        extra=[
            _stream(b"/Filter [/ASCIIHexDecode /FlateDecode] /DecodeParms [null << >>]", b"00>"),
        ],
    )
    _pdf(write, "pdfa2b-clean-stream-filter.pdf", header, objects)
    header, objects = _base(
        b"q Q",
        extra=[
            _stream(b"/Filter 7", b"x"),
            _stream(b"/Filter [/FlateDecode /ASCIIHexDecode] /DecodeParms [<< >>]", b"x"),
        ],
    )
    _pdf(write, "pdfa2b-damaged-stream-filter.pdf", header, objects)

    # Annotation quadrant points: the clean Link annotation carries eight
    # numbers (one quadrilateral); the damaged annotations carry seven numbers
    # and an eight-entry array whose last entry is a name.
    header, objects = _base(
        b"q Q",
        page_extra=b"/Annots [8 0 R]",
        extra=[
            b"<< /Type /Annot /Subtype /Link /Rect [0 0 10 10] /F 4 "
            b"/QuadPoints [0 0 10 0 0 10 10 10] >>",
        ],
    )
    _pdf(write, "pdfa2b-clean-annotation-quadpoints.pdf", header, objects)
    header, objects = _base(
        b"q Q",
        page_extra=b"/Annots [8 0 R 9 0 R]",
        extra=[
            b"<< /Type /Annot /Subtype /Link /Rect [0 0 10 10] /F 4 "
            b"/QuadPoints [0 0 10 0 0 10 10] >>",
            b"<< /Type /Annot /Subtype /Link /Rect [0 0 10 10] /F 4 "
            b"/QuadPoints [0 0 10 0 0 10 10 /Bad] >>",
        ],
    )
    _pdf(write, "pdfa2b-damaged-annotation-quadpoints.pdf", header, objects)
