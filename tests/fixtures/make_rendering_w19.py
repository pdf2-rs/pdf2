"""Wave-19 rendering and text-extraction conformance fixtures.

Three generated pages, each isolating one clause from the wave-19 ledger:

1. `actualtext-nontext.pdf` — an `/ActualText` marked-content sequence around a
   filled rectangle (no text-showing operator inside), 14.9.4: the replacement
   text still extracts, after the line of text that precedes it.
2. `glyph-names-agl.pdf` — a simple font whose `/Differences` names follow the
   Adobe Glyph List algorithm: an underscore-joined ligature `f_f_i`, an
   alternate suffix `A.sc`, `uni20AC`, `u1F600` and the literal `fi` (D.2).
3. `cropbox-clamped.pdf` — a `/CropBox` that extends past its `/MediaBox`
   on every side (14.11.2, Table 30): the rendered page is the media box,
   200x200, not the 350x350 crop box.
"""


def _page(writer, media, content, resources):
    writer.obj(1, b"<< /Type /Catalog /Pages 2 0 R >>")
    writer.obj(2, b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>")
    writer.obj(
        3,
        b"<< /Type /Page /Parent 2 0 R /MediaBox " + media + b" /Contents 4 0 R"
        b" /Resources " + resources + b" >>",
    )
    writer.stream(4, b"", content)


def make_actualtext_nontext(Writer, classic_table, write):
    writer = Writer()
    _page(
        writer,
        b"[0 0 200 50]",
        b"BT /F1 12 Tf 10 30 Td (Visible ) Tj ET "
        b"/Figure << /ActualText (Figure 1) >> BDC 10 10 20 20 re f EMC",
        b"<< /Font << /F1 5 0 R >> >>",
    )
    writer.obj(
        5,
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica"
        b" /Encoding /WinAnsiEncoding >>",
    )
    classic_table(writer.out, writer.offsets, b"/Root 1 0 R", len(writer.out))
    write("actualtext-nontext.pdf", bytes(writer.out))


def make_glyph_names_agl(Writer, classic_table, write):
    writer = Writer()
    _page(
        writer,
        b"[0 0 200 50]",
        b"BT /F1 12 Tf 10 30 Td (ABCDE) Tj ET",
        b"<< /Font << /F1 5 0 R >> >>",
    )
    writer.obj(
        5,
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding <<"
        b" /Type /Encoding /BaseEncoding /WinAnsiEncoding"
        b" /Differences [65 /f_f_i 66 /A.sc 67 /uni20AC 68 /u1F600 69 /fi] >> >>",
    )
    classic_table(writer.out, writer.offsets, b"/Root 1 0 R", len(writer.out))
    write("glyph-names-agl.pdf", bytes(writer.out))


def make_cropbox_clamped(Writer, classic_table, write):
    writer = Writer()
    _page(
        writer,
        b"[0 0 200 200]",
        b"1 0 0 rg 0 0 200 200 re f",
        b"<< >>",
    )
    # The page also carries a CropBox larger than the MediaBox on every side.
    page = writer.out.find(b"3 0 obj")
    assert page != -1
    writer.out = bytearray(
        writer.out.replace(
            b"/MediaBox [0 0 200 200]",
            b"/MediaBox [0 0 200 200] /CropBox [-50 -50 300 300]",
            1,
        )
    )
    # Rebuild object 3's recorded offset after the byte insertion.
    writer.offsets[3] = writer.out.find(b"3 0 obj")
    classic_table(writer.out, writer.offsets, b"/Root 1 0 R", len(writer.out))
    write("cropbox-clamped.pdf", bytes(writer.out))


def make_rendering_w19(Writer, classic_table, write):
    make_actualtext_nontext(Writer, classic_table, write)
    make_glyph_names_agl(Writer, classic_table, write)
    make_cropbox_clamped(Writer, classic_table, write)
