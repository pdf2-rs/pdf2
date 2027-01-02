"""Generate clean and damaged PDF/A fixtures for the wave-26 annotation flag
clause (ISO 32000-2 12.5.3, Table 167).

The clean control carries defined /F bits only, including bit 10
(LockedContents) and an indirect /F value; the damaged file sets reserved bits
11, 14, 22 and 23 directly and through an indirect reference.
"""

from make_pdfa_damaged import _pdf
from make_pdfa_validation4 import _base


def _annot(rect, flags):
    return b"<< /Type /Annot /Subtype /Link /Rect " + rect + b" /F " + flags + b" >>"


def make_pdfa_validation26(write):
    # Annotation flags (12.5.3): clean uses Print (bit 3), Print with
    # LockedContents (bit 10), Print with NoZoom and an indirect /F value.
    header, objects = _base(
        b"q Q",
        page_extra=b"/Annots [8 0 R 9 0 R 10 0 R 11 0 R]",
        extra=[
            _annot(b"[0 0 10 10]", b"4"),
            _annot(b"[10 10 20 20]", b"516"),
            _annot(b"[20 20 30 30]", b"12"),
            b"<< /Type /Annot /Subtype /Link /Rect [30 30 40 40] /F 12 0 R >>",
            b"4",
        ],
    )
    _pdf(write, "pdfa2b-clean-annotation-flags.pdf", header, objects)

    # Damaged: every /F keeps Print (bit 3) so only the reserved bits trip, and
    # the last one resolves through an indirect reference.
    header, objects = _base(
        b"q Q",
        page_extra=b"/Annots [8 0 R 9 0 R 10 0 R 11 0 R]",
        extra=[
            _annot(b"[0 0 10 10]", b"8196"),
            _annot(b"[10 10 20 20]", b"1028"),
            _annot(b"[20 20 30 30]", b"2097156"),
            b"<< /Type /Annot /Subtype /Link /Rect [30 30 40 40] /F 12 0 R >>",
            b"4194308",
        ],
    )
    _pdf(write, "pdfa2b-damaged-annotation-flags.pdf", header, objects)
