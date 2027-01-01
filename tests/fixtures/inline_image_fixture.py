#!/usr/bin/env python3
"""Generate `big-inline-image.pdf`, the inline-image cache fixture.

Run from the repository root:

    python3 tests/fixtures/inline_image_fixture.py

The fixture is a one-page PDF 2.0 document whose content stream draws one
1600x1200 `/FlateDecode` inline image (`8.9.7`). Inline images have no object
number, so the decoded-image cache keys them by content. The module is kept
separate from `make_fixtures.py` so that script stays under its frozen line
allowance; `make_fixtures.py` imports `big_image_pixels` and
`make_big_inline_image` from here.
"""

import os
import zlib

HERE = os.path.dirname(os.path.abspath(__file__))

BIG_IMAGE_WIDTH = 1600
BIG_IMAGE_HEIGHT = 1200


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


def write(name, data):
    path = os.path.join(HERE, name)
    with open(path, "wb") as handle:
        handle.write(data)
    print(f"{name}: {len(data)} bytes")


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


if __name__ == "__main__":
    make_big_inline_image()
