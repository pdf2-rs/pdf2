"""Generate clean and damaged PDF/A fixtures for the wave-26 form-field flag clause.

Group: interactive-form field flags (ISO 32000-2 12.7.3, Tables 227, 229, 231
and 233). The clean fixture sets every flag its field type defines, including a
widget annotation in the page /Annots array and a child field inheriting /FT
from its /Parent; the damaged fixture sets one bit reserved for each type, a
/Ff that is not an integer and one outside the unsigned 32-bit range.
"""

from make_pdfa_damaged import _pdf, _stream
from make_pdfa_validation4 import _base


def _with_catalog_entry(objects, entry):
    objects[0] = objects[0][:-2] + b" " + entry + b" >>"
    return objects


def _with_page_entry(objects, entry):
    objects[2] = objects[2][:-2] + b" " + entry + b" >>"
    return objects


def _field(name, field_type, flags, extra=b""):
    return (
        b"<< /Type /Annot /Subtype /Widget /Rect [0 0 10 10] /F 4 "
        b"/FT /" + field_type + b" /T (" + name + b") /Ff " + flags + extra + b" >>"
    )


def _appearance():
    return _stream(
        b"/Type /XObject /Subtype /Form /BBox [0 0 10 10] /Resources << >>",
        b"",
    )


def make_pdfa_validation17(write):
    # Field flags: clean sets every bit Tables 227/229/231/233 define for its
    # type — a radio button field (15, 16, 26), a text field (13, 14, 21, 23,
    # 24, 25, 26), a choice field with options (18, 19, 20, 22, 23, 27) and a
    # signature field (1, 2, 3) — plus a child widget inheriting /FT /Btn from
    # its /Parent and a page widget carrying the text Multiline bit.
    header, objects = _base(
        b"q Q",
        extra=[
            b"<< /Fields [9 0 R 10 0 R 11 0 R 12 0 R 13 0 R] >>",
            _field(b"Button", b"Btn", b"33603584"),
            _field(b"Text", b"Tx", b"63975424"),
            _field(b"Choice", b"Ch", b"74317824", b" /Opt [(a) (b)] /I [0]"),
            _field(b"Signature", b"Sig", b"7"),
            b"<< /FT /Btn /T (Radio) /Kids [14 0 R] >>",
            b"<< /Type /Annot /Subtype /Widget /Rect [0 0 10 10] /F 4 /Parent 13 0 R"
            b" /T (Kid) /Ff 65536 >>",
            b"<< /Type /Annot /Subtype /Widget /Rect [0 0 10 10] /F 4 /FT /Tx"
            b" /T (Page) /Ff 4096 /AP << /N 16 0 R >> >>",
            _appearance(),
        ],
    )
    _with_catalog_entry(objects, b"/AcroForm 8 0 R")
    _with_page_entry(objects, b"/Annots [15 0 R]")
    _pdf(write, "pdfa2b-clean-form-field-flags.pdf", header, objects)

    # Damaged: one bit reserved for each type (13 for /Btn, 16 for /Tx, 14 for
    # /Ch, 13 for /Sig), a string /Ff, a negative /Ff, a child inheriting /FT
    # /Tx while carrying the button Radio bit, and a page widget with the
    # button Radio bit.
    header, objects = _base(
        b"q Q",
        extra=[
            b"<< /Fields [9 0 R 10 0 R 11 0 R 12 0 R 13 0 R 14 0 R 15 0 R] >>",
            _field(b"Button", b"Btn", b"4096"),
            _field(b"Text", b"Tx", b"32768"),
            _field(b"Choice", b"Ch", b"8192", b" /Opt [(a) (b)] /I [0]"),
            _field(b"Signature", b"Sig", b"4096"),
            _field(b"BadType", b"Tx", b"(yes)"),
            _field(b"BadRange", b"Tx", b"-1"),
            b"<< /FT /Tx /T (Inherited) /Kids [16 0 R] >>",
            b"<< /Type /Annot /Subtype /Widget /Rect [0 0 10 10] /F 4 /Parent 15 0 R"
            b" /T (Child) /Ff 32768 >>",
            b"<< /Type /Annot /Subtype /Widget /Rect [0 0 10 10] /F 4 /FT /Tx"
            b" /T (Page) /Ff 32768 /AP << /N 18 0 R >> >>",
            _appearance(),
        ],
    )
    _with_catalog_entry(objects, b"/AcroForm 8 0 R")
    _with_page_entry(objects, b"/Annots [17 0 R]")
    _pdf(write, "pdfa2b-damaged-form-field-flags.pdf", header, objects)
