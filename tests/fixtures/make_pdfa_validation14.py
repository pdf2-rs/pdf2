"""Generate clean and damaged PDF/A fixtures for wave-23 clause groups.

Groups: outline items (ISO 32000-2 12.3.3), explicit destination arrays
(12.3.2.2), action dictionaries (12.6.2), page transitions (12.4.4) and name
trees (7.9.6). Each damaged fixture differs from its clean control only in
the defects under test.
"""

from make_pdfa_damaged import _pdf
from make_pdfa_validation4 import _base


def _with_catalog_entry(objects, entry):
    objects[0] = objects[0][:-2] + b" " + entry + b" >>"
    return objects


def make_pdfa_validation14(write):
    # Outline items (12.3.3): clean has one titled item under its /Parent;
    # damaged omits /Title on the first item, gives the second a numeric
    # /Title, an unresolved /Parent, a fractional /Count, and a /Next cycle.
    header, objects = _base(
        b"q Q",
        extra=[
            b"<< /Type /Outlines /First 9 0 R /Last 9 0 R /Count 1 >>",
            b"<< /Title (Chapter 1) /Parent 8 0 R >>",
        ],
    )
    _with_catalog_entry(objects, b"/Outlines 8 0 R")
    _pdf(write, "pdfa2b-clean-outline.pdf", header, objects)
    header, objects = _base(
        b"q Q",
        extra=[
            b"<< /Type /Outlines /First 9 0 R /Last 10 0 R /Count 2 >>",
            b"<< /Parent 8 0 R /Next 10 0 R >>",
            b"<< /Title 5 /Parent 42 0 R /Count 1.5 /Next 9 0 R >>",
        ],
    )
    _with_catalog_entry(objects, b"/Outlines 8 0 R")
    _pdf(write, "pdfa2b-damaged-outline.pdf", header, objects)

    # Explicit destinations (12.3.2.2): clean uses a /Dests dictionary and a
    # /Names /Dests tree whose destinations carry valid page references, fit
    # types and argument counts; damaged breaks each one in the dictionary.
    header, objects = _base(
        b"q Q",
        extra=[
            b"<< /Start [3 0 R /Fit] /Zoom [3 0 R /XYZ null null 1] >>",
            b"<< /Dests 10 0 R >>",
            b"<< /Names [(Alpha) [3 0 R /Fit] (Beta) [3 0 R /FitH 10]] >>",
        ],
    )
    _with_catalog_entry(objects, b"/Dests 8 0 R")
    _with_catalog_entry(objects, b"/Names 9 0 R")
    _pdf(write, "pdfa2b-clean-destination.pdf", header, objects)
    header, objects = _base(
        b"q Q",
        extra=[
            b"<< /BadCount [3 0 R /FitH] /BadFit [3 0 R /Fitt] "
            b"/BadFirst [true /Fit] /BadArg [3 0 R /XYZ null null (near)] >>",
        ],
    )
    _with_catalog_entry(objects, b"/Dests 8 0 R")
    _pdf(write, "pdfa2b-damaged-destination.pdf", header, objects)

    # Action dictionaries (12.6.2): clean chained GoTo, URI and Named actions
    # all carry /S and a valid /Next array; damaged omits /S, gives a
    # non-name /S and a /Next that is a number and an array with a non-dict.
    header, objects = _base(
        b"q Q",
        extra=[
            b"<< /S /GoTo /D [3 0 R /Fit] /Next [9 0 R 10 0 R] >>",
            b"<< /S /URI /URI (https://example.invalid/) >>",
            b"<< /S /Named /N /NextPage >>",
        ],
    )
    _with_catalog_entry(objects, b"/OpenAction 8 0 R")
    _pdf(write, "pdfa2b-clean-action.pdf", header, objects)
    header, objects = _base(
        b"q Q",
        extra=[
            b"<< /S /GoTo /D [3 0 R /Fit] /Next [9 0 R 10 0 R 11] >>",
            b"<< /Next 7 >>",
            b"<< /S 5 >>",
        ],
    )
    _with_catalog_entry(objects, b"/OpenAction 8 0 R")
    _pdf(write, "pdfa2b-damaged-action.pdf", header, objects)

    # Page transitions (12.4.4): clean names Split with a positive duration
    # and horizontal direction; damaged names an unknown style, a negative
    # duration and an unknown direction.
    header, objects = _base(
        b"q Q",
        page_extra=b"/Trans << /S /Split /D 1 /Dm /H >>",
    )
    _pdf(write, "pdfa2b-clean-page-transition.pdf", header, objects)
    header, objects = _base(
        b"q Q",
        page_extra=b"/Trans << /S /Zoom /D -1 /Dm /Diagonal >>",
    )
    _pdf(write, "pdfa2b-damaged-page-transition.pdf", header, objects)

    # Name trees (7.9.6): clean has a root /Kids node and a leaf whose
    # /Names keys ascend with its /Limits; damaged breaks key order, has an
    # odd /Names array, a non-text key and a child without /Limits.
    header, objects = _base(
        b"q Q",
        extra=[
            b"<< /Dests 9 0 R >>",
            b"<< /Kids [10 0 R] /Limits [(Alpha) (Beta)] >>",
            b"<< /Limits [(Alpha) (Beta)] "
            b"/Names [(Alpha) [3 0 R /Fit] (Beta) [3 0 R /XYZ null null null]] >>",
        ],
    )
    _with_catalog_entry(objects, b"/Names 8 0 R")
    _pdf(write, "pdfa2b-clean-name-tree.pdf", header, objects)
    header, objects = _base(
        b"q Q",
        extra=[
            b"<< /Dests 9 0 R >>",
            b"<< /Kids [10 0 R 11 0 R 12 0 R] >>",
            b"<< /Limits [(C) (B)] /Names [(C) [3 0 R /Fit] (B) [3 0 R /Fit]] >>",
            b"<< /Names [(D) [3 0 R /Fit] (E)] >>",
            b"<< /Limits [(A) (Z)] /Names [5 [3 0 R /Fit] (F) [3 0 R /Fit]] >>",
        ],
    )
    _with_catalog_entry(objects, b"/Names 8 0 R")
    _pdf(write, "pdfa2b-damaged-name-tree.pdf", header, objects)
