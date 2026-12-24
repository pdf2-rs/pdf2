"""Generate clean and damaged PDF/A fixtures for wave-25 clause groups.

Groups: annotation borders (ISO 32000-2 12.5.4), annotation colours (12.5.3),
page tab order (7.7.3.3), catalog page layout and page mode (7.7.2) and viewer
preferences (12.2). Each damaged fixture differs from its clean control only in
the defects under test.
"""

from make_pdfa_damaged import _pdf
from make_pdfa_validation4 import _base


def _with_catalog_entry(objects, entry):
    objects[0] = objects[0][:-2] + b" " + entry + b" >>"
    return objects


def _annot(rect, extra):
    return b"<< /Type /Annot /Subtype /Link /Rect " + rect + b" /F 4 " + extra + b" >>"


def make_pdfa_validation15(write):
    # Annotation borders (12.5.4): clean carries a three-number /Border, a
    # legacy /Border with a dash array and a /BS dictionary; damaged breaks the
    # /Border shape and ranges and every /BS entry.
    header, objects = _base(
        b"q Q",
        page_extra=b"/Annots [8 0 R 9 0 R 10 0 R]",
        extra=[
            _annot(b"[0 0 10 10]", b"/Border [1 1 2]"),
            _annot(b"[10 10 20 20]", b"/Border [0 0 1 [3 1.5]]"),
            _annot(b"[20 20 30 30]", b"/BS << /W 2 /S /D /D [3 1] >>"),
        ],
    )
    _pdf(write, "pdfa2b-clean-annotation-border.pdf", header, objects)
    header, objects = _base(
        b"q Q",
        page_extra=b"/Annots [8 0 R 9 0 R 10 0 R 11 0 R 12 0 R 13 0 R]",
        extra=[
            _annot(b"[0 0 10 10]", b"/Border [0 0 -2]"),
            _annot(b"[10 10 20 20]", b"/Border [0 0]"),
            _annot(b"[20 20 30 30]", b"/Border 7"),
            _annot(b"[30 30 40 40]", b"/Border [0 0 1 [3 -1]]"),
            _annot(b"[40 40 50 50]", b"/BS 7"),
            _annot(b"[50 50 60 60]", b"/BS << /W -1 /S /Z /D [3 (bad)] >>"),
        ],
    )
    _pdf(write, "pdfa2b-damaged-annotation-border.pdf", header, objects)

    # Annotation colours (12.5.3): clean uses gray, RGB and CMYK arrays; damaged
    # uses a non-array, an out-of-range component, five components and a
    # non-number entry.
    header, objects = _base(
        b"q Q",
        page_extra=b"/Annots [8 0 R 9 0 R 10 0 R]",
        extra=[
            _annot(b"[0 0 10 10]", b"/C [0.5]"),
            _annot(b"[10 10 20 20]", b"/C [1 0 0]"),
            _annot(b"[20 20 30 30]", b"/C [0 1 0 0]"),
        ],
    )
    _pdf(write, "pdfa2b-clean-annotation-colour.pdf", header, objects)
    header, objects = _base(
        b"q Q",
        page_extra=b"/Annots [8 0 R 9 0 R 10 0 R 11 0 R]",
        extra=[
            _annot(b"[0 0 10 10]", b"/C 5"),
            _annot(b"[10 10 20 20]", b"/C [1.5 0 0]"),
            _annot(b"[20 20 30 30]", b"/C [0 0 0 0 0]"),
            _annot(b"[30 30 40 40]", b"/C [0 (bad) 0]"),
        ],
    )
    _pdf(write, "pdfa2b-damaged-annotation-colour.pdf", header, objects)

    # Page tab order (7.7.3.3): clean names /R; damaged uses an unknown name on
    # page 0 and a non-name value on page 1.
    header, objects = _base(b"q Q", page_extra=b"/Tabs /R")
    _pdf(write, "pdfa2b-clean-page-tabs.pdf", header, objects)
    header, objects = _base(
        b"q Q",
        page_extra=b"/Tabs /X",
        extra=[b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Tabs 5 >>"],
    )
    objects[1] = b"<< /Type /Pages /Kids [3 0 R 8 0 R] /Count 2 >>"
    _pdf(write, "pdfa2b-damaged-page-tabs.pdf", header, objects)

    # Catalog page layout and page mode (7.7.2): clean names a standard layout
    # and mode; damaged names an unknown layout and a non-name mode.
    header, objects = _base(b"q Q")
    _with_catalog_entry(objects, b"/PageLayout /TwoColumnLeft /PageMode /UseOutlines")
    _pdf(write, "pdfa2b-clean-catalog-display.pdf", header, objects)
    header, objects = _base(b"q Q")
    _with_catalog_entry(objects, b"/PageLayout /Grid /PageMode 7")
    _pdf(write, "pdfa2b-damaged-catalog-display.pdf", header, objects)

    # Viewer preferences (12.2): clean exercises the standard enumerations,
    # flags, copy count, print range and enforce list; damaged breaks each.
    header, objects = _base(b"q Q")
    _with_catalog_entry(
        objects,
        b"/ViewerPreferences << /Direction /L2R /PrintScaling /AppDefault "
        b"/Duplex /DuplexFlipLongEdge /NonFullScreenPageMode /UseOutlines "
        b"/ViewArea /MediaBox /PrintClip /TrimBox /HideToolbar true "
        b"/FitWindow false /NumCopies 2 /PrintPageRange [0 1 2 3] "
        b"/Enforce [/PrintScaling /Duplex] >>",
    )
    _pdf(write, "pdfa2b-clean-viewer-preferences.pdf", header, objects)
    header, objects = _base(b"q Q")
    _with_catalog_entry(
        objects,
        b"/ViewerPreferences << /Direction /UpsideDown /PrintScaling /Grow "
        b"/Duplex /Both /NonFullScreenPageMode /Thumbs /ViewArea /Trim "
        b"/FitWindow (yes) /NumCopies 0 /PrintPageRange [0 2 1 1] "
        b"/Enforce [/PrintScaling /Bogus /HideToolbar /HideToolbar] >>",
    )
    _pdf(write, "pdfa2b-damaged-viewer-preferences.pdf", header, objects)
