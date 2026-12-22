"""Generate actions.pdf for the link/OpenAction action-type tests.

Called from make_fixtures.py's `__main__`. One page with a link annotation per
action type (`/GoToR`, `/Launch`, `/Thread`, `/Hide`, `/Named`) and a catalog
`/OpenAction` carrying `/Named /NextPage`.
"""


def make_actions(Writer, classic_table, write):
    writer = Writer()
    writer.obj(
        1,
        b"<< /Type /Catalog /Pages 2 0 R /OpenAction 10 0 R >>",
    )
    writer.obj(2, b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>")
    writer.obj(
        3,
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 4 0 R "
        b"/Annots [5 0 R 6 0 R 7 0 R 8 0 R 9 0 R] >>",
    )
    writer.stream(4, b"", b"")
    writer.obj(
        5,
        b"<< /Type /Annot /Subtype /Link /Rect [0 0 10 10] /Contents (remote) /A 11 0 R >>",
    )
    writer.obj(
        6,
        b"<< /Type /Annot /Subtype /Link /Rect [10 0 20 10] /Contents (launch) /A 12 0 R >>",
    )
    writer.obj(
        7,
        b"<< /Type /Annot /Subtype /Link /Rect [20 0 30 10] /Contents (thread) /A 13 0 R >>",
    )
    writer.obj(
        8,
        b"<< /Type /Annot /Subtype /Link /Rect [30 0 40 10] /Contents (fields) /A 14 0 R >>",
    )
    writer.obj(
        9,
        b"<< /Type /Annot /Subtype /Link /Rect [40 0 50 10] /Contents (named) /A 15 0 R >>",
    )
    writer.obj(10, b"<< /S /Named /N /NextPage >>")
    writer.obj(
        11,
        b"<< /S /GoToR /F (remote.pdf) /D [2 /FitH 0] /NewWindow true >>",
    )
    writer.obj(
        12,
        b"<< /S /Launch /F << /Type /Filespec /F (legacy.bin) /UF (launch.bin) >> >>",
    )
    writer.obj(
        13,
        b"<< /S /Thread /F (article.pdf) /D << /Type /Thread /I (thread-7) >> >>",
    )
    writer.obj(
        14,
        b"<< /S /Hide /T [(Field.A) (Field.B)] /H false >>",
    )
    writer.obj(15, b"<< /S /Named /N /LastPage >>")
    classic_table(writer.out, writer.offsets, b"/Root 1 0 R", len(writer.out))
    write("actions.pdf", bytes(writer.out))
