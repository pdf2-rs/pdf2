"""Generate clean and damaged PDF/A fixtures for wave-20 clause groups.

Groups: output-intent ICC device class (19005-2/3/4 6.2.3), page transparency
blending colour space (6.2.10 / 6.2.9), PDF/A-4 permissions `/UR3`
prohibition (6.1.11), PDF/A-4 output-intent cardinality (6.2.3), and
annotation `/BM` blend modes (6.2.10 / 6.2.9). Each damaged fixture differs
from its clean control only in the defect under test.
"""

from make_pdfa_damaged import _pdf, _stream
from make_pdfa_validation3 import _icc_header
from make_pdfa_validation4 import _base


def make_pdfa_validation11(write):
    # Output-intent ICC profile device class: the clean profile is an output
    # (`prtr`) profile; the damaged one claims to be a scanner (`scnr`).
    header, objects = _base(b"q Q")
    _pdf(write, "pdfa2b-clean-output-intent-class.pdf", header, objects)
    header, objects = _base(b"q Q")
    objects[5] = _stream(
        b"/N 3 /Alternate /DeviceRGB", _icc_header(b"scnr", b"RGB ", 4, 0x30)
    )
    _pdf(write, "pdfa2b-damaged-output-intent-class.pdf", header, objects)

    # Page transparency: the clean page has a PDF/A output intent, so no page
    # /Group is needed; the damaged file's output intent is not `/GTS_PDFA1`
    # and the transparent page has neither /Group nor /CS.
    extgstate = b"<< /Type /ExtGState /ca 0.5 >>"
    resources = b"<< /ExtGState << /GS 8 0 R >> >>"
    header, objects = _base(
        b"q /GS gs Q", resources=resources, extra=[extgstate]
    )
    _pdf(write, "pdfa2b-clean-page-transparency.pdf", header, objects)
    header, objects = _base(
        b"q /GS gs Q", resources=resources, extra=[extgstate]
    )
    objects[4] = objects[4].replace(b"/S /GTS_PDFA1", b"/S /GTS_PDFX")
    _pdf(write, "pdfa2b-damaged-page-transparency.pdf", header, objects)

    # PDF/A-4 permissions: clean permits /DocMDP; damaged also adds /UR3, which
    # PDF/A-4 forbids though PDF/A-2/3 allow it.
    header, objects = _base(b"q Q", part=b"4", header=b"%PDF-2.0")
    objects[0] = objects[0][:-2] + b" /Perms << /DocMDP 8 0 R >> >>"
    objects.append(b"<< /Type /Sig >>")
    _pdf(write, "pdfa4-clean-perms.pdf", header, objects)
    header, objects = _base(b"q Q", part=b"4", header=b"%PDF-2.0")
    objects[0] = (
        objects[0][:-2] + b" /Perms << /DocMDP 8 0 R /UR3 9 0 R >> >>"
    )
    objects.append(b"<< /Type /Sig >>")
    objects.append(b"<< /Type /Sig >>")
    _pdf(write, "pdfa4-damaged-perms.pdf", header, objects)

    # PDF/A-4 output-intent cardinality: the damaged catalog names two PDF/A
    # output intents sharing the same indirect destination profile.
    header, objects = _base(b"q Q", part=b"4", header=b"%PDF-2.0")
    _pdf(write, "pdfa4-clean-output-intent-count.pdf", header, objects)
    header, objects = _base(b"q Q", part=b"4", header=b"%PDF-2.0")
    objects[0] = objects[0].replace(
        b"/OutputIntents [5 0 R]", b"/OutputIntents [5 0 R 8 0 R]"
    )
    objects.append(
        b"<< /Type /OutputIntent /S /GTS_PDFA1 /DestOutputProfile 6 0 R >>"
    )
    _pdf(write, "pdfa4-damaged-output-intent-count.pdf", header, objects)

    # Annotation blend mode: clean /BM is /Normal; damaged names an undefined
    # blend mode. A Link annotation is exempt from the appearance requirement.
    for name, blend in [
        ("pdfa2b-clean-annotation-blend.pdf", b"/Normal"),
        ("pdfa2b-damaged-annotation-blend.pdf", b"/Bogus"),
    ]:
        header, objects = _base(
            b"q Q",
            page_extra=b"/Annots [8 0 R]",
            extra=[
                b"<< /Type /Annot /Subtype /Link /Rect [0 0 10 10] /F 4 /BM "
                + blend
                + b" >>"
            ],
        )
        _pdf(write, name, header, objects)
