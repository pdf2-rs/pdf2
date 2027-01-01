#!/usr/bin/env python3
"""Generate the hand-built PDF fixtures in this directory.

Run from the repository root:

    python3 tests/fixtures/make_fixtures.py

The fixtures are committed, and `cargo test` never regenerates them: this
script exists so the binary files can be reviewed and rebuilt byte-for-byte.
Every file is a minimal PDF 2.0 document with cross-reference offsets computed
here, so no external PDF tool is involved.
"""

import os
import zlib

HERE = os.path.dirname(os.path.abspath(__file__))

CATALOG = b"<< /Type /Catalog /Pages 2 0 R >>"
PAGES = b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>"
# The font is written inline so the page stays a three-member object stream.
PAGE = (
    b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R"
    b" /Resources << /Font << /F1 << /Type /Font /Subtype /Type1"
    b" /BaseFont /Helvetica /Encoding /WinAnsiEncoding >> >> >> >>"
)
CONTENT = b"BT /F1 24 Tf 72 700 Td (Hello, PDF 2.0) Tj ET"
UPDATED_CONTENT = b"BT /F1 24 Tf 72 700 Td (Hello again) Tj ET"


class Writer:
    """A byte buffer that records object offsets."""

    def __init__(self):
        self.out = bytearray(b"%PDF-2.0\n")
        self.offsets = {}

    def obj(self, number, body):
        self.offsets[number] = len(self.out)
        self.out += b"%d 0 obj\n" % number
        self.out += body
        self.out += b"\nendobj\n"

    def stream(self, number, entries, data, compress=False):
        if compress:
            data = zlib.compress(data)
            entries = entries + b" /Filter /FlateDecode"
        self.obj(
            number,
            b"<< /Length %d %s >>\nstream\n" % (len(data), entries) + data + b"\nendstream",
        )
        return data


def classic_table(out, offsets, trailer_keys, start_at):
    """Append a classic xref table and its trailer; return its offset."""
    xref = len(out)
    out += b"xref\n0 %d\n" % (max(offsets) + 1)
    out += b"0000000000 65535 f \n"
    for number in range(1, max(offsets) + 1):
        out += b"%010d 00000 n \n" % offsets[number]
    out += b"trailer\n<< /Size %d %s >>\n" % (max(offsets) + 1, trailer_keys)
    out += b"startxref\n%d\n" % xref
    out += b"%%EOF\n"
    assert xref == start_at
    return xref


def object_stream(header_objects, first_offsets):
    """Build an /ObjStm body: header pairs then the objects themselves."""
    header = b" ".join(
        b"%d %d" % (number, offset)
        for (number, _), offset in zip(header_objects, first_offsets)
    )
    return header + b"\n"


def write(name, data):
    path = os.path.join(HERE, name)
    with open(path, "wb") as handle:
        handle.write(data)
    print(f"{name}: {len(data)} bytes")


def build_xref_stream_entries(rows, width):
    """rows: list of (type, field2, field3) -> packed big-endian fields."""
    w0, w1, w2 = width
    out = bytearray()
    for kind, a, b in rows:
        out += kind.to_bytes(w0, "big")
        out += a.to_bytes(w1, "big")
        out += b.to_bytes(w2, "big")
    return bytes(out)


W = (1, 4, 2)


def make_xref_stream_pdf():
    """A file whose cross-reference is a single /XRef stream."""
    writer = Writer()
    writer.stream(4, b"/Type /EmbeddedFile", CONTENT)
    content_offset = writer.offsets[4]

    # Objects 1, 2 and 3 live inside object stream 5.
    members = [(1, CATALOG), (2, PAGES), (3, PAGE)]
    header_offsets = []
    body = bytearray()
    for _, payload in members:
        header_offsets.append(len(body))
        body += payload + b" "
    header = b" ".join(
        b"%d %d" % (number, offset)
        for (number, _), offset in zip(members, header_offsets)
    ) + b"\n"
    objstm = header + bytes(body)
    writer.stream(
        5,
        b"/Type /ObjStm /N %d /First %d" % (len(members), len(header)),
        objstm,
        compress=True,
    )

    # The first cross-reference stream covers objects 0..6.
    rows = [(0, 0, 65535)]
    rows += [(2, 5, index) for index in range(3)]
    rows += [(1, content_offset, 0), (1, writer.offsets[5], 0), (1, 0, 0)]
    xref_number = 6
    rows[-1] = (1, len(writer.out), 0)
    data = build_xref_stream_entries(rows, W)
    writer.stream(
        xref_number,
        b"/Type /XRef /Size 7 /W [1 4 2] /Root 1 0 R",
        data,
        compress=True,
    )
    first_xref = writer.offsets[xref_number]
    writer.out += b"startxref\n%d\n%%%%EOF\n" % first_xref
    write("xref-stream.pdf", bytes(writer.out))

    # Incremental update: replace the content stream and add a second xref
    # stream whose /Prev points at the first one.
    writer.stream(4, b"/Type /EmbeddedFile", UPDATED_CONTENT)
    updated_offset = writer.offsets[4]
    rows = [(1, updated_offset, 0), (1, len(writer.out), 0)]
    data = build_xref_stream_entries(rows, W)
    writer.stream(
        7,
        b"/Type /XRef /Size 8 /W [1 4 2] /Index [4 1 7 1] /Prev %d /Root 1 0 R" % first_xref,
        data,
        compress=True,
    )
    writer.out += b"startxref\n%d\n%%%%EOF\n" % writer.offsets[7]
    write("xref-stream-prev.pdf", bytes(writer.out))


HELVETICA = b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>"


def make_classic_twin():
    """The same object graph as xref-stream.pdf, written with a classic table."""
    writer = Writer()
    writer.obj(1, CATALOG)
    writer.obj(2, PAGES)
    writer.obj(3, PAGE)
    writer.stream(4, b"/Type /EmbeddedFile", CONTENT)
    expected = len(writer.out)
    classic_table(writer.out, writer.offsets, b"/Root 1 0 R", start_at=expected)
    write("classic-twin.pdf", bytes(writer.out))


def make_hybrid():
    """A hybrid file: classic table plus /XRefStm hiding objects 1..3."""
    writer = Writer()
    writer.stream(4, b"/Type /EmbeddedFile", CONTENT)
    content_offset = writer.offsets[4]

    members = [(1, CATALOG), (2, PAGES), (3, PAGE)]
    header_offsets = []
    body = bytearray()
    for _, payload in members:
        header_offsets.append(len(body))
        body += payload + b" "
    header = b" ".join(
        b"%d %d" % (number, offset)
        for (number, _), offset in zip(members, header_offsets)
    ) + b"\n"
    objstm = header + bytes(body)
    writer.stream(
        5,
        b"/Type /ObjStm /N %d /First %d" % (len(members), len(header)),
        objstm,
        compress=True,
    )

    # The hidden cross-reference stream only covers the compressed objects.
    rows = [(2, 5, index) for index in range(3)]
    data = build_xref_stream_entries(rows, W)
    writer.stream(
        6,
        b"/Type /XRef /Size 7 /Index [1 3] /W [1 4 2] /Root 1 0 R",
        data,
        compress=True,
    )
    xref_stream_offset = writer.offsets[6]

    # The classic table covers only the plain objects, as in a real hybrid file.
    xref = len(writer.out)
    writer.out += b"xref\n0 1\n0000000000 65535 f \n"
    writer.out += b"4 3\n"
    for number in (4, 5, 6):
        writer.out += b"%010d 00000 n \n" % writer.offsets[number]
    writer.out += b"trailer\n<< /Size 7 /Root 1 0 R /XRefStm %d >>\n" % xref_stream_offset
    writer.out += b"startxref\n%d\n%%%%EOF\n" % xref
    write("hybrid-xref.pdf", bytes(writer.out))


XMP = (
    b'<?xpacket begin="\xef\xbb\xbf" id="W5M0MpCehiHzreSzNTczkc9d"?>'
    b'<x:xmpmeta xmlns:x="adobe:ns:meta/"><rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#"/></x:xmpmeta>'
    b'<?xpacket end="w"?>'
)


def make_page_tree():
    """A three-page tree that exercises every inheritable attribute.

    Root node 2 carries /MediaBox and /Resources; node 3 adds /Rotate 90 for
    its two children; page 5 overrides /MediaBox, page 6 overrides /CropBox,
    page 7 overrides /Rotate. The catalog carries an XMP /Metadata stream.
    """
    writer = Writer()
    writer.obj(1, b"<< /Type /Catalog /Pages 2 0 R /Metadata 9 0 R >>")
    writer.obj(
        2,
        b"<< /Type /Pages /Kids [3 0 R 7 0 R] /Count 3"
        b" /MediaBox [0 0 612 792] /Resources << /Font << /F1 8 0 R >> >> >>",
    )
    writer.obj(
        3,
        b"<< /Type /Pages /Parent 2 0 R /Kids [5 0 R 6 0 R] /Count 2 /Rotate 90 >>",
    )
    writer.obj(
        5,
        b"<< /Type /Page /Parent 3 0 R /MediaBox [0 0 200 300] /Contents 4 0 R >>",
    )
    writer.obj(6, b"<< /Type /Page /Parent 3 0 R /CropBox [10 20 190 280] >>")
    writer.obj(7, b"<< /Type /Page /Parent 2 0 R /Rotate 180 >>")
    writer.obj(8, b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>")
    writer.stream(9, b"/Type /Metadata /Subtype /XML", XMP)
    writer.stream(4, b"/Type /EmbeddedFile", b"BT /F1 18 Tf 20 40 Td (page one) Tj ET")
    offsets = writer.offsets
    xref = len(writer.out)
    writer.out += b"xref\n0 %d\n" % (max(offsets) + 1)
    writer.out += b"0000000000 65535 f \n"
    for number in range(1, max(offsets) + 1):
        writer.out += b"%010d 00000 n \n" % offsets[number]
    writer.out += b"trailer\n<< /Size %d /Root 1 0 R >>\n" % (max(offsets) + 1)
    writer.out += b"startxref\n%d\n%%%%EOF\n" % xref
    write("page-tree.pdf", bytes(writer.out))


TEXT_CONTENT = (
    b"BT\n"
    b"/F1 18 Tf\n"
    b"72 700 Td\n"
    b"(Hello, PDF 2.0) Tj\n"
    b"0 -24 Td\n"
    b"(Second line) Tj\n"
    b"0 -24 Td\n"
    b"[(spaced) -300 (out)] TJ\n"
    b"14 TL\n"
    b"T*\n"
    b"(fourth line) '\n"
    b"ET\n"
    b"BT\n"
    b"/F2 14 Tf\n"
    b"1 0 0 1 72 520 Tm\n"
    b"(A dot) Tj\n"
    b"ET\n"
    b"BT\n"
    b"/F1 12 Tf\n"
    b"1 0 0 1 72 480 Tm\n"
    b"(caf\\351 ok) Tj\n"
    b"ET\n"
)

BULLET_FONT = (
    b"<< /Type /Font /Subtype /Type1 /BaseFont /Symbolish"
    b" /Encoding << /Type /Encoding /BaseEncoding /WinAnsiEncoding"
    b" /Differences [65 /bullet] >> >>"
)


def make_text():
    """A page whose /Contents is uncompressed and exercises the text operators."""
    writer = Writer()
    writer.obj(1, b"<< /Type /Catalog /Pages 2 0 R >>")
    writer.obj(2, b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>")
    writer.obj(
        3,
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792]"
        b" /Contents 4 0 R /Resources << /Font << /F1 5 0 R /F2 6 0 R >> >> >>",
    )
    writer.stream(4, b"/Type /EmbeddedFile", TEXT_CONTENT)
    writer.obj(5, HELVETICA)
    writer.obj(6, BULLET_FONT)
    offsets = writer.offsets
    xref = len(writer.out)
    writer.out += b"xref\n0 %d\n" % (max(offsets) + 1)
    writer.out += b"0000000000 65535 f \n"
    for number in range(1, max(offsets) + 1):
        writer.out += b"%010d 00000 n \n" % offsets[number]
    writer.out += b"trailer\n<< /Size %d /Root 1 0 R >>\n" % (max(offsets) + 1)
    writer.out += b"startxref\n%d\n%%%%EOF\n" % xref
    write("text.pdf", bytes(writer.out))


CLASSIC_CONTENT = b"BT /F1 24 Tf 72 700 Td (Incremental) Tj ET"


def make_classic_xref():
    """A classic table plus an incremental update that repaints page 3.

    The update gives the page a `/Resources` entry for `/F1`, so the content
    stream it points at is interpretable: the first section stays byte-for-byte
    what it always was, which keeps the `/Prev 186` offset valid.
    """
    writer = Writer()
    writer.obj(1, b"<< /Type /Catalog /Pages 2 0 R >>")
    writer.obj(2, b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>")
    writer.obj(3, b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] >>")
    first_xref = len(writer.out)
    writer.out += b"xref\n0 4\n"
    writer.out += b"0000000000 65535 f \n"
    for number in (1, 2, 3):
        writer.out += b"%010d 00000 n \n" % writer.offsets[number]
    writer.out += b"trailer\n<< /Size 4 /Root 1 0 R >>\n"
    writer.out += b"startxref\n%d\n%%%%EOF\n" % first_xref
    assert first_xref == 186, first_xref

    writer.stream(4, b"", CLASSIC_CONTENT)
    writer.obj(
        3,
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R"
        b" /Resources << /Font << /F1 << /Type /Font /Subtype /Type1"
        b" /BaseFont /Helvetica /Encoding /WinAnsiEncoding >> >> >> >>",
    )
    second_xref = len(writer.out)
    writer.out += b"xref\n3 2\n"
    for number in (3, 4):
        writer.out += b"%010d 00000 n \n" % writer.offsets[number]
    writer.out += b"trailer\n<< /Size 5 /Root 1 0 R /Prev %d >>\n" % first_xref
    writer.out += b"startxref\n%d\n%%%%EOF\n" % second_xref
    write("classic-xref.pdf", bytes(writer.out))


PATHS_CONTENT = (
    b"q 1 0 0 rg 20 20 60 60 re f Q\n"
    b"q 0 0 1 rg 100 20 60 60 re 120 40 60 60 re f* Q\n"
    b"q 0 1 0 RG 8 w 20 120 60 40 re S Q\n"
    b"q 0 1 1 rg 20 140 40 40 re W n 0 140 200 40 re f Q\n"
    b"q 0 0 0 rg 1 0 0 1 140 120 cm 0.5 0 0 0.5 0 0 cm 0 0 20 20 re f Q\n"
    b"q 1 0 1 RG 2 w [6 4] 0 d 90 160 m 190 160 l S Q\n"
    b"BT /F1 12 Tf 20 190 Td (text waits for Q7) Tj ET\n"
)


def make_paths():
    """Paths, clips, transforms and dashes, for the pdf2-render golden image."""
    writer = Writer()
    writer.obj(1, b"<< /Type /Catalog /Pages 2 0 R >>")
    writer.obj(2, b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>")
    writer.obj(
        3,
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 4 0 R"
        b" /Resources << /Font << /F1 5 0 R >> >> >>",
    )
    writer.stream(4, b"", PATHS_CONTENT)
    writer.obj(5, HELVETICA)
    offsets = writer.offsets
    xref = len(writer.out)
    writer.out += b"xref\n0 %d\n" % (max(offsets) + 1)
    writer.out += b"0000000000 65535 f \n"
    for number in range(1, max(offsets) + 1):
        writer.out += b"%010d 00000 n \n" % offsets[number]
    writer.out += b"trailer\n<< /Size %d /Root 1 0 R >>\n" % (max(offsets) + 1)
    writer.out += b"startxref\n%d\n%%%%EOF\n" % xref
    write("paths.pdf", bytes(writer.out))


IMAGES_CONTENT = (
    b"q 80 0 0 80 20 20 cm /Im1 Do Q\n"
    b"q 80 0 0 80 110 20 cm /Im2 Do Q\n"
    b"BT /F1 16 Tf 20 150 Td (IMAGES 2026) Tj ET\n"
)


def image_pixels():
    """An 8x8 RGB image: red/green on the top half, blue/white on the bottom."""
    rows = []
    for row in range(8):
        for column in range(8):
            if row < 4:
                rows.extend((255, 0, 0) if column < 4 else (0, 255, 0))
            else:
                rows.extend((0, 0, 255) if column < 4 else (255, 255, 255))
    return bytes(rows)


def make_images():
    """An image XObject drawn twice (nearest and bilinear) plus a text line."""
    writer = Writer()
    writer.obj(1, b"<< /Type /Catalog /Pages 2 0 R >>")
    writer.obj(2, b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>")
    writer.obj(
        3,
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 4 0 R"
        b" /Resources << /XObject << /Im1 5 0 R /Im2 6 0 R >>"
        b" /Font << /F1 7 0 R >> >> >>",
    )
    writer.stream(4, b"", IMAGES_CONTENT)
    image_dict = (
        b"/Type /XObject /Subtype /Image /Width 8 /Height 8"
        b" /ColorSpace /DeviceRGB /BitsPerComponent 8"
    )
    writer.stream(5, image_dict, image_pixels(), compress=True)
    writer.stream(
        6,
        image_dict + b" /Interpolate true",
        image_pixels(),
        compress=True,
    )
    writer.obj(7, HELVETICA)
    offsets = writer.offsets
    xref = len(writer.out)
    writer.out += b"xref\n0 %d\n" % (max(offsets) + 1)
    writer.out += b"0000000000 65535 f \n"
    for number in range(1, max(offsets) + 1):
        writer.out += b"%010d 00000 n \n" % offsets[number]
    writer.out += b"trailer\n<< /Size %d /Root 1 0 R >>\n" % (max(offsets) + 1)
    writer.out += b"startxref\n%d\n%%%%EOF\n" % xref
    write("images.pdf", bytes(writer.out))


BIG_IMAGE_WIDTH = 1600
BIG_IMAGE_HEIGHT = 1200

BIG_IMAGE_CONTENT = b"q 400 0 0 300 0 0 cm /Im1 Do Q\n"


def big_image_pixels():
    """A 1600x1200 packed-RGB test pattern: one colour per column, all rows equal.

    The pixels repeat down the page, so the Flate stream is a fraction of the
    5.8 MB it decodes to: this fixture exists to make the decoder allocate and
    the sampler read a grid of that size, not to weigh the repository down. Its
    columns are three cheap ramps, so a mis-sampled column is visible.
    """
    row = bytearray()
    for column in range(BIG_IMAGE_WIDTH):
        row += bytes(
            (
                column * 255 // BIG_IMAGE_WIDTH,
                (column * 3) % 251,
                (column * 7) % 253,
            )
        )
    return bytes(row) * BIG_IMAGE_HEIGHT


def make_big_inline_image():
    """One 1600x1200 inline image, over the decoded-image cache's floor.

    The same gradient as `big-image.pdf`, but written as an inline image
    (`8.9.7`) inside the page content stream instead of an XObject: inline
    images have no object number, so the cache keys them by content. The
    content stream is stored uncompressed because the inline samples are
    already Flate-coded.
    """
    writer = Writer()
    writer.obj(1, b"<< /Type /Catalog /Pages 2 0 R >>")
    writer.obj(2, b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>")
    writer.obj(
        3,
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 300] /Contents 4 0 R >>",
    )
    content = (
        b"q 400 0 0 300 0 0 cm BI /W %d /H %d /CS /RGB /BPC 8 /F /Fl ID "
        % (BIG_IMAGE_WIDTH, BIG_IMAGE_HEIGHT)
        + zlib.compress(big_image_pixels())
        + b" EI Q\n"
    )
    writer.stream(4, b"", content)
    offsets = writer.offsets
    xref = len(writer.out)
    writer.out += b"xref\n0 %d\n" % (max(offsets) + 1)
    writer.out += b"0000000000 65535 f \n"
    for number in range(1, max(offsets) + 1):
        writer.out += b"%010d 00000 n \n" % offsets[number]
    writer.out += b"trailer\n<< /Size %d /Root 1 0 R >>\n" % (max(offsets) + 1)
    writer.out += b"startxref\n%d\n%%%%EOF\n" % xref
    write("big-inline-image.pdf", bytes(writer.out))


def make_big_image():
    """One 1600x1200 `/FlateDecode` image, over the decoded-image cache's floor.

    Every other image fixture is small enough to be redrawn from scratch on
    every render; this one exists to prove the cache is consulted above
    `IMAGE_CACHE_MIN_DIM` and that a re-render reuses the decoded grid.
    """
    writer = Writer()
    writer.obj(1, b"<< /Type /Catalog /Pages 2 0 R >>")
    writer.obj(2, b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>")
    writer.obj(
        3,
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 300] /Contents 4 0 R"
        b" /Resources << /XObject << /Im1 5 0 R >> >> >>",
    )
    writer.stream(4, b"", BIG_IMAGE_CONTENT)
    image_dict = (
        b"/Type /XObject /Subtype /Image /Width %d /Height %d"
        b" /ColorSpace /DeviceRGB /BitsPerComponent 8"
        % (BIG_IMAGE_WIDTH, BIG_IMAGE_HEIGHT)
    )
    writer.stream(5, image_dict, big_image_pixels(), compress=True)
    offsets = writer.offsets
    xref = len(writer.out)
    writer.out += b"xref\n0 %d\n" % (max(offsets) + 1)
    writer.out += b"0000000000 65535 f \n"
    for number in range(1, max(offsets) + 1):
        writer.out += b"%010d 00000 n \n" % offsets[number]
    writer.out += b"trailer\n<< /Size %d /Root 1 0 R >>\n" % (max(offsets) + 1)
    writer.out += b"startxref\n%d\n%%%%EOF\n" % xref
    write("big-image.pdf", bytes(writer.out))


CALIBRATION_FONT = (
    b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica"
    b" /Encoding /WinAnsiEncoding >>"
)

CALIBRATION_COLOUR = b"".join(
    b"q %s %d %d 40 40 re f Q\n" % (operator, x, y)
    for operator, x, y in (
        (b"0 g", 10, 150),
        (b"0.5 g", 56, 150),
        (b"0.25 g", 102, 150),
        (b"0.75 g", 148, 150),
        (b"1 0 0 rg", 10, 104),
        (b"0 1 0 rg", 56, 104),
        (b"0 0 1 rg", 102, 104),
        (b"0.2 0.4 1 rg", 148, 104),
        (b"1 0 0 0 k", 10, 58),
        (b"0 0 0 0.5 k", 56, 58),
        (b"0 1 1 0 k", 102, 58),
        (b"1 1 0 1 k", 148, 58),
    )
)

# Four cubic Beziers approximating the circle of radius 30 at (250, 230); the
# control-point offset is the usual 0.5522847498 r.
CALIBRATION_CIRCLE = (
    b"280 230 m"
    b" 280 246.56854 266.56854 260 250 260 c"
    b" 233.43146 260 220 246.56854 220 230 c"
    b" 220 213.43146 233.43146 200 250 200 c"
    b" 266.56854 200 280 213.43146 280 230 c h"
)

CALIBRATION_STROKES = (
    b"q 12 w 0 J 40 260 m 140 260 l S Q\n"
    b"q 12 w 1 J 40 230 m 140 230 l S Q\n"
    b"q 12 w 2 J 40 200 m 140 200 l S Q\n"
    b"q 12 w 0 j 20 120 m 80 120 l 80 60 l S Q\n"
    b"q 12 w 2 j 120 120 m 180 120 l 180 60 l S Q\n"
    b"q 1 0 0 rg 20 20 60 60 re 40 40 20 20 re f Q\n"
    b"q 0 0 1 rg 140 20 60 60 re 160 40 20 20 re f* Q\n"
    b"q 1 0 1 RG 4 w [20 10] 5 d 120 160 m 280 160 l S Q\n"
    b"q 0 0.6 0 rg " + CALIBRATION_CIRCLE + b" f Q\n"
)

# A 2x2 RGB checkerboard: red and green on the top row, blue and white below.
CALIBRATION_CHECKER = bytes(
    (255, 0, 0, 0, 255, 0, 0, 0, 255, 255, 255, 255)
)

CALIBRATION_IMAGES = (
    b"q 120 0 0 120 20 20 cm /Chk Do Q\n"
    b"q 120 0 0 120 20 160 cm /Inv Do Q\n"
    b"q 60 0 0 60 160 20 cm /Gray Do Q\n"
    b"q 60 0 0 60 240 20 cm /Idx Do Q\n"
    b"q 0 120 -120 0 280 160 cm /Chk Do Q\n"
)

CALIBRATION_PAGE_BOX = (
    b"q 1 0 0 rg 50 60 20 20 re f Q\n"
    b"q 0 0 1 rg 230 240 20 20 re f Q\n"
)

CALIBRATION_ROTATED = (
    b"q 1 0 0 rg 0 0 100 100 re f Q\n"
    b"q 0 0 1 rg 200 0 100 100 re f Q\n"
)

# Text state persists across `BT`, so every run states the values it relies on.
CALIBRATION_TEXT = (
    b"BT /F1 40 Tf 100 Tz 20 150 Td (HELLO) Tj ET\n"
    b"BT /F1 40 Tf 50 Tz 20 80 Td (HELLO) Tj ET\n"
    b"BT /F1 20 Tf 100 Tz 0 Tw 20 60 Td (A A A) Tj ET\n"
    b"BT /F1 20 Tf 100 Tz 40 Tw 20 20 Td (A A A) Tj ET\n"
)


# /Widths in 1/1000 em, indexed from /FirstChar. The widths page's fonts differ
# only in that table, so their glyph positions are arithmetic.
def calibration_widths(first, last, overrides):
    return b"[" + b" ".join(
        b"%d" % overrides.get(code, 500) for code in range(first, last + 1)
    ) + b"]"


CALIBRATION_WIDTHS_TEXT = (
    b"BT /F1 20 Tf 20 150 Td (I I) Tj ET\n"
    b"BT /F2 20 Tf 20 100 Td (I I) Tj ET\n"
    b"BT /F3 20 Tf 20 50 Td (Z Z) Tj ET\n"
)

CALIBRATION_UNSUPPORTED_TEXT = b"BT /F1 12 Tf 20 100 Td (hi) Tj ET\n"



# A real TrueType program, written here so the embedded-font path has a fixture
# and so a later composite-font fixture has glyphs whose shape is known: `A` is
# a filled box, `B` the same box with a hole, `space` empty. Units per em 1000,
# advance 600.
def truetype_font():
    import struct

    units = 1000
    # Glyphs are the renderer's 5x7 bitmap alphabet, at 100 units per cell, so
    # the pages read as letters instead of anonymous boxes while every pixel is
    # still derivable: `A` and `B` keep a closed hole.
    patterns = {
        "A": [0b01110, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001],
        "B": [0b11110, 0b10001, 0b10001, 0b11110, 0b10001, 0b10001, 0b11110],
        "H": [0b10001, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001],
    }
    cell = 100
    left = 50

    def contours_for(rows):
        contours = []
        for row, bits in enumerate(rows):
            for column in range(5):
                if bits & (0b10000 >> column):
                    x0 = left + column * cell
                    y0 = (6 - row) * cell
                    contours.append(
                        [(x0, y0), (x0 + cell, y0), (x0 + cell, y0 + cell), (x0, y0 + cell)]
                    )
        return contours

    glyphs = [[]] + [contours_for(patterns[name]) for name in ("A", "B")]
    cmap = {0x20: 0, 0x41: 1, 0x42: 2}
    advance = 600

    def glyf_entry(contours):
        if not contours:
            return b""
        points = [point for contour in contours for point in contour]
        xs = [x for x, _ in points]
        ys = [y for _, y in points]
        data = struct.pack(">hhhhh", len(contours), min(xs), min(ys), max(xs), max(ys))
        end = -1
        for contour in contours:
            end += len(contour)
            data += struct.pack(">H", end)
        data += struct.pack(">H", 0)  # no instructions
        data += bytes([0x01]) * len(points)  # on-curve, 16-bit deltas
        previous = 0
        for x, _ in points:
            data += struct.pack(">h", x - previous)
            previous = x
        previous = 0
        for _, y in points:
            data += struct.pack(">h", y - previous)
            previous = y
        padded = data + bytes((-len(data)) % 4)
        return padded

    def checksum(data):
        padded = data + bytes((-len(data)) % 4)
        return sum(struct.unpack(">%dI" % (len(padded) // 4), padded)) & 0xFFFFFFFF

    glyf = b"".join(glyf_entry(contours) for contours in glyphs)
    offsets = []
    position = 0
    for contours in glyphs:
        offsets.append(position)
        position += len(glyf_entry(contours))
    offsets.append(position)
    loca = b"".join(struct.pack(">H", offset // 2) for offset in offsets)

    # cmap format 4: one segment per code plus the mandatory 0xFFFF sentinel.
    codes = sorted(code for code in cmap if cmap[code] != 0)
    segments = len(codes) + 1
    ends = b"".join(struct.pack(">H", code) for code in codes) + struct.pack(">H", 0xFFFF)
    starts = b"".join(struct.pack(">H", code) for code in codes) + struct.pack(">H", 0xFFFF)
    deltas = b"".join(
        struct.pack(">H", (cmap[code] - code) % 0x10000) for code in codes
    ) + struct.pack(">H", 1)
    ranges = b"\x00\x00" * segments
    search = 2 ** (segments.bit_length() - 1) * 2
    subtable_body = ends + b"\x00\x00" + starts + deltas + ranges
    subtable = struct.pack(
        ">HHHHHHH",
        4,
        14 + len(subtable_body),
        0,
        segments * 2,
        search,
        search.bit_length() - 2,
        segments * 2 - search,
    ) + subtable_body
    cmap_table = struct.pack(">HHHHI", 0, 1, 3, 1, 12) + subtable

    hmtx = b"".join(struct.pack(">Hh", advance, 50) for _ in glyphs)
    hhea_fields = [
        0x00010000,  # version
        800, -200, 0,  # ascender, descender, lineGap
        advance,  # advanceWidthMax
        50, 250, 550,  # min left/right side bearing, xMaxExtent
        1, 0, 0,  # caret slope rise/run, caret offset
        0, 0, 0, 0,  # reserved
        0,  # metricDataFormat
        len(glyphs),  # numberOfHMetrics
    ]
    hhea = struct.pack(">I" + "hhh" + "H" + "h" * 11 + "H", *hhea_fields)
    maxp = struct.pack(">IH", 0x00010000, len(glyphs)) + b"\x00\x32" * 13
    head = struct.pack(
        ">IIIIHHQQhhhhHHhhh",
        0x00010000, 0x00010000, 0, 0x5F0F3CF5, 0x000B, units,
        0, 0, -50, -200, 600, 750, 0, 8, 2, 0, 0,
    )
    post = struct.pack(">IIhhIIIII", 0x00030000, 0, -100, 50, 1, 0, 0, 0, 0)
    name = struct.pack(">HHH", 0, 1, 18) + struct.pack(
        ">HHHHHH", 3, 1, 0x0409, 1, len(b"pdf2 fixture"), 0
    ) + b"pdf2 fixture"

    tables = {
        b"cmap": cmap_table,
        b"glyf": glyf,
        b"head": head,
        b"hhea": hhea,
        b"hmtx": hmtx,
        b"loca": loca,
        b"maxp": maxp,
        b"name": name,
        b"post": post,
    }
    tags = sorted(tables)
    count = len(tags)
    search = 2 ** (count.bit_length() - 1) * 16
    header = struct.pack(">IHHHH", 0x00010000, count, search, count.bit_length() - 1, count * 16 - search)
    offset = 12 + count * 16
    directory = b""
    body = b""
    for tag in tags:
        data = tables[tag]
        padded = data + bytes((-len(data)) % 4)
        directory += struct.pack(">4sIII", tag, checksum(data), offset, len(data))
        body += padded
        offset += len(padded)
    font = bytearray(header + directory + body)
    adjustment = (0xB1B0AFBA - checksum(bytes(font))) & 0xFFFFFFFF
    head_at = 12 + count * 16 + sum(
        len(tables[tag]) + (-len(tables[tag]) % 4) for tag in tags[: tags.index(b"head")]
    )
    struct.pack_into(">I", font, head_at + 8, adjustment)
    return bytes(font)


CALIBRATION_EMBEDDED_TEXT = b"BT /F1 40 Tf 20 150 Td (ABA) Tj ET\n"

# Two-byte codes: Identity-H maps code to CID, and /CIDToGIDMap maps CID to glyph
# id. CID 1 is glyph 1 (`A`) and CID 2 is glyph 2 (`B`); page 11 swaps them.
CALIBRATION_CID_TEXT = b"BT /F1 40 Tf 20 150 Td <000100020001> Tj ET\n"


# A tiny TrueType reader, so the book page can be typeset with the font's own
# metrics instead of guessed ones: cmap format 4 for code -> glyph, hmtx for
# advances. The font itself is a Crimson Text subset (OFL), committed beside it.
def truetype_metrics(path):
    import struct

    data = open(path, "rb").read()
    table_count = struct.unpack(">H", data[4:6])[0]
    tables = {}
    for index in range(table_count):
        record = 12 + index * 16
        tag = data[record : record + 4]
        offset, length = struct.unpack(">II", data[record + 8 : record + 16])
        tables[tag] = offset
    units = struct.unpack(">H", data[tables[b"head"] + 18 : tables[b"head"] + 20])[0]
    metrics = struct.unpack(">H", data[tables[b"hhea"] + 34 : tables[b"hhea"] + 36])[0]
    glyphs = struct.unpack(">H", data[tables[b"maxp"] + 4 : tables[b"maxp"] + 6])[0]
    hmtx = tables[b"hmtx"]
    advances = []
    for index in range(metrics):
        advances.append(struct.unpack(">H", data[hmtx + index * 4 : hmtx + index * 4 + 2])[0])
    advances.extend([advances[-1]] * (glyphs - metrics))

    cmap = tables[b"cmap"]
    subtable = None
    for index in range(struct.unpack(">H", data[cmap + 2 : cmap + 4])[0]):
        record = cmap + 4 + index * 8
        platform, encoding, offset = struct.unpack(">HHI", data[record : record + 8])
        if platform == 3 and encoding == 1:
            subtable = cmap + offset
    fmt, _, _, segments_x2 = struct.unpack(">HHHH", data[subtable : subtable + 8])
    assert fmt == 4, fmt
    segments = segments_x2 // 2
    ends_at = subtable + 14
    starts_at = ends_at + segments * 2 + 2
    deltas_at = starts_at + segments * 2
    ranges_at = deltas_at + segments * 2
    mapping = {}
    for segment in range(segments):
        end = struct.unpack(">H", data[ends_at + segment * 2 : ends_at + segment * 2 + 2])[0]
        start = struct.unpack(">H", data[starts_at + segment * 2 : starts_at + segment * 2 + 2])[0]
        delta = struct.unpack(">h", data[deltas_at + segment * 2 : deltas_at + segment * 2 + 2])[0]
        range_offset = struct.unpack(
            ">H", data[ranges_at + segment * 2 : ranges_at + segment * 2 + 2]
        )[0]
        for code in range(start, min(end, 0xFF) + 1):
            if code == 0xFFFF:
                continue
            if range_offset == 0:
                glyph = (code + delta) & 0xFFFF
            else:
                address = ranges_at + segment * 2 + range_offset + (code - start) * 2
                glyph = struct.unpack(">H", data[address : address + 2])[0]
                if glyph:
                    glyph = (glyph + delta) & 0xFFFF
            if glyph:
                mapping[code] = glyph
    return units, mapping, advances


# A page of a book, set in the committed Crimson Text subset: public-domain
# prose, wrapped to the measure with the font's own advances.
BOOK_PARAGRAPHS = [
    "The Time Traveller (for so it will be convenient to speak of him) was "
    "expounding a recondite matter to us. His grey eyes shone and twinkled, and "
    "his usually pale face was flushed and animated. The fire burned brightly, "
    "and the soft radiance of the incandescent lights in the lilies of silver "
    "caught the bubbles that flashed and passed in our glasses.",
    "Our chairs, being his patents, embraced and caressed us rather than "
    "submitted to be sat upon, and there was that luxurious after-dinner "
    "atmosphere when thought runs gracefully free of the trammels of precision.",
    "And he put it to us in this way - marking the points with a lean "
    "forefinger - as we sat and lazily admired his earnestness over this new "
    "paradox (as we thought it) and his fecundity.",
    "\"You must follow me carefully. I shall have to controvert one or two ideas "
    "that are almost universally accepted. The geometry, for instance, they "
    "taught you at school is founded on a misconception.\"",
    "\"Is not that rather a large thing to expect us to begin upon?\" said "
    "Filby, an argumentative person with red hair.",
    "\"I do not mean to ask you to accept anything without reasonable ground for "
    "it. You will soon admit as much as I need from you. You know of course "
    "that a mathematical line, a line of thickness nil, has no real existence.",
]


def make_book():
    """A page of prose in an embedded serif font, for the demo and the goldens."""
    units, mapping, advances = truetype_metrics(
        os.path.join(HERE, "fonts", "CrimsonText-Regular-subset.ttf")
    )
    size = 11.5
    leading = 16.0
    left = 54.0
    top = 520.0
    measure = 420.0 - 2 * left
    font_program = open(
        os.path.join(HERE, "fonts", "CrimsonText-Regular-subset.ttf"), "rb"
    ).read()

    def text_width(text, at_size=size):
        return sum(advances[mapping.get(ord(character), 0)] for character in text) / units * at_size

    def escape(text):
        return text.replace("\\", "\\\\").replace("(", "\\(").replace(")", "\\)")

    paragraphs = []
    for paragraph in BOOK_PARAGRAPHS:
        lines = []
        line = ""
        for word in paragraph.split():
            candidate = word if not line else f"{line} {word}"
            if text_width(candidate) > measure and line:
                lines.append(line)
                line = word
            else:
                line = candidate
        if line:
            lines.append(line)
        paragraphs.append(lines)

    content = bytearray(b"BT\n/F1 %g Tf\n" % size)
    y = top
    for number, lines in enumerate(paragraphs):
        if number > 0:
            y -= leading * 0.7  # a paragraph break, not a full line
        for line in lines:
            content += b"1 0 0 1 %g %g Tm (%s) Tj\n" % (left, y, escape(line).encode("latin-1"))
            y -= leading
    content += b"ET\n"

    writer = Writer()
    writer.obj(1, b"<< /Type /Catalog /Pages 2 0 R >>")
    writer.obj(2, b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>")
    writer.obj(
        3,
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 420 595] /Contents 4 0 R"
        b" /Resources << /Font << /F1 5 0 R >> >> >>",
    )
    writer.stream(4, b"", bytes(content), compress=True)

    first, last = 32, max(mapping)
    widths = [advances[mapping.get(code, 0)] for code in range(first, last + 1)]
    writer.obj(
        5,
        b"<< /Type /Font /Subtype /TrueType /BaseFont /CrimsonText-Regular"
        b" /Encoding /WinAnsiEncoding /FirstChar %d /LastChar %d /Widths [%s]"
        b" /FontDescriptor 6 0 R >>"
        % (first, last, b" ".join(b"%d" % width for width in widths)),
    )
    writer.obj(
        6,
        b"<< /Type /FontDescriptor /FontName /CrimsonText-Regular /Flags 32"
        b" /FontBBox [0 -200 1000 800] /ItalicAngle 0 /Ascent 800 /Descent -200"
        b" /CapHeight 660 /StemV 80 /MissingWidth 500 /FontFile2 7 0 R >>",
    )
    writer.stream(
        7,
        b"/Length1 %d" % len(font_program),
        font_program,
        compress=True,
    )
    offsets = writer.offsets
    xref = len(writer.out)
    writer.out += b"xref\n0 %d\n" % (max(offsets) + 1)
    writer.out += b"0000000000 65535 f \n"
    for number in range(1, max(offsets) + 1):
        writer.out += b"%010d 00000 n \n" % offsets[number]
    writer.out += b"trailer\n<< /Size %d /Root 1 0 R >>\n" % (max(offsets) + 1)
    writer.out += b"startxref\n%d\n%%%%EOF\n" % xref
    write("book.pdf", bytes(writer.out))



CROPBOX_CONTENT = (
    b"q 1 0 0 rg 60 70 30 30 re f Q\n"
    b"q 0 0 1 rg 200 220 30 30 re f Q\n"
    b"q 0 0.6 0 rg 230 60 40 40 re f Q\n"
)


def make_cropbox():
    """A page whose visible box and user unit are not the media box's.

    `/MediaBox [0 0 300 300]` with `/CropBox [50 60 250 260]` and `/UserUnit 2`:
    the raster is the crop box at twice its size (400x400), the origin is the
    crop box's, and the content outside the crop box is not visible.
    """
    writer = Writer()
    writer.obj(1, b"<< /Type /Catalog /Pages 2 0 R >>")
    writer.obj(2, b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>")
    writer.obj(
        3,
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300]"
        b" /CropBox [50 60 250 260] /UserUnit 2 /Contents 4 0 R >>",
    )
    writer.stream(4, b"", CROPBOX_CONTENT)
    offsets = writer.offsets
    xref = len(writer.out)
    writer.out += b"xref\n0 %d\n" % (max(offsets) + 1)
    writer.out += b"0000000000 65535 f \n"
    for number in range(1, max(offsets) + 1):
        writer.out += b"%010d 00000 n \n" % offsets[number]
    writer.out += b"trailer\n<< /Size %d /Root 1 0 R >>\n" % (max(offsets) + 1)
    writer.out += b"startxref\n%d\n%%%%EOF\n" % xref
    write("cropbox.pdf", bytes(writer.out))



def make_generation_edge():
    """A classic table whose free-entry generation is 65536, not 65535.

    Writers exist that put 65536 in the free head's generation field (the
    standard says all-ones, 65535). The value is informational — a free entry is
    never looked up — so a reader clamps it rather than refusing the file. The
    fixture is the corpus edge, reduced to its pattern.
    """
    writer = Writer()
    writer.obj(1, b"<< /Type /Catalog /Pages 2 0 R >>")
    writer.obj(2, b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>")
    writer.obj(3, b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 4 0 R >>")
    writer.stream(4, b"", b"q 1 0 0 rg 10 10 20 20 re f Q")
    offsets = writer.offsets
    xref = len(writer.out)
    writer.out += b"xref\n0 %d\n" % (max(offsets) + 1)
    writer.out += b"0000000000 65536 f \n"
    for number in range(1, max(offsets) + 1):
        writer.out += b"%010d 00000 n \n" % offsets[number]
    writer.out += b"trailer\n<< /Size %d /Root 1 0 R >>\n" % (max(offsets) + 1)
    writer.out += b"startxref\n%d\n%%%%EOF\n" % xref
    write("xref-generation.pdf", bytes(writer.out))



def make_icc():
    """Two `/ICCBased` profiles whose renders must differ (rank 10b's proof).

    Page 1 is a 2×2 image through an sRGB profile, page 2 the same samples
    through a gamma-1.8 grey profile, page 3 the same samples through
    `/DeviceRGB` as the unmanaged control. The assertion is the *difference*
    between the first two renders — the grey profile maps the red sample to
    white and the green and blue samples to black, so the bottom-left sample
    differs from the control's blue, which no fallback can fake.

    The two profiles are small deterministic ICC profiles embedded below (the
    `make_icc_profiles` example that generated them is not committed); the
    samples are red, green, blue and yellow.
    """
    srgb = bytes.fromhex(
        "0000026800000000043000006d6e74725247422058595a2007ea000c000d00020009000461637370000000000000000000000000000000000000000000000000000000000000f6d6000100000000d32d0000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000b7258595a00000108000000146758595a0000011c000000146258595a000001300000001463686164000001440000002c72545243000001700000002067545243000001900000002062545243000001b00000002077747074000001d00000001463696370000001e40000000c64657363000001f00000003e63707274000002300000003658595a200000000000006f94000038ee0000039058595a2000000000000062a50000b790000018de58595a20000000000000249d00000f830000b6be736633320000000000010c4a000005e3fffff32a0000079b0000fd87fffffba2fffffda3000003d80000c094706172610000000000030000000266660000f2a700000d59000013d000000a5b706172610000000000030000000266660000f2a700000d59000013d000000a5b706172610000000000030000000266660000f2a700000d59000013d000000a5b58595a20000000000000f6d6000100000000d32d6369637000000000010d01006d6c756300000000000000010000000c656e5553000000220000001c0073005200470042002000490045004300360031003900360036002d0032002e003100006d6c756300000000000000010000000c656e55530000001a0000001c005000750062006c0069006300200044006f006d00610069006e0000"
    )
    grey = bytes.fromhex(
        "0000013c00000000044000006d6e74724752415958595a2007ea000c000d00020009000461637370000000000000000000000000000000000000000000000000000000000000f6d6000100000000d32d0000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000463686164000000b40000002c6b545243000000e00000000e77747074000000f000000014637072740000010400000036736633320000000000010c4a000005e3fffff32a0000079b0000fd87fffffba2fffffda3000003d80000c09463757276000000000000000101cd000058595a20000000000000f6d6000100000000d32d6d6c756300000000000000010000000c656e55530000001a0000001c005000750062006c0069006300200044006f006d00610069006e0000"
    )
    # Red, green, blue, yellow — the four samples of the 2×2 image.
    samples = bytes([255, 0, 0, 0, 255, 0, 0, 0, 255, 255, 255, 0])
    compressed = zlib.compress(samples)
    writer = Writer()
    writer.obj(1, b"<< /Type /Catalog /Pages 2 0 R >>")
    writer.obj(2, b"<< /Type /Pages /Kids [3 0 R 6 0 R 9 0 R] /Count 3 >>")
    # The two profiles: an sRGB (3-component) and a grey (1-component) profile.
    writer.stream(5, b"/N 3", srgb)
    writer.stream(8, b"/N 1", grey)

    def page(number, contents, image_obj):
        writer.obj(
            number,
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 4 4] /Contents"
            b" %d 0 R /Resources << /XObject << /Im1 %d 0 R >> >> >>"
            % (contents, image_obj),
        )
        writer.stream(contents, b"", b"q 2 0 0 2 0 0 cm /Im1 Do Q")

    def image(number, colour_space):
        writer.stream(
            number,
            b"/Type /XObject /Subtype /Image /Width 2 /Height 2 /ColorSpace"
            b" %s /BitsPerComponent 8 /Filter /FlateDecode" % colour_space,
            compressed,
        )

    # Page 1: sRGB-managed. Page 2: gamma-1.8 grey-managed. Page 3: the control.
    image(11, b"[ /ICCBased 5 0 R ]")
    page(3, 4, 11)
    image(12, b"[ /ICCBased 8 0 R ]")
    page(6, 7, 12)
    image(13, b"/DeviceRGB")
    page(9, 10, 13)
    classic_table(writer.out, writer.offsets, b"/Root 1 0 R", len(writer.out))
    write("icc.pdf", bytes(writer.out))

    from make_output_intent import make_output_intent; make_output_intent(Writer, classic_table, write, srgb, grey)

def make_icc_paint():
    """A *paint* colour space that is `/ICCBased`, and one that cannot be resolved.

    Page 1 is a white fill and a black bar in `[/ICCBased 5 0 R]` with `/N 3`, which
    is the shape the CV's page uses: the array has no alternate and no function, so a
    resolver that assumed the `/Separation` layout reported "a colour space array
    without an alternate" and left the fill at its initial black. Page 2 states an
    `/ICCBased` array whose profile has no `/N` but an `/Alternate`, and page 3 a
    family nothing can name — which must be **reported** (`cs:Cs3`) rather than
    silently painting the previous colour.
    """
    writer = Writer()
    writer.obj(1, b"<< /Type /Catalog /Pages 2 0 R >>")
    writer.obj(2, b"<< /Type /Pages /Kids [3 0 R 6 0 R 9 0 R] /Count 3 >>")
    # A profile is opaque to this renderer: `/N` is all it reads.
    writer.stream(5, b"/N 3 /Alternate /DeviceRGB", b"\x00\x00\x00\x00")
    writer.stream(8, b"/Alternate /DeviceRGB", b"\x00\x00\x00\x00")
    for page, (space, content) in enumerate(
        [
            (b"[ /ICCBased 5 0 R ]", b"/Cs1 cs 1 1 1 sc 0 0 100 100 re f 0 0 0 sc 10 40 80 20 re f"),
            (b"[ /ICCBased 8 0 R ]", b"/Cs2 cs 0 0 0 sc 0 0 100 100 re f"),
            (b"[ /Lab ]", b"/Cs3 cs 1 1 1 sc 0 0 100 100 re f"),
        ]
    ):
        page_object = 3 + page * 3
        content_object = page_object + 1
        writer.obj(
            page_object,
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents "
            + str(content_object).encode()
            + b" 0 R /Resources << /ColorSpace << /Cs"
            + str(page + 1).encode()
            + b" "
            + space
            + b" >> >> >>",
        )
        writer.stream(content_object, b"", content)
    classic_table(writer.out, writer.offsets, b"/Root 1 0 R", len(writer.out))
    write("icc-paint.pdf", bytes(writer.out))


def make_reading_order():
    """Three lines painted bottom, top, middle — reading order is by position.

    A writer may paint a page in any order; the extracted text must follow the
    page, not the paint order. The middle line gets its space from a `TJ`
    adjustment rather than a space glyph, so both sources are covered.
    """
    content = (
        b"BT /F1 12 Tf\n"
        b"1 0 0 1 50 300 Tm (third line) Tj\n"
        b"1 0 0 1 50 400 Tm [(first) -400 (line)] TJ\n"
        b"1 0 0 1 50 350 Tm (second line) Tj\n"
        b"ET\n"
        # A fourth line under a scaled `cm`: page-space bounds must double and shift,
        # which is the CTM case `ADR 0008` exists for.
        b"q 2 0 0 2 20 100 cm BT /F1 12 Tf 1 0 0 1 0 0 Tm (scaled line) Tj ET Q"
    )
    writer = Writer()
    writer.obj(1, b"<< /Type /Catalog /Pages 2 0 R >>")
    writer.obj(2, b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>")
    writer.obj(
        3,
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R "
        b"/Resources << /Font << /F1 5 0 R >> >> >>",
    )
    writer.stream(4, b"", content)
    writer.obj(5, b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>")
    classic_table(writer.out, writer.offsets, b"/Root 1 0 R", len(writer.out))
    write("reading-order.pdf", bytes(writer.out))



TOUNICODE_CMAP = b"""/CIDInit /ProcSet findresource begin
12 dict begin
begincmap
/CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def
/CMapName /Adobe-Identity-UCS def
1 begincodespacerange
<0000> <FFFF>
endcodespacerange
2 beginbfchar
<0003> <0041>
<0004> <0044>
endbfchar
1 beginbfrange
<0010> <0012> [<0061> <0062> <0063>]
endbfrange
1 beginbfrange
<0020> <0022> <0078>
endbfrange
endcmap
CMapName currentdict /CMap defineresource pop
end
end
"""


def make_tounicode():
    """A Type0 page whose text comes only from its `/ToUnicode` CMap.

    The codes are deliberately meaningless (0x0003 has no relation to "A") so
    that text can only come out right through the mapping: two `bfchar` entries,
    a `bfrange` with an array destination and one with a single destination that
    increments. The content stream also carries a code the CMap does not map, so
    a mapping failure cannot hide as a dropped glyph.
    """
    content = (
        b"BT /F1 12 Tf 50 700 Td "
        b"<00030004001000110012002000210022> Tj "
        b"120 0 Td <0003> Tj ET"
    )
    writer = Writer()
    writer.obj(1, b"<< /Type /Catalog /Pages 2 0 R >>")
    writer.obj(2, b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>")
    writer.obj(
        3,
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R "
        b"/Resources << /Font << /F1 5 0 R >> >> >>",
    )
    writer.stream(4, b"", content)
    writer.obj(
        5,
        b"<< /Type /Font /Subtype /Type0 /BaseFont /Helvetica /Encoding /Identity-H "
        b"/DescendantFonts [7 0 R] /ToUnicode 6 0 R >>",
    )
    writer.stream(6, b"", TOUNICODE_CMAP)
    writer.obj(
        7,
        b"<< /Type /Font /Subtype /CIDFontType2 /BaseFont /Helvetica "
        b"/CIDSystemInfo << /Registry (Adobe) /Ordering (Identity) /Supplement 0 >> "
        b"/DW 1000 /W [3 [500 700]] >>",
    )
    classic_table(writer.out, writer.offsets, b"/Root 1 0 R", len(writer.out))
    write("tounicode.pdf", bytes(writer.out))



def make_startxref_hint():
    """A table whose `startxref` points *inside* the table, not at `xref`.

    The corpus file `encrypted-attachment.pdf` does exactly this (offset 2242
    against `xref` at 2223), and refusing it for a bad hint rejects a file that is
    otherwise fine. The reader falls back to the nearest `xref` keyword before the
    hint; this fixture is that pattern without the encryption.
    """
    writer = Writer()
    writer.obj(1, b"<< /Type /Catalog /Pages 2 0 R >>")
    writer.obj(2, b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>")
    writer.obj(
        3,
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 4 0 R "
        b"/Resources << /Font << /F1 5 0 R >> >> >>",
    )
    writer.stream(4, b"", b"BT /F1 12 Tf 10 50 Td (hint) Tj ET")
    writer.obj(5, b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>")
    xref = len(writer.out)
    writer.out += b"xref\n0 %d\n" % (max(writer.offsets) + 1)
    writer.out += b"0000000000 65535 f \n"
    for number in range(1, max(writer.offsets) + 1):
        writer.out += b"%010d 00000 n \n" % writer.offsets[number]
    writer.out += b"trailer\n<< /Size %d /Root 1 0 R >>\n" % (max(writer.offsets) + 1)
    # Deliberately wrong: 19 bytes into the table, which is where a writer that
    # counted the wrong offset lands.
    writer.out += b"startxref\n%d\n%%%%EOF\n" % (xref + 19)
    write("startxref-hint.pdf", bytes(writer.out))



def make_text_mode():
    """Two identical lines, one painted and one in `Tr 3` (invisible).

    The PDF text rendering mode decides whether glyphs are filled, stroked or
    drawn at all; a renderer that ignores it paints text a viewer hides, which is
    how watermarks and OCR layers leak into images.
    """
    content = (
        b"BT /F1 12 Tf\n"
        b"1 0 0 1 20 150 Tm 0 Tr (AB) Tj\n"
        b"1 0 0 1 20 100 Tm 3 Tr (CD) Tj\n"
        b"ET"
    )
    writer = Writer()
    writer.obj(1, b"<< /Type /Catalog /Pages 2 0 R >>")
    writer.obj(2, b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>")
    writer.obj(
        3,
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 4 0 R "
        b"/Resources << /Font << /F1 5 0 R >> >> >>",
    )
    writer.stream(4, b"", content)
    writer.obj(5, b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>")
    classic_table(writer.out, writer.offsets, b"/Root 1 0 R", len(writer.out))
    write("text-mode.pdf", bytes(writer.out))



def make_invisible_ink():
    """A page that paints in the background colour: every operator supported, no ink.

    The fixture for the renderer's honesty rule: a page that ran painting
    operators and produced an empty raster reports `drew-nothing` instead of
    claiming everything was drawn.
    """
    content = b"1 1 1 rg 10 10 180 180 re f\nQ 1 1 1 RG 2 w 30 30 m 150 150 l S\n"
    writer = Writer()
    writer.obj(1, b"<< /Type /Catalog /Pages 2 0 R >>")
    writer.obj(2, b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>")
    writer.obj(3, b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 4 0 R >>")
    writer.stream(4, b"", content)
    classic_table(writer.out, writer.offsets, b"/Root 1 0 R", len(writer.out))
    write("invisible-ink.pdf", bytes(writer.out))




def make_blank_page():
    """Two blank pages: one with an empty content stream, one with none at all.

    Blank by design, so the renderer must not report `drew-nothing` — that note
    is for a page that painted and produced nothing.
    """
    writer = Writer()
    writer.obj(1, b"<< /Type /Catalog /Pages 2 0 R >>")
    writer.obj(
        2,
        b"<< /Type /Pages /Kids [3 0 R 5 0 R] /Count 2 >>",
    )
    writer.obj(3, b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 4 0 R >>")
    writer.stream(4, b"", b"")
    writer.obj(5, b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>")
    classic_table(writer.out, writer.offsets, b"/Root 1 0 R", len(writer.out))
    write("blank-page.pdf", bytes(writer.out))



def make_forms():
    """Four form XObjects, each proving one rule of 8.10.

    - `/F1` carries a `/Matrix` that scales by two and translates to (20, 20), so
      its red square lands where the matrix says and nowhere else.
    - `/F2` has a 40 × 40 `/BBox` but paints 120 × 120, so the overflow must be
      clipped by the box rather than by the canvas.
    - `/F3` has **no** `/Resources` of its own and draws `/Inner`, which lives in
      the page's XObject dictionary: resource inheritance, proved by ink.
    - `/F4` draws `/Deep`, which is a form drawing a form.
    """
    page_content = b"/F1 Do\nq 1 0 0 1 0 0 cm /F2 Do Q\n/F3 Do\n/F4 Do\n"
    writer = Writer()
    writer.obj(1, b"<< /Type /Catalog /Pages 2 0 R >>")
    writer.obj(2, b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>")
    writer.obj(
        3,
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 4 0 R "
        b"/Resources << /XObject << /F1 5 0 R /F2 6 0 R /F3 7 0 R /F4 8 0 R "
        b"/Inner 9 0 R /Deep 10 0 R >> >> >>",
    )
    writer.stream(4, b"", page_content)
    writer.stream(
        5,
        b"/Type /XObject /Subtype /Form /BBox [0 0 50 50] /Matrix [2 0 0 2 20 20]",
        b"1 0 0 rg 0 0 25 25 re f",
    )
    writer.stream(
        6,
        b"/Type /XObject /Subtype /Form /BBox [0 0 40 40]",
        b"0 1 0 rg 0 0 120 120 re f",
    )
    # No /Resources entry: the page's dictionary has to be inherited.
    writer.stream(7, b"/Type /XObject /Subtype /Form /BBox [0 0 200 200]", b"/Inner Do")
    writer.stream(8, b"/Type /XObject /Subtype /Form /BBox [0 0 200 200]", b"/Deep Do")
    writer.stream(
        9,
        b"/Type /XObject /Subtype /Form /BBox [0 0 20 20] /Matrix [1 0 0 1 150 150]",
        b"1 0 1 rg 0 0 20 20 re f",
    )
    writer.stream(
        10,
        b"/Type /XObject /Subtype /Form /BBox [0 0 20 20] /Matrix [1 0 0 1 100 20]",
        b"0 0 1 rg 0 0 20 20 re f",
    )
    classic_table(writer.out, writer.offsets, b"/Root 1 0 R", len(writer.out))
    write("forms.pdf", bytes(writer.out))


def make_forms_fill():
    """A form whose fields can be filled and re-read (rank 12's write side).

    The text field lives at `Name.First`: a `/Kids` node (object 5) carrying
    `/FT` and `/DA` on the parent, with a child (object 6) that carries neither
    and inherits both — the inheritance `12.7.3` requires, which a plan reading
    `/FT` only from the leaf fails. The checkbox `Agree` carries
    `/AP /N << /Off … /On … >>` with `/Off` first, so the no-`/AS` fallback
    shows `/Off` and filling to `/On` is a visible change. The `Sig` field
    `Seal` must be refused, not filled. The `/AcroForm` is indirect (object 12)
    because an overlay write replaces it.
    """
    writer = Writer()
    writer.obj(1, b"<< /Type /Catalog /Pages 2 0 R /AcroForm 12 0 R >>")
    writer.obj(2, b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>")
    writer.obj(
        3,
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 4 0 R "
        b"/Annots [11 0 R 7 0 R 15 0 R 16 0 R 17 0 R] >>",
    )
    writer.stream(4, b"", b"")
    # The text field's parent: /FT and /DA live here, the child inherits them.
    writer.obj(
        5,
        b"<< /T /Name /FT /Tx /DA (/Helv 12 Tf 0 g) /Kids [6 0 R] >>",
    )
    # The leaf: /T /First only — no /FT, no /DA, no /V; all inherited.
    writer.obj(6, b"<< /T /First /Parent 5 0 R /V () /Widget 11 0 R >>")
    # The checkbox: its own dictionary is the field and the widget at once.
    writer.obj(
        7,
        b"<< /T /Agree /Type /Annot /Subtype /Widget /FT /Btn /Ff 65536 /V /Off "
        b"/Rect [20 40 60 80] /AP << /N << /Off 9 0 R /On 8 0 R >> >> "
        b"/MK << /CA (/Off) /RC (/Off) >> >>",
    )
    # /On paints green, /Off grey: the fill changes the pixel, proving /AS.
    writer.stream(8, b"/Type /XObject /Subtype /Form /BBox [0 0 40 40]", b"0 1 0 rg 0 0 40 40 re f")
    writer.stream(9, b"/Type /XObject /Subtype /Form /BBox [0 0 40 40]", b"0.5 0.5 0.5 rg 0 0 40 40 re f")
    # The signature field: no /Kids, its own dictionary is the field.
    writer.obj(10, b"<< /T /Seal /FT /Sig /V () >>")
    # The text field's widget, linked back from the field by /Widget.
    writer.obj(
        11,
        b"<< /Type /Annot /Subtype /Widget /Parent 6 0 R /Rect [20 140 180 160] "
        b"/FT /Tx /DA (/Helv 12 Tf 0 g) >>",
    )
    # The interactive form dictionary, indirect so an overlay write replaces it.
    # Its /DR font is the resource /DA names; /Helv points at Helvetica so a
    # regenerated appearance draws real outlines. `Bare` has no /DA at all and
    # keeps the /NeedAppearances hand-off rather than regenerating.
    writer.obj(13, b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>")
    writer.obj(14, b"<< /T /Bare /FT /Tx /V () >>")
    # A multi-line text field (/Ff bit 12) whose appearance wraps lines.
    writer.obj(
        15,
        b"<< /Type /Annot /Subtype /Widget /T /Notes /FT /Tx /Ff 4096 /V () "
        b"/Rect [20 90 180 130] /DA (/Helv 10 Tf 0 g) >>",
    )
    # A 6-cell comb text field (/Ff bit 24 + /MaxLen).
    writer.obj(
        16,
        b"<< /Type /Annot /Subtype /Widget /T /Code /FT /Tx /Ff 16777216 /MaxLen 6 "
        b"/V () /Rect [70 55 180 80] /DA (/Helv 12 Tf 0 g) >>",
    )
    # A combo choice whose /Opt pairs export and display strings.
    writer.obj(
        17,
        b"<< /Type /Annot /Subtype /Widget /T /Choice /FT /Ch /Ff 131072 /V () "
        b"/Opt [[(alpha) (Alpha display)] (Beta)] /Rect [20 10 180 30] "
        b"/DA (/Helv 12 Tf 0 g) >>",
    )
    writer.obj(
        12,
        b"<< /Fields [5 0 R 7 0 R 10 0 R 14 0 R 15 0 R 16 0 R 17 0 R] "
        b"/DA (/Helv 10 Tf 0 g) /DR << /Font << /Helv 13 0 R >> >> >>",
    )
    classic_table(writer.out, writer.offsets, b"/Root 1 0 R", len(writer.out))
    write("forms-fill.pdf", bytes(writer.out))


def make_form_cycle():
    """A form that draws itself: the depth cap must report it, not follow it."""
    writer = Writer()
    writer.obj(1, b"<< /Type /Catalog /Pages 2 0 R >>")
    writer.obj(2, b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>")
    writer.obj(
        3,
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 4 0 R "
        b"/Resources << /XObject << /Loop 5 0 R >> >> >>",
    )
    writer.stream(4, b"", b"/Loop Do")
    writer.stream(
        5,
        b"/Type /XObject /Subtype /Form /BBox [0 0 100 100]",
        b"0 0 1 rg 0 0 10 10 re f /Loop Do",
    )
    classic_table(writer.out, writer.offsets, b"/Root 1 0 R", len(writer.out))
    write("form-cycle.pdf", bytes(writer.out))



def make_annotations():
    """A page whose only content is annotation appearance streams.

    This is the shape that made 25 of the 49 silent-blank sample pages blank: an
    empty `/Contents` and everything visible inside `/Annots → /AP → /N`. Three
    annotations, each proving one rule of 12.5.5:

    - a square whose appearance has `/BBox [0 0 10 10]` and `/Matrix [2 0 0 2 0 0]`
      painting a 5 × 5 red square — the transformed box is what maps onto `/Rect`;
    - a widget whose `/AP /N` is a *dictionary* keyed by `/AS`, with `/On` green
      and `/Off` grey, so the state selection is visible;
    - a hidden one (`/F 2`) painting blue where nothing may appear.
    """
    writer = Writer()
    writer.obj(1, b"<< /Type /Catalog /Pages 2 0 R >>")
    writer.obj(2, b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>")
    writer.obj(
        3,
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 4 0 R "
        b"/Annots [10 0 R 11 0 R 12 0 R] >>",
    )
    writer.stream(4, b"", b"")
    writer.stream(
        5,
        b"/Type /XObject /Subtype /Form /BBox [0 0 10 10] /Matrix [2 0 0 2 0 0]",
        b"1 0 0 rg 0 0 5 5 re f",
    )
    writer.stream(
        6,
        b"/Type /XObject /Subtype /Form /BBox [0 0 50 50]",
        b"0 1 0 rg 0 0 50 50 re f",
    )
    writer.stream(
        7,
        b"/Type /XObject /Subtype /Form /BBox [0 0 50 50]",
        b"0.5 0.5 0.5 rg 0 0 50 50 re f",
    )
    writer.stream(
        8,
        b"/Type /XObject /Subtype /Form /BBox [0 0 50 50]",
        b"0 0 1 rg 0 0 50 50 re f",
    )
    writer.obj(9, b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>")
    writer.obj(
        10,
        b"<< /Type /Annot /Subtype /Square /Rect [50 50 100 100] /F 4 /AP << /N 5 0 R >> >>",
    )
    writer.obj(
        11,
        b"<< /Type /Annot /Subtype /Widget /Rect [120 50 170 100] /F 4 /AS /On "
        b"/AP << /N << /On 6 0 R /Off 7 0 R >> >> >>",
    )
    writer.obj(
        12,
        b"<< /Type /Annot /Subtype /Square /Rect [50 120 100 170] /F 2 /AP << /N 8 0 R >> >>",
    )
    classic_table(writer.out, writer.offsets, b"/Root 1 0 R", len(writer.out))
    write("annotations.pdf", bytes(writer.out))



def make_alpha():
    """`/ExtGState` constant alpha, with known arithmetic.

    50 % red over white is (255, 128, 128) — the canvas blends
    `source·alpha + destination·(1-alpha)`, so the number is checkable rather than
    "looks pinker". Three states: fill alpha, stroke alpha, and one that only
    sets a dash and a line width.
    """
    content = (
        b"q /GSFill gs 1 0 0 rg 20 20 60 60 re f Q\n"
        b"q 1 0 0 rg 120 20 60 60 re f Q\n"
        b"q /GSStroke gs 0 0 1 RG 4 w 20 120 m 180 120 l S Q\n"
        b"q /GSDash gs 0 0 0 RG 6 w 20 160 m 180 160 l S Q\n"
    )
    writer = Writer()
    writer.obj(1, b"<< /Type /Catalog /Pages 2 0 R >>")
    writer.obj(2, b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>")
    writer.obj(
        3,
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 4 0 R "
        b"/Resources << /ExtGState << /GSFill 5 0 R /GSStroke 6 0 R /GSDash 7 0 R >> >> >>",
    )
    writer.stream(4, b"", content)
    writer.obj(5, b"<< /Type /ExtGState /ca 0.5 /CA 1 /BM /Normal >>")
    writer.obj(6, b"<< /Type /ExtGState /ca 1 /CA 0.5 >>")
    writer.obj(7, b"<< /Type /ExtGState /LW 6 /LC 0 /LJ 1 /ML 4 /D [[12 12] 0] >>")
    classic_table(writer.out, writer.offsets, b"/Root 1 0 R", len(writer.out))
    write("alpha.pdf", bytes(writer.out))



def make_soft_mask():
    """A luminosity `/SMask` on one page and an `/Alpha` one on the next.

    The mask's `/G` form paints the right half white, so the magenta square only
    shows where the mask is white — luminance 0 hides, white shows. Page 2 asks
    for `/S /Alpha`: `/G` renders onto a transparent canvas and its accumulated
    alpha masks the square the same way.
    """
    writer = Writer()
    writer.obj(1, b"<< /Type /Catalog /Pages 2 0 R >>")
    writer.obj(
        2,
        b"<< /Type /Pages /Kids [3 0 R 7 0 R] /Count 2 >>",
    )
    writer.obj(
        3,
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 4 0 R "
        b"/Resources << /ExtGState << /GS1 5 0 R >> /XObject << /G 6 0 R >> >> >>",
    )
    writer.stream(4, b"", b"q /GS1 gs 1 0 1 rg 20 20 160 160 re f Q")
    writer.obj(
        5,
        b"<< /Type /ExtGState /SMask << /S /Luminosity /G 6 0 R >> >>",
    )
    writer.stream(
        6,
        b"/Type /XObject /Subtype /Form /BBox [0 0 200 200] "
        b"/Group << /S /Transparency /CS /DeviceGray >>",
        b"1 g 100 0 100 200 re f",
    )
    writer.obj(
        7,
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 8 0 R "
        b"/Resources << /ExtGState << /GS2 9 0 R >> /XObject << /G 6 0 R >> >> >>",
    )
    writer.stream(8, b"", b"q /GS2 gs 1 0 1 rg 20 20 160 160 re f Q")
    writer.obj(
        9,
        b"<< /Type /ExtGState /SMask << /S /Alpha /G 6 0 R >> >>",
    )
    classic_table(writer.out, writer.offsets, b"/Root 1 0 R", len(writer.out))
    write("soft-mask.pdf", bytes(writer.out))



def make_image_soft_mask():
    """An image XObject whose own `/SMask` hides its right half.

    The colour image is solid magenta; its `/SMask` is a `/DeviceGray` image
    that is white over the left four columns and black over the right four, so
    only the left half of the magenta paints (8.9.5.3). A reader that ignored
    the image-level mask would paint the whole square, which is what the pixel
    assertions below catch.
    """
    writer = Writer()
    writer.obj(1, b"<< /Type /Catalog /Pages 2 0 R >>")
    writer.obj(2, b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>")
    writer.obj(
        3,
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 4 0 R"
        b" /Resources << /XObject << /Im 5 0 R >> >> >>",
    )
    # Place the 8x8 image across the whole 200x200 page so each source column
    # is 25 device pixels wide: columns 0-3 (left) show, 4-7 (right) are masked.
    writer.stream(4, b"", b"q 200 0 0 200 0 0 cm /Im Do Q")
    colour = b"/Type /XObject /Subtype /Image /Width 8 /Height 8"
    colour += b" /ColorSpace /DeviceRGB /BitsPerComponent 8 /SMask 6 0 R"
    magenta = bytes(component for _ in range(8 * 8) for component in (255, 0, 255))
    writer.stream(5, colour, magenta, compress=True)
    # The mask: white (255) over the left four columns, black (0) over the rest.
    mask_rows = []
    for _ in range(8):
        for column in range(8):
            mask_rows.extend((255,) if column < 4 else (0,))
    mask_dict = (
        b"/Type /XObject /Subtype /Image /Width 8 /Height 8"
        b" /ColorSpace /DeviceGray /BitsPerComponent 8"
    )
    writer.stream(6, mask_dict, bytes(mask_rows), compress=True)
    classic_table(writer.out, writer.offsets, b"/Root 1 0 R", len(writer.out))
    write("image-soft-mask.pdf", bytes(writer.out))


def make_blend_modes():
    """Sixteen cells, one per `/BM` mode, over a 50 % grey backdrop.

    The source colour is `(0.8, 0.2, 0.4)`, so several results follow by
    arithmetic: Multiply gives `(0.4, 0.1, 0.2)`, Screen `(0.9, 0.6, 0.7)`,
    Difference `(0.3, 0.3, 0.1)`, Darken and Lighten the per-channel extremes.
    """
    modes = [
        "Normal", "Multiply", "Screen", "Overlay",
        "Darken", "Lighten", "ColorDodge", "ColorBurn",
        "HardLight", "SoftLight", "Difference", "Exclusion",
        "Hue", "Saturation", "Color", "Luminosity",
    ]
    writer = Writer()
    writer.obj(1, b"<< /Type /Catalog /Pages 2 0 R >>")
    writer.obj(2, b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>")
    resources = b" /Resources << /ExtGState << "
    for index, mode in enumerate(modes):
        resources += b"/GS%d %d 0 R " % (index, 5 + index)
    resources += b">> >>"
    writer.obj(
        3,
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 4 0 R" + resources + b" >>",
    )
    content = b"0.5 g 0 0 200 200 re f\n"
    for index, _ in enumerate(modes):
        column = index % 4
        row = index // 4
        x = 10 + column * 45
        y = 200 - (10 + row * 45) - 40
        content += b"q /GS%d gs 0.8 0.2 0.4 rg %d %d 40 40 re f Q\n" % (index, x, y)
    writer.stream(4, b"", content)
    for index, mode in enumerate(modes):
        writer.obj(5 + index, b"<< /Type /ExtGState /BM /%s >>" % mode.encode())
    classic_table(writer.out, writer.offsets, b"/Root 1 0 R", len(writer.out))
    write("blend-modes.pdf", bytes(writer.out))



def make_shading():
    """Two gradient pages whose colours follow from arithmetic.

    Page 1 is axial from red at x = 0 to blue at x = 200, so the middle is half of
    each. Page 2 is radial from yellow at the centre to black at radius 80 with
    `/Extend [false false]`, so outside the circle is untouched.
    """
    writer = Writer()
    writer.obj(1, b"<< /Type /Catalog /Pages 2 0 R >>")
    writer.obj(
        2,
        b"<< /Type /Pages /Kids [3 0 R 7 0 R] /Count 2 >>",
    )
    writer.obj(
        3,
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 4 0 R "
        b"/Resources << /Shading << /S1 5 0 R >> >> >>",
    )
    writer.stream(4, b"", b"/S1 sh")
    writer.obj(
        5,
        b"<< /ShadingType 2 /ColorSpace /DeviceRGB /Coords [0 0 200 0] "
        b"/Function 6 0 R /Extend [true true] >>",
    )
    writer.obj(
        6,
        b"<< /FunctionType 2 /Domain [0 1] /C0 [1 0 0] /C1 [0 0 1] /N 1 >>",
    )
    writer.obj(
        7,
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 8 0 R "
        b"/Resources << /Shading << /S2 9 0 R >> >> >>",
    )
    writer.stream(8, b"", b"/S2 sh")
    writer.obj(
        9,
        b"<< /ShadingType 3 /ColorSpace /DeviceRGB /Coords [100 100 0 100 100 80] "
        b"/Function 10 0 R /Extend [false false] >>",
    )
    writer.obj(
        10,
        b"<< /FunctionType 2 /Domain [0 1] /C0 [1 1 0] /C1 [0 0 0] /N 1 >>",
    )
    classic_table(writer.out, writer.offsets, b"/Root 1 0 R", len(writer.out))
    write("shading.pdf", bytes(writer.out))


def pack_bits(bits):
    """Pack `(value, width)` pairs big-endian into bytes, padding the last."""
    out = bytearray()
    accumulator = 0
    held = 0
    for value, width in bits:
        accumulator = (accumulator << width) | (value & ((1 << width) - 1))
        held += width
        while held >= 8:
            held -= 8
            out.append((accumulator >> held) & 0xFF)
    if held:
        out.append((accumulator << (8 - held)) & 0xFF)
    return bytes(out)


def make_mesh_shading():
    """Mesh shadings (`/ShadingType` 4–7) whose pixels follow from arithmetic.

    Page 1 is a type-4 triangle mesh: two triangles sharing an edge, the
    corners red, green and blue, so the shared edge's midpoint is a 50/50
    blend no flat fill can produce. Page 2 is a type-5 lattice, 3 × 3 vertices
    of red, green, blue and yellow. Pages 3 and 4 are a type-6 Coons patch and
    a type-7 tensor patch whose four corners are those colours, so the centre
    is their average. Page 5 is a truncated type-4 stream, which must keep the
    `sh` report.

    Coordinates are 8-bit and carry no `/Decode`, so the decoder maps them onto
    0..1; each shading's `/Matrix [255 0 0 255 0 0]` scales them back into the
    0..255 user space the page's 200 × 200 box and the assertions use.
    """
    writer = Writer()
    writer.obj(1, b"<< /Type /Catalog /Pages 2 0 R >>")
    writer.obj(
        2,
        b"<< /Type /Pages /Kids [3 0 R 6 0 R 9 0 R 12 0 R 15 0 R] /Count 5 >>",
    )

    def page(number, content_number, shading_number):
        writer.obj(
            number,
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents"
            b" %d 0 R /Resources << /Shading << /S %d 0 R >> >> >>"
            % (content_number, shading_number),
        )
        writer.stream(content_number, b"", b"/S sh")

    def mesh(number, entries, bits):
        data = pack_bits(bits)
        writer.stream(number, entries + b" /Matrix [255 0 0 255 0 0]", data)

    # --- Page 1: type 4, two triangles sharing an edge -----------------------
    # Triangle 1: (10, 10) red, (190, 10) green, (10, 190) blue. Triangle 2
    # continues on side vac (flag 1): (190, 190) yellow. The shared edge runs
    # (190, 10)–(10, 190); its midpoint is half green, half blue.
    bits = []
    put = lambda value, width: bits.append((value, width))
    for flag, point, colour in [
        (0, (10, 10), (255, 0, 0)),
        (0, (190, 10), (0, 255, 0)),
        (0, (10, 190), (0, 0, 255)),
        (1, (190, 190), (255, 255, 0)),
    ]:
        put(flag, 2)
        put(point[0], 8)
        put(point[1], 8)
        put(colour[0], 8)
        put(colour[1], 8)
        put(colour[2], 8)
    page(3, 4, 5)
    mesh(
        5,
        b"/ShadingType 4 /ColorSpace /DeviceRGB /BitsPerCoordinate 8"
        b" /BitsPerComponent 8 /BitsPerFlag 2",
        bits,
    )

    # --- Page 2: type 5 lattice, 3 x 3 ---------------------------------------
    # Rows from the top (y grows upwards in the mesh, the page flips it): the
    # top row is red, red, green; the middle red, green, blue; the bottom green,
    # blue, yellow. The centre vertex is green, so the centre pixel is green.
    bits = []
    for row, colour_row in [
        (
            [(10, 190), (100, 190), (190, 190)],
            [(255, 0, 0), (255, 0, 0), (0, 255, 0)],
        ),
        (
            [(10, 100), (100, 100), (190, 100)],
            [(255, 0, 0), (0, 255, 0), (0, 0, 255)],
        ),
        (
            [(10, 10), (100, 10), (190, 10)],
            [(0, 255, 0), (0, 0, 255), (255, 255, 0)],
        ),
    ]:
        for (x, y), colour in zip(row, colour_row):
            put(x, 8)
            put(y, 8)
            put(colour[0], 8)
            put(colour[1], 8)
            put(colour[2], 8)
    page(6, 7, 8)
    mesh(
        8,
        b"/ShadingType 5 /ColorSpace /DeviceRGB /VerticesPerRow 3"
        b" /BitsPerCoordinate 8 /BitsPerComponent 8",
        bits,
    )

    # --- Page 3: type 6 Coons patch ------------------------------------------
    # The four corners are red, green, blue and yellow; the eight edge handles
    # sit on the edges so the surface fills the square. The centre is the
    # average of the four corners within the subdivision's tolerance.
    bits = [(0, 2)]
    for point in [
        (10, 10), (70, 10), (130, 10), (190, 10),
        (10, 70), (10, 130),
        (190, 70), (190, 130),
        (10, 190), (70, 190), (130, 190), (190, 190),
    ]:
        put(point[0], 8)
        put(point[1], 8)
    for colour in [(255, 0, 0), (0, 255, 0), (0, 0, 255), (255, 255, 0)]:
        put(colour[0], 8)
        put(colour[1], 8)
        put(colour[2], 8)
    page(9, 10, 11)
    mesh(
        11,
        b"/ShadingType 6 /ColorSpace /DeviceRGB /BitsPerCoordinate 8"
        b" /BitsPerComponent 8 /BitsPerFlag 2",
        bits,
    )

    # --- Page 4: type 7 tensor patch -----------------------------------------
    # Sixteen control points, four per row; the same four corner colours.
    bits = [(0, 2)]
    for row in [
        [(10, 10), (70, 10), (130, 10), (190, 10)],
        [(10, 70), (70, 70), (130, 70), (190, 70)],
        [(10, 130), (70, 130), (130, 130), (190, 130)],
        [(10, 190), (70, 190), (130, 190), (190, 190)],
    ]:
        for point in row:
            put(point[0], 8)
            put(point[1], 8)
    for colour in [(255, 0, 0), (0, 255, 0), (0, 0, 255), (255, 255, 0)]:
        put(colour[0], 8)
        put(colour[1], 8)
        put(colour[2], 8)
    page(12, 13, 14)
    mesh(
        14,
        b"/ShadingType 7 /ColorSpace /DeviceRGB /BitsPerCoordinate 8"
        b" /BitsPerComponent 8 /BitsPerFlag 2",
        bits,
    )

    # --- Page 5: a truncated type-4 stream ------------------------------------
    # One flag and one vertex, then the stream ends: the report must say `sh`
    # rather than paint a partial triangle.
    bits = [(0, 2), (10, 8), (10, 8), (255, 8), (0, 8), (0, 8)]
    page(15, 16, 17)
    mesh(
        17,
        b"/ShadingType 4 /ColorSpace /DeviceRGB /BitsPerCoordinate 8"
        b" /BitsPerComponent 8 /BitsPerFlag 2",
        bits,
    )

    classic_table(writer.out, writer.offsets, b"/Root 1 0 R", len(writer.out))
    write("mesh-shading.pdf", bytes(writer.out))


def colour_key_pixels():
    """A 2x2 RGB image: red and blue on the top row, cyan and black on the bottom.

    The samples are chosen around the key rather than at random: the key
    `/Mask [255 255 0 255 0 255]` hides every colour whose **red** is 255, so a
    white sample would be hidden by it too — the range runs across all three
    components, not "is this pixel red".
    """
    return bytes([255, 0, 0, 0, 0, 255, 0, 255, 255, 0, 0, 0])


def make_tr_clip_type3():
    """Type 3 modes 3–7 (ISO 32000-2 9.3.6); pages ordered 4, 5, 6, 3, 7 for the demo.
    The charproc square is (20,20)–(120,120). A blue rectangle covers x=0–70
    over the same y range, leaving the right half uncovered and extending 20 pt left.
    Modes 4–6 retain black at (100,100); modes 3/7 leave white. Blue at x=10 proves no clip.
    """
    writer = Writer()
    writer.obj(1, b"<< /Type /Catalog /Pages 2 0 R >>")
    writer.obj(2, b"<< /Type /Pages /Kids [3 0 R 5 0 R 7 0 R 9 0 R 11 0 R] /Count 5 >>")
    for index, mode in enumerate((4, 5, 6, 3, 7)):
        page = 3 + index * 2
        writer.obj(
            page,
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents %d 0 R "
            b"/Resources << /Font << /F3 13 0 R >> >> >>" % (page + 1),
        )
        writer.stream(
            page + 1,
            b"",
            b"BT /F3 100 Tf %d Tr 20 20 Td (a) Tj ET "
            b"0 0 1 rg 0 20 70 100 re f" % mode,
        )
    writer.obj(
        13,
        b"<< /Type /Font /Subtype /Type3 /FontBBox [0 0 100 100]"
        b" /FontMatrix [0.01 0 0 0.01 0 0] /CharProcs << /square 14 0 R >>"
        b" /Encoding << /Type /Encoding /Differences [97 /square] >>"
        b" /FirstChar 97 /LastChar 97 /Widths [100] /Resources << >> >>",
    )
    writer.stream(14, b"", b"0 0 0 rg 0 0 100 100 re f")
    classic_table(writer.out, writer.offsets, b"/Root 1 0 R", len(writer.out))
    write("tr-clip-type3.pdf", bytes(writer.out))


def make_tr_clip():
    """The clipping half of `Tr` modes 4–7 (9.3.6).

    Four pages, each a rectangle painted *after* text at 96 pt, so the rectangle is
    clipped to the glyph only when the mode asks for it. The glyph is the fallback
    "A" from an unknown base font — a 5x7 block alphabet with a counter — so the
    clipping assertions do not depend on any bundled standard-14 face's outline.

    - page 1, `7 Tr`: blue rectangle clipped to the "A"; the glyph itself paints
      nothing, so the page is a blue "A" on white.
    - page 2, `4 Tr`: the glyph is filled black *and* clips a blue rectangle over
      `x < 50`, so the left third of the "A" is blue and the rest stays the glyph's
      own black — the page that tells a fill from a clip.
    - page 3, `0 Tr`: no clip at all, so the rectangle covers the page.
    - page 4, `7 Tr` inside `q … Q`: the clip is restored with the state, so the
      rectangle covers the page here too.
    """
    writer = Writer()
    writer.obj(1, b"<< /Type /Catalog /Pages 2 0 R >>")
    writer.obj(2, b"<< /Type /Pages /Kids [3 0 R 6 0 R 9 0 R 12 0 R] /Count 4 >>")
    font = b"<< /Type /Font /Subtype /Type1 /BaseFont /Symbolish >>"
    pages = [
        (b"BT /F1 96 Tf 7 Tr 20 120 Td (A) Tj ET", b"0 0 1 rg 0 0 200 200 re f"),
        (b"BT /F1 96 Tf 4 Tr 20 120 Td (A) Tj ET", b"0 0 1 rg 0 0 50 200 re f"),
        (b"BT /F1 96 Tf 0 Tr 20 120 Td (A) Tj ET", b"0 0 1 rg 0 0 200 200 re f"),
        (
            b"q BT /F1 96 Tf 7 Tr 20 120 Td (A) Tj ET Q",
            b"0 0 1 rg 0 0 200 200 re f",
        ),
    ]
    for index, (text, rect) in enumerate(pages):
        page = 3 + index * 3
        writer.obj(
            page,
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents %d 0 R "
            b"/Resources << /Font << /F1 %d 0 R >> >> >>" % (page + 1, page + 2),
        )
        writer.stream(page + 1, b"", text + b" " + rect)
        writer.obj(page + 2, font)
    classic_table(writer.out, writer.offsets, b"/Root 1 0 R", len(writer.out))
    write("tr-clip.pdf", bytes(writer.out))


def make_tiling_type():
    """`/TilingType` 1 against 2 at a device scale that separates them (8.7.3.1).

    Both pages fill a 20x20 square with cells of `/BBox [0 0 2 2]`, `/XStep 2` and
    `/YStep 2`, each painting a **half-unit bar** down its left edge, so the cells
    tile the plane and what is visible is exactly where the bars land.

    At 1.25 device pixels per point the lattice is 2.5 px. Page 1 declares
    `/TilingType 1` — constant device spacing, up to a pixel of distortion — and its
    cell origins snap to 0, 3, 5(→6), 8 …; page 2 declares `/TilingType 2` (no
    distortion, spacing may drift) and keeps 0, 2.5, 5, 7.5 …. Device pixel 2 is the
    one that tells them apart: white on page 1, half covered on page 2.
    """
    writer = Writer()
    writer.obj(1, b"<< /Type /Catalog /Pages 2 0 R >>")
    writer.obj(2, b"<< /Type /Pages /Kids [3 0 R 6 0 R] /Count 2 >>")
    for page, tiling_type in enumerate((b"1", b"2")):
        page_object = 3 + page * 3
        content_object = page_object + 1
        pattern_object = page_object + 2
        writer.obj(
            page_object,
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 20 20] /Contents "
            + str(content_object).encode()
            + b" 0 R /Resources << /Pattern << /P1 "
            + str(pattern_object).encode()
            + b" 0 R >> >> >>",
        )
        writer.stream(content_object, b"", b"/Pattern cs /P1 scn 0 0 20 20 re f")
        writer.stream(
            pattern_object,
            b"/Type /Pattern /PatternType 1 /PaintType 1 /TilingType "
            + tiling_type
            + b" /BBox [0 0 2 2] /XStep 2 /YStep 2",
            b"0 g 0 0 0.5 2 re f",
        )
    classic_table(writer.out, writer.offsets, b"/Root 1 0 R", len(writer.out))
    write("tiling-type.pdf", bytes(writer.out))


def make_colour_key():
    """Colour-key masking (8.9.6.4): a keyed sample is not painted.

    Page 1 draws the 2x2 image over a 40x40 green square with
    `/Mask [255 255 0 255 0 255]` — red exactly 255, which is the corpus page's
    own key and the reason the ranges are read as inclusive. Page 2 uses
    `/Mask [0 0 0 0 0 0]`, so only the pure black sample is hidden.
    """
    writer = Writer()
    writer.obj(1, b"<< /Type /Catalog /Pages 2 0 R >>")
    writer.obj(2, b"<< /Type /Pages /Kids [3 0 R 6 0 R] /Count 2 >>")
    base = (
        b"/Type /XObject /Subtype /Image /Width 2 /Height 2"
        b" /ColorSpace /DeviceRGB /BitsPerComponent 8"
    )
    for page, (mask, image_number, content_number, pattern_number) in enumerate(
        [
            (b" /Mask [255 255 0 255 0 255]", 5, 4, 3),
            (b" /Mask [0 0 0 0 0 0]", 8, 7, 6),
        ]
    ):
        page_number = pattern_number
        writer.obj(
            page_number,
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 60 60] /Contents %d 0 R "
            b"/Resources << /XObject << /Im1 %d 0 R >> >> >>"
            % (content_number, image_number),
        )
        # The background first, then the image on top of it.
        writer.stream(content_number, b"", b"0 1 0 rg 10 10 40 40 re f q 40 0 0 40 10 10 cm /Im1 Do Q")
        writer.stream(image_number, base + mask, colour_key_pixels(), compress=True)
    classic_table(writer.out, writer.offsets, b"/Root 1 0 R", len(writer.out))
    write("colour-key.pdf", bytes(writer.out))


def make_tiling():
    """A tiling pattern whose cells are checkable by arithmetic (8.7.3).

    Page 1 fills a 20x20 square with `/PatternType 1` cells of 10x10 whose content
    is the left half black: four cells, so the black runs land at x in [0,5) and
    [10,15) and the cell boundary at x = 10. Page 2 is the cell-budget case: the
    same fill with `/XStep 0.01`, which wants four million cells and must be
    reported instead of attempted.
    """
    writer = Writer()
    writer.obj(1, b"<< /Type /Catalog /Pages 2 0 R >>")
    writer.obj(2, b"<< /Type /Pages /Kids [3 0 R 6 0 R 9 0 R 12 0 R] /Count 4 >>")
    writer.obj(
        3,
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 4 0 R "
        b"/Resources << /Pattern << /P1 5 0 R >> >> >>",
    )
    writer.stream(4, b"", b"/Pattern cs /P1 scn 0 0 20 20 re f")
    # The cell paints its left half black and leaves the right half alone.
    writer.stream(
        5,
        b"/Type /Pattern /PatternType 1 /PaintType 1 /TilingType 1"
        b" /BBox [0 0 10 10] /XStep 10 /YStep 10",
        b"0 g 0 0 5 10 re f",
    )
    writer.obj(
        6,
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 7 0 R "
        b"/Resources << /Pattern << /P2 8 0 R >> >> >>",
    )
    writer.stream(7, b"", b"/Pattern cs /P2 scn 0 0 20 20 re f")
    writer.stream(
        8,
        b"/Type /Pattern /PatternType 1 /PaintType 1 /TilingType 1"
        b" /BBox [0 0 10 10] /XStep 0.01 /YStep 0.01",
        b"0 g 0 0 5 10 re f",
    )
    # Page 3: an uncoloured cell (`/PaintType 2`) is a stencil, poured with the
    # colour `scn` gives it — `1 0 0 /P3 scn` makes the squares red.
    writer.obj(
        9,
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 10 0 R "
        b"/Resources << /Pattern << /P3 11 0 R >> "
        b"/ColorSpace << /CsPattern [/Pattern /DeviceRGB] >> >> >>",
    )
    writer.stream(10, b"", b"/CsPattern cs 1 0 0 /P3 scn 0 0 20 20 re f")
    writer.stream(
        11,
        b"/Type /Pattern /PatternType 1 /PaintType 2 /TilingType 1"
        b" /BBox [0 0 10 10] /XStep 10 /YStep 10",
        b"0 0 5 10 re f",
    )
    # Page 4: the same shape, but the cell sets its own colour — which the clause
    # forbids, so it is reported and the poured colour stands.
    writer.obj(
        12,
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 13 0 R "
        b"/Resources << /Pattern << /P4 14 0 R >> "
        b"/ColorSpace << /CsPattern [/Pattern /DeviceRGB] >> >> >>",
    )
    writer.stream(13, b"", b"/CsPattern cs 1 0 0 /P4 scn 0 0 20 20 re f")
    writer.stream(
        14,
        b"/Type /Pattern /PatternType 1 /PaintType 2 /TilingType 1"
        b" /BBox [0 0 10 10] /XStep 10 /YStep 10",
        b"0 1 0 rg 0 0 5 10 re f",
    )
    classic_table(writer.out, writer.offsets, b"/Root 1 0 R", len(writer.out))
    write("tiling.pdf", bytes(writer.out))
def make_separation():
    """A `/Separation` colour space with its tint transform (8.6.6.4).

    The tint runs `/Spot` from no ink to full magenta in the alternate CMYK space,
    so the middle of the gradient is half ink — checkable arithmetic rather than a
    colour that "looks about right".
    """
    writer = Writer()
    writer.obj(1, b"<< /Type /Catalog /Pages 2 0 R >>")
    writer.obj(2, b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>")
    writer.obj(
        3,
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 4 0 R "
        b"/Resources << /Shading << /S1 5 0 R >> >> >>",
    )
    writer.stream(4, b"", b"/S1 sh")
    writer.obj(
        5,
        b"<< /ShadingType 2 /ColorSpace 6 0 R /Coords [0 0 200 0] "
        b"/Function 7 0 R /Extend [true true] >>",
    )
    writer.obj(6, b"[/Separation /Spot /DeviceCMYK 8 0 R]")
    # A Separation shading's function returns the *tint*, one value: the colour
    # space's own function turns that into the alternate space's components.
    writer.obj(
        7,
        b"<< /FunctionType 2 /Domain [0 1] /C0 [0] /C1 [1] /N 1 >>",
    )
    writer.obj(
        8,
        b"<< /FunctionType 2 /Domain [0 1] /C0 [0 0 0 0] /C1 [0 1 1 0] /N 1 >>",
    )
    classic_table(writer.out, writer.offsets, b"/Root 1 0 R", len(writer.out))
    write("separation.pdf", bytes(writer.out))

# A 16x16 four-component JPEG, one solid quadrant each: white (0,0,0,0 ink),
# cyan (255,0,0,0), red (0,255,255,0) and black (0,0,0,255), written by Pillow 13
# with `quality=95`. It is embedded rather than generated here so this script keeps
# no dependency: a CMYK JPEG cannot be hand-built the way the other fixtures are,
# and Pillow is not something `cargo test` may assume. Pillow's own decode of it
# gives exactly the four values above, which is what `dct.rs` checks the renderer
# against.
CMYK_JPEG = (
    b"/9j/7gAOQWRvYmUAZAAAAAAA/9sAQwACAQEBAQECAQEBAgICAgIEAwICAgIFBAQDBAYFBgYGBQYG"
    b"BgcJCAYHCQcGBggLCAkKCgoKCgYICwwLCgwJCgoK/8AAFAgAEAAQBEMRAE0RAFkRAEsRAP/EAB8A"
    b"AAEFAQEBAQEBAAAAAAAAAAABAgMEBQYHCAkKC//EALUQAAIBAwMCBAMFBQQEAAABfQECAwAEEQUS"
    b"ITFBBhNRYQcicRQygZGhCCNCscEVUtHwJDNicoIJChYXGBkaJSYnKCkqNDU2Nzg5OkNERUZHSElK"
    b"U1RVVldYWVpjZGVmZ2hpanN0dXZ3eHl6g4SFhoeIiYqSk5SVlpeYmZqio6Slpqeoqaqys7S1tre4"
    b"ubrCw8TFxsfIycrS09TV1tfY2drh4uPk5ebn6Onq8fLz9PX29/j5+v/aAA4EQwBNAFkASwAAPwD9"
    b"/K/fyv38r9/K/gDooor+/wAr+AOv4A6KK/v8r+/yv4A6/9k="
)


# A 16×16 YCCK JPEG (Adobe APP14 transform 2), four quadrants: red, green,
# blue and black, written by ImageMagick 7 with `-colorspace CMYK -quality 95`.
# The YCCK transform and `/Decode` inversion must land on those four quadrants.
YCCK_JPEG = (
    b"/9j/7gAOQWRvYmUAZAAAAAAC/9sAQwACAQEBAQECAQEBAgICAgIEAwICAgIFBAQDBAYFBgYGBQYGBgcJ"
    b"CAYHCQcGBggLCAkKCgoKCgYICwwLCgwJCgoK/9sAQwECAgICAgIFAwMFCgcGBwoKCgoKCgoKCgoKCgoK"
    b"CgoKCgoKCgoKCgoKCgoKCgoKCgoKCgoKCgoKCgoKCgoKCgoK/8AAFAgAEAAQBAERAAIRAQMRAQQRAP/E"
    b"ABcAAAMBAAAAAAAAAAAAAAAAAAAJCgj/xAAUEAEAAAAAAAAAAAAAAAAAAAAA/8QAFwEBAQEBAAAAAAAA"
    b"AAAAAAAACggHCf/EABQRAQAAAAAAAAAAAAAAAAAAAAD/2gAOBAEAAhEDEQQAAD8A2Yqwf8/wtdUh1gPk"
    b"Cvcpwh3IAZWgDf/Z"
)


def make_ycck_jpeg():
    """A `/DeviceCMYK` `/DCTDecode` YCCK image (Adobe transform 2)."""
    import base64

    jpeg = base64.b64decode(YCCK_JPEG)
    writer = Writer()
    writer.obj(1, b"<< /Type /Catalog /Pages 2 0 R >>")
    writer.obj(2, b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>")
    writer.obj(
        3,
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 16 16] /Contents 4 0 R "
        b"/Resources << /XObject << /Im1 5 0 R >> >> >>",
    )
    writer.stream(4, b"", b"q 16 0 0 16 0 0 cm /Im1 Do Q")
    writer.stream(
        5,
        b"/Type /XObject /Subtype /Image /Width 16 /Height 16"
        b" /ColorSpace /DeviceCMYK /BitsPerComponent 8"
        b" /Decode [1 0 1 0 1 0 1 0] /Filter /DCTDecode",
        jpeg,
    )
    classic_table(writer.out, writer.offsets, b"/Root 1 0 R", len(writer.out))
    write("ycck-jpeg.pdf", bytes(writer.out))


def make_dct_wrapped():
    """A CMYK JPEG wrapped in Flate: `/Filter [ /FlateDecode /DCTDecode ]`."""
    import base64

    jpeg = zlib.compress(base64.b64decode(CMYK_JPEG))
    writer = Writer()
    writer.obj(1, b"<< /Type /Catalog /Pages 2 0 R >>")
    writer.obj(2, b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>")
    writer.obj(
        3,
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 32 32] /Contents 4 0 R "
        b"/Resources << /XObject << /Im1 5 0 R >> >> >>",
    )
    writer.stream(4, b"", b"q 32 0 0 32 0 0 cm /Im1 Do Q")
    writer.stream(
        5,
        b"/Type /XObject /Subtype /Image /Width 16 /Height 16"
        b" /ColorSpace /DeviceCMYK /BitsPerComponent 8"
        b" /Filter [ /FlateDecode /DCTDecode ]",
        jpeg,
    )
    classic_table(writer.out, writer.offsets, b"/Root 1 0 R", len(writer.out))
    write("dct-wrapped.pdf", bytes(writer.out))


def make_cmyk_jpeg():
    """A `/DeviceCMYK` `/DCTDecode` image (7.4.8), four quadrants, four colours.

    The JPEG carries an Adobe APP14 marker, so its samples are stored inverted and
    the reader must undo that: a page that skips the inversion draws the negative,
    which is a failure the quadrant arithmetic catches immediately.
    """
    import base64

    jpeg = base64.b64decode(CMYK_JPEG)
    writer = Writer()
    writer.obj(1, b"<< /Type /Catalog /Pages 2 0 R >>")
    writer.obj(2, b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>")
    writer.obj(
        3,
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 32 32] /Contents 4 0 R "
        b"/Resources << /XObject << /Im1 5 0 R >> >> >>",
    )
    writer.stream(4, b"", b"q 32 0 0 32 0 0 cm /Im1 Do Q")
    writer.stream(
        5,
        b"/Type /XObject /Subtype /Image /Width 16 /Height 16"
        b" /ColorSpace /DeviceCMYK /BitsPerComponent 8 /Filter /DCTDecode",
        jpeg,
    )
    classic_table(writer.out, writer.offsets, b"/Root 1 0 R", len(writer.out))
    write("cmyk-jpeg.pdf", bytes(writer.out))


def type1_encrypt(data, key):
    """The Type 1 cipher (`eexec`).

    The key steps on the **ciphertext** byte in both directions: encryption emits
    the XOR then advances from that output byte, and decryption repeats the same
    transition from the byte it read.
    """
    out = bytearray()
    for plain in data:
        cipher = plain ^ (key >> 8)
        out.append(cipher)
        key = ((cipher + key) * 52845 + 22719) & 0xFFFF
    return bytes(out)


def type1_number(value):
    """One Type 1 charstring number (§6.2): five encodings, shortest first."""
    if -107 <= value <= 107:
        return bytes([value + 139])
    if 108 <= value <= 1131:
        value -= 108
        return bytes([247 + value // 256, value % 256])
    if -1131 <= value <= -108:
        value = -value - 108
        return bytes([251 + value // 256, value % 256])
    return bytes([255]) + value.to_bytes(4, "big", signed=True)


def type1_charstring(operators):
    """A charstring from numbers and raw operator bytes."""
    out = bytearray()
    for term in operators:
        if isinstance(term, int):
            out.extend(type1_number(term))
        else:
            out.extend(term)
    return bytes(out)


def make_type1_font():
    """A `/Type1` font with a `/FontFile` program, and a page that draws it.

    The program is a real Type 1 font: a `%!PS-AdobeFont-1.0` header, a `Private`
    dictionary with `/lenIV -1` (so the charstrings are plain, which keeps the
    fixture reviewable), `/Subrs` and `/CharStrings`, all inside a `currentfile
    eexec` section encrypted with the format's fixed key. Two glyphs are drawn with
    different operators — `A` is a triangle of `rlineto`s and `B` a box of
    `hlineto`/`vlineto` — and a third calls a subroutine so `callsubr` is covered.
    """
    # 1/1000 em glyph space, y up. Width 600, and each glyph is easy to check by eye.
    hsbw, rmoveto, rlineto, hlineto, vlineto, closepath, endchar = (
        b"\x0d", b"\x15", b"\x05", b"\x06", b"\x07", b"\x09", b"\x0e")
    callsubr, return_ = b"\x0a", b"\x0b"
    # Each glyph declares its sidebearing with `hsbw`, then draws inside
    # `[0, width]` so the three are distinguishable when the page sets "ABC".
    a = type1_charstring([50, 600, hsbw, 0, 0, rmoveto, 450, 700, rlineto,
                          0, -700, rlineto, -450, 0, rlineto, closepath, endchar])
    b = type1_charstring([50, 400, hsbw, 0, 0, rmoveto, 300, hlineto, 500, vlineto,
                          -300, hlineto, -500, vlineto, closepath, endchar])
    # `C` calls subr 0, which draws two sides of its rectangle.
    subr = type1_charstring([200, 0, rlineto, 0, 300, rlineto, return_])
    c = type1_charstring([50, 300, hsbw, 0, 0, rmoveto, 0, callsubr, closepath, endchar])
    notdef = type1_charstring([50, 500, hsbw, 0, 0, rmoveto, 0, 700, rlineto,
                               400, 0, rlineto, 0, -700, rlineto, closepath, endchar])

    private = (
        b"/Private 8 dict dup begin\n"
        b"/lenIV -1 def\n"
        b"/BlueValues [] def\n"
        b"/password 5839 def\n"
        b"/Subrs 1 array\ndup 0 %d RD " % len(subr)
        + subr
        + b" NP\ndef\n"
        b"/CharStrings 4 dict dup begin\n"
        b"/.notdef %d RD " % len(notdef)
        + notdef
        + b" ND\n/A %d RD " % len(a)
        + a
        + b" ND\n/B %d RD " % len(b)
        + b
        + b" ND\n/C %d RD " % len(c)
        + c
        + b" ND\nend\nend\n"
    )
    # eexec: the key is fixed (55665) and the first four plain bytes are random.
    body = b"\x00\x00\x00\x00" + private
    encrypted = type1_encrypt(body, 55665)
    program = (
        b"%!PS-AdobeFont-1.0: Fixture 1.0\n"
        b"%%CreationDate: 2026-11-16\n"
        b"11 dict begin\n"
        b"/FontInfo 3 dict dup begin\n"
        b"/version (1.0) def\n"
        b"/FullName (Fixture) def\n"
        b"/FamilyName (Fixture) def\n"
        b"end readonly def\n"
        b"/FontName /Fixture def\n"
        b"/PaintType 0 def\n"
        b"/FontType 1 def\n"
        b"/FontMatrix [0.001 0 0 0.001 0 0] readonly def\n"
        b"/FontBBox [0 0 600 700] readonly def\n"
        b"/Encoding StandardEncoding def\n"
        b"currentdict end\n"
        b"currentfile eexec\n"
        + encrypted.hex().encode()
        + b"\n0000000000000000\ncleartomark\n"
    )

    writer = Writer()
    writer.obj(1, b"<< /Type /Catalog /Pages 2 0 R >>")
    writer.obj(2, b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>")
    writer.obj(
        3,
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 200] /Contents 4 0 R "
        b"/Resources << /Font << /F1 5 0 R >> >> >>",
    )
    writer.stream(4, b"", b"BT /F1 90 Tf 40 60 Td (ABC) Tj ET")
    writer.obj(
        5,
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Fixture /FirstChar 65 /LastChar 67"
        b" /Widths [600 400 300] /Encoding << /Type /Encoding /BaseEncoding"
        b" /StandardEncoding /Differences [65 /A /B /C] >> /FontDescriptor 6 0 R >>",
    )
    writer.obj(
        6,
        b"<< /Type /FontDescriptor /FontName /Fixture /Flags 4 /FontBBox [0 0 600 700]"
        b" /ItalicAngle 0 /Ascent 700 /Descent 0 /CapHeight 700 /StemV 80"
        b" /FontFile 7 0 R >>",
    )
    writer.stream(7, b"/Length1 %d /Length3 0" % len(program), program)
    classic_table(writer.out, writer.offsets, b"/Root 1 0 R", len(writer.out))
    write("type1.pdf", bytes(writer.out))


def make_calrgb_image():
    """An image whose `/ColorSpace` is a `/CalRGB` array, not a bare name.

    8.6.5.5 lets a `/CalRGB` space arrive as `[ /CalRGB <<white point, gamma,
    matrix>> ]`. A reader that only matched the bare-name form refused the
    image and reported `Do`, so a page whose figure used a CalRGB array drew
    blank — which is what the cuda-programming-guide figures did. The image
    here is solid red, drawn across the page, so the pixel assertion catches
    a refused space (blank) from a drawn one (red).
    """
    writer = Writer()
    writer.obj(1, b"<< /Type /Catalog /Pages 2 0 R >>")
    writer.obj(2, b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>")
    writer.obj(
        3,
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 4 0 R"
        b" /Resources << /XObject << /Im 5 0 R >> >> >>",
    )
    writer.stream(4, b"", b"q 200 0 0 200 0 0 cm /Im Do Q")
    # A 2x2 solid-red image whose colour space is the `/CalRGB` array form. The
    # second array element carries the white point, gamma and matrix; a reader
    # that reads the channel count from the family draws it as RGB.
    image_dict = (
        b"/Type /XObject /Subtype /Image /Width 2 /Height 2 /BitsPerComponent 8"
        b" /ColorSpace [ /CalRGB << /WhitePoint [0.9505 1.0 1.089]"
        b" /Gamma [2.2 2.2 2.2]"
        b" /Matrix [0.4124 0.2126 0.0193 0.3576 0.7152 0.1192 0.1805 0.0722 0.9505] >> ]"
    )
    red = bytes(component for _ in range(2 * 2) for component in (255, 0, 0))
    writer.stream(5, image_dict, red, compress=True)
    classic_table(writer.out, writer.offsets, b"/Root 1 0 R", len(writer.out))
    write("calrgb-image.pdf", bytes(writer.out))


def make_calibration():
    """Pages whose correct pixels follow from the specification.

    Page 1 is colour: DeviceGray, DeviceRGB and DeviceCMYK cells whose byte
    values are arithmetic. Page 2 is strokes: the three cap styles, a miter and
    a bevel join, the nonzero and even-odd fill rules on identical geometry, a
    dash phase, and a Bezier circle whose area is pi r^2. Page 3 is images: a
    2x2 checkerboard at integer scale (exact block edges), the same image
    inverted by /Decode, gray and /Indexed images, and the checkerboard on a
    quarter-turn matrix. Page 4 is page boxes: a /MediaBox with a non-zero
    origin, and a /Rotate 90 page. Page 5 is text metrics: horizontal scaling
    and word spacing measured against the same string at 100%.

    Object numbers: 1 catalog, 2 page tree, pages at 3/5/7/9/11/13 with their
    content streams at 4/6/8/10/12/14, 15 the font, 16..19 the images, 20/22/28
    the /Widths, unsupported-font and embedded-TrueType pages with their streams
    at 21/23/29, 24..27 the fonts those pages use, and 30..32 the embedded
    TrueType font, its descriptor and its program.
    """
    writer = Writer()
    writer.obj(1, b"<< /Type /Catalog /Pages 2 0 R >>")
    writer.obj(
        2,
        b"<< /Type /Pages /Kids [3 0 R 5 0 R 7 0 R 9 0 R 11 0 R 13 0 R 20 0 R 22 0 R 28 0 R"
        b" 33 0 R 39 0 R] /Count 11 >>",
    )

    def page(number, media, content, resources=b"", rotate=None):
        extra = b" /Rotate %d" % rotate if rotate is not None else b""
        writer.stream(number + 1, b"", content)
        writer.obj(
            number,
            b"<< /Type /Page /Parent 2 0 R /MediaBox [%s] /Contents %d 0 R%s"
            b" /Resources << %s >> >>"
            % (media, number + 1, extra, resources),
        )

    page(3, b"0 0 200 200", CALIBRATION_COLOUR)
    page(5, b"0 0 300 300", CALIBRATION_STROKES)
    page(
        7,
        b"0 0 400 300",
        CALIBRATION_IMAGES,
        b"/XObject << /Chk 16 0 R /Inv 17 0 R /Gray 18 0 R /Idx 19 0 R >>",
    )
    page(9, b"50 60 250 260", CALIBRATION_PAGE_BOX)
    page(11, b"0 0 300 100", CALIBRATION_ROTATED, rotate=90)

    def image(number, extra, pixels, width, height):
        writer.stream(
            number,
            b"/Type /XObject /Subtype /Image /Width %d /Height %d"
            b" /BitsPerComponent 8" % (width, height) + extra,
            pixels,
            compress=True,
        )

    image(16, b" /ColorSpace /DeviceRGB", CALIBRATION_CHECKER, 2, 2)
    image(
        17,
        b" /ColorSpace /DeviceRGB /Decode [1 0 1 0 1 0]",
        CALIBRATION_CHECKER,
        2,
        2,
    )
    image(18, b" /ColorSpace /DeviceGray", bytes((0, 255)), 2, 1)
    image(
        19,
        b" /ColorSpace [/Indexed /DeviceRGB 1 <FF00000000FF>]",
        bytes((0, 1)),
        2,
        1,
    )

    writer.obj(15, CALIBRATION_FONT)
    page(13, b"0 0 300 200", CALIBRATION_TEXT, b"/Font << /F1 15 0 R >>")

    # Page 7: three fonts that differ only in /Widths, so the distance between
    # two identical glyphs is the space advance — 250, 750 and, for a code the
    # array does not cover, the descriptor's /MissingWidth of 900.
    page(
        20,
        b"0 0 300 200",
        CALIBRATION_WIDTHS_TEXT,
        b"/Font << /F1 24 0 R /F2 25 0 R /F3 26 0 R >>",
    )

    # Page 8: a Type 0 (CID) font, which this renderer cannot draw yet; it has to
    # be reported rather than painted with fallback glyphs.
    page(22, b"0 0 300 200", CALIBRATION_UNSUPPORTED_TEXT, b"/Font << /F1 27 0 R >>")

    def width_font(number, first, last, overrides, descriptor=b""):
        writer.obj(
            number,
            b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica"
            b" /Encoding /WinAnsiEncoding /FirstChar %d /LastChar %d"
            b" /Widths %s %s >>"
            % (first, last, calibration_widths(first, last, overrides), descriptor),
        )

    width_font(24, 32, 73, {32: 250, 73: 333})
    width_font(25, 32, 73, {32: 750, 73: 333})
    width_font(
        26,
        65,
        65,
        {},
        b" /FontDescriptor << /Type /FontDescriptor /FontName /Helvetica"
        b" /Flags 32 /MissingWidth 900 /FontBBox [0 0 1000 1000]"
        b" /ItalicAngle 0 /Ascent 700 /Descent -200 /CapHeight 700 /StemV 80 >>",
    )
    # Page 9: a real embedded TrueType program, written by this generator. `A`
    # is a filled box and `B` a box with a hole, so a probe can tell an outline
    # from the bitmap fallback.
    page(28, b"0 0 300 200", CALIBRATION_EMBEDDED_TEXT, b"/Font << /F1 30 0 R >>")
    widths = [0] * (66 - 32 + 1)
    widths[32 - 32] = 300
    widths[65 - 32] = 600
    widths[66 - 32] = 600
    writer.obj(
        30,
        b"<< /Type /Font /Subtype /TrueType /BaseFont /Pdf2Fixture"
        b" /Encoding /WinAnsiEncoding /FirstChar 32 /LastChar 66"
        b" /Widths [" + b" ".join(b"%d" % width for width in widths) + b"]"
        b" /FontDescriptor 31 0 R >>",
    )
    font_program = truetype_font()
    writer.obj(
        31,
        b"<< /Type /FontDescriptor /FontName /Pdf2Fixture /Flags 32"
        b" /FontBBox [0 -200 600 750] /ItalicAngle 0 /Ascent 800"
        b" /Descent -200 /CapHeight 700 /StemV 80 /MissingWidth 600"
        b" /FontFile2 32 0 R >>",
    )
    writer.stream(
        32,
        b"/Length1 %d" % len(font_program),
        font_program,
        compress=True,
    )

    # Pages 10 and 11: composite fonts over the same program. The first maps CID
    # to glyph id by identity, so it draws A B A; the second's /CIDToGIDMap swaps
    # the two glyphs and draws B A B, which no fallback could fake.
    page(33, b"0 0 300 200", CALIBRATION_CID_TEXT, b"/Font << /F1 35 0 R >>")
    writer.obj(
        35,
        b"<< /Type /Font /Subtype /Type0 /BaseFont /Pdf2Fixture"
        b" /Encoding /Identity-H /DescendantFonts [36 0 R] >>",
    )
    writer.obj(
        36,
        b"<< /Type /Font /Subtype /CIDFontType2 /BaseFont /Pdf2Fixture"
        b" /CIDSystemInfo << /Registry (Adobe) /Ordering (Identity)"
        b" /Supplement 0 >> /FontDescriptor 37 0 R"
        b" /CIDToGIDMap /Identity /DW 1000 /W [1 [600 600]] >>",
    )
    writer.obj(
        37,
        b"<< /Type /FontDescriptor /FontName /Pdf2Fixture /Flags 32"
        b" /FontBBox [0 -200 600 750] /ItalicAngle 0 /Ascent 800"
        b" /Descent -200 /CapHeight 700 /StemV 80 /MissingWidth 600"
        b" /FontFile2 38 0 R >>",
    )
    writer.stream(38, b"/Length1 %d" % len(font_program), font_program, compress=True)

    page(39, b"0 0 300 200", CALIBRATION_CID_TEXT, b"/Font << /F1 41 0 R >>")
    writer.obj(
        41,
        b"<< /Type /Font /Subtype /Type0 /BaseFont /Pdf2Fixture"
        b" /Encoding /Identity-H /DescendantFonts [42 0 R] >>",
    )
    writer.obj(
        42,
        b"<< /Type /Font /Subtype /CIDFontType2 /BaseFont /Pdf2Fixture"
        b" /CIDSystemInfo << /Registry (Adobe) /Ordering (Identity)"
        b" /Supplement 0 >> /FontDescriptor 37 0 R"
        b" /CIDToGIDMap 43 0 R /DW 1000 /W [1 [600 600]] >>",
    )
    # CID 0 -> glyph 0, CID 1 -> glyph 2 (B), CID 2 -> glyph 1 (A).
    writer.stream(43, b"", bytes((0, 0, 0, 2, 0, 1)), compress=False)
    writer.obj(
        27,
        b"<< /Type /Font /Subtype /Type0 /BaseFont /NotoSansCJK"
        b" /Encoding /Identity-H /DescendantFonts [<< /Type /Font"
        b" /Subtype /CIDFontType2 /BaseFont /NotoSansCJK"
        b" /CIDSystemInfo << /Registry (Adobe) /Ordering (Identity)"
        b" /Supplement 0 >> /DW 1000 >>] >>",
    )

    offsets = writer.offsets
    xref = len(writer.out)
    writer.out += b"xref\n0 %d\n" % (max(offsets) + 1)
    writer.out += b"0000000000 65535 f \n"
    for number in range(1, max(offsets) + 1):
        writer.out += b"%010d 00000 n \n" % offsets[number]
    writer.out += b"trailer\n<< /Size %d /Root 1 0 R >>\n" % (max(offsets) + 1)
    writer.out += b"startxref\n%d\n%%%%EOF\n" % xref
    write("calibration.pdf", bytes(writer.out))


def make_tagged():
    """A tagged document: a structure tree the conformance rules read.

    The catalog carries `/StructTreeRoot` and `/MarkInfo /Marked true`. The tree
    root's `/K` is a `/Document` element whose children are an `H1` (heading) and
    a `P` (paragraph); the `P` carries `/Alt` and `/Lang` and owns a `/Span`
    whose `/ActualText` replaces the painted glyphs. The page links into the tree
    through `/StructParents 0`, and its content is wrapped in matching `BDC`/`EMC`
    marked-content sequences so the structure and the content agree.
    """
    writer = Writer()
    writer.obj(
        1,
        b"<< /Type /Catalog /Pages 2 0 R /StructTreeRoot 3 0 R"
        b" /MarkInfo << /Marked true >> >>",
    )
    writer.obj(2, b"<< /Type /Pages /Kids [4 0 R] /Count 1 >>")
    # The structure-tree root: one /Document element holding the page's content.
    writer.obj(
        3,
        b"<< /Type /StructTreeRoot /K [5 0 R] >>",
    )
    writer.obj(
        4,
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 6 0 R"
        b" /StructParents 0 /Resources << /Font << /F1 10 0 R >> >> >>",
    )
    # /Document > H1 + P; the P owns a /Span with /ActualText.
    writer.obj(
        5,
        b"<< /S /Document /K [7 0 R 8 0 R] >>",
    )
    writer.obj(
        7,
        b"<< /S /H1 /K [0] >>",
    )
    writer.obj(
        8,
        b"<< /S /P /Alt (A paragraph of text) /Lang (en-GB) /K [9 0 R] >>",
    )
    writer.obj(
        9,
        b"<< /S /Span /ActualText (replaced text) /K [1] >>",
    )
    # The font the page's content selects, so extraction can read the glyphs.
    writer.obj(10, HELVETICA)
    # The page content: a heading line and a paragraph line.
    writer.stream(
        6,
        b"",
        b"BT /F1 12 Tf 20 160 Td (Heading) Tj ET\n"
        b"BT /F1 12 Tf 20 120 Td (Paragraph text) Tj ET\n",
    )
    offsets = writer.offsets
    xref = len(writer.out)
    writer.out += b"xref\n0 %d\n" % (max(offsets) + 1)
    writer.out += b"0000000000 65535 f \n"
    for number in range(1, max(offsets) + 1):
        writer.out += b"%010d 00000 n \n" % offsets[number]
    writer.out += b"trailer\n<< /Size %d /Root 1 0 R >>\n" % (max(offsets) + 1)
    writer.out += b"startxref\n%d\n%%%%EOF\n" % xref
    write("tagged.pdf", bytes(writer.out))


def make_layers():
    """Optional content: two layers, one the default configuration hides."""
    writer = Writer()
    writer.obj(
        1,
        b"<< /Type /Catalog /Pages 2 0 R /OCProperties"
        b" << /OCGs [5 0 R 6 0 R]"
        b" /D << /ON [5 0 R] /OFF [6 0 R] /Order [5 0 R 6 0 R] /RBGroups [] >> >> >>",
    )
    writer.obj(2, b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>")
    writer.obj(
        3,
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 4 0 R"
        b" /Resources << >> >>",
    )
    # The red square is tagged with the visible group, the blue with the hidden
    # one. `/OC` lives in the property list a `BDC` carries: the tag names the
    # marked-content sequence, the dictionary says which group it belongs to.
    writer.stream(
        4,
        b"",
        b"/MC0 << /OC 5 0 R >> BDC\n"
        b"1 0 0 rg q 1 0 0 1 20 100 cm 0 0 80 80 re f Q EMC\n"
        b"/MC1 << /OC 6 0 R >> BDC\n"
        b"0 0 1 rg q 1 0 0 1 100 100 cm 0 0 80 80 re f Q EMC\n",
    )
    writer.obj(5, b"<< /Type /OCG /Name (Visible) >>")
    writer.obj(6, b"<< /Type /OCG /Name (Hidden) >>")
    offsets = writer.offsets
    xref = len(writer.out)
    writer.out += b"xref\n0 %d\n" % (max(offsets) + 1)
    writer.out += b"0000000000 65535 f \n"
    for number in range(1, max(offsets) + 1):
        writer.out += b"%010d 00000 n \n" % offsets[number]
    writer.out += b"trailer\n<< /Size %d /Root 1 0 R >>\n" % (max(offsets) + 1)
    writer.out += b"startxref\n%d\n%%%%EOF\n" % xref
    write("layers.pdf", bytes(writer.out))

if __name__ == "__main__":
    make_xref_stream_pdf()
    make_classic_twin()
    make_hybrid()
    make_page_tree()
    make_text()
    make_classic_xref()
    make_paths()
    make_images()
    make_big_image()
    make_big_inline_image()
    make_calrgb_image()
    make_calibration()
    make_book()
    make_cropbox()
    make_generation_edge()
    make_icc()
    make_icc_paint()
    make_reading_order()
    make_tounicode()
    make_startxref_hint()
    make_text_mode()
    make_invisible_ink()
    make_blank_page()
    make_forms()
    make_forms_fill()
    make_form_cycle()
    make_annotations(); from make_annotation_defaults import make_annotation_defaults; make_annotation_defaults(Writer, classic_table, write)
    make_alpha()
    make_soft_mask()
    make_image_soft_mask()
    make_blend_modes()
    make_shading()
    make_mesh_shading()
    make_separation()
    make_tiling()
    make_tiling_type()
    make_colour_key()
    make_tr_clip()
    make_tr_clip_type3()
    make_cmyk_jpeg(); make_ycck_jpeg()
    make_dct_wrapped()
    from make_dct_mask import make_dct_colour_key; from make_optional_content import make_optional_content; from make_rotation import make_rotation_270; from make_pdfa_damaged import make_pdfa_damaged; from make_actions import make_actions
    make_dct_colour_key(Writer, CMYK_JPEG, classic_table, write)
    make_type1_font()
    from make_pattern_text import make_pattern_text; make_pattern_text(Writer, classic_table, write, truetype_font)
    make_layers(); make_optional_content(Writer, write); make_rotation_270(Writer, write); make_actions(Writer, classic_table, write)
    from make_rendering_w18 import make_rendering_w18; make_rendering_w18(Writer, classic_table, write); from make_rendering_w19 import make_rendering_w19; make_rendering_w19(Writer, classic_table, write)
    make_tagged(); make_pdfa_damaged(write); from make_colour_spaces import make_colour_spaces; make_colour_spaces(Writer, classic_table, write); from make_rendering_completeness import make_rendering_completeness; make_rendering_completeness(Writer, classic_table, write); from make_rendering_gaps import make_rendering_gaps; make_rendering_gaps(Writer, classic_table, write); from make_rendering_w10 import make_rendering_w10; make_rendering_w10(Writer, classic_table, write, truetype_font); from make_rendering_w11 import make_rendering_w11; make_rendering_w11(Writer, classic_table, write); from make_rendering_w12 import make_rendering_w12; make_rendering_w12(Writer, classic_table, write); from make_rendering_w13 import make_rendering_w13; make_rendering_w13(Writer, classic_table, write, type1_encrypt, type1_number, type1_charstring); from make_rendering_w14 import make_rendering_w14; make_rendering_w14(Writer, classic_table, write, truetype_font, type1_encrypt, type1_number, type1_charstring); from make_rendering_w17 import make_rendering_w17; make_rendering_w17(Writer, classic_table, write); from make_pdfa_info_whitespace import make_pdfa_info_whitespace; make_pdfa_info_whitespace(write); from make_cmyk_header_jpx import make_cmyk_header_jpx; make_cmyk_header_jpx(); from make_symbolic_truetype import make_symbolic_truetype; make_symbolic_truetype(Writer, classic_table, write, truetype_font)
