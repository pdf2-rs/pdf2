"""Generate Windows symbolic simple-TrueType rendering fixtures.

The six pages isolate a symbol-only `(3,0)` map without `/Encoding`, identical
dual-cmap bytes under Symbolic and non-Symbolic descriptor flags, an explicit
WinAnsi control, and the unchanged `(3,2)`/missing-cmap refusals. The generated
A and B outlines differ at the top-left cell probed by the renderer test.
"""

import struct


def _checksum(data):
    padded = data + bytes((-len(data)) % 4)
    return sum(struct.unpack(">%dI" % (len(padded) // 4), padded)) & 0xFFFFFFFF


def _format4(mapping):
    """One segment per nonzero mapping, plus the mandatory 0xFFFF sentinel."""
    codes = sorted(code for code, glyph in mapping.items() if glyph)
    segments = len(codes) + 1
    ends = b"".join(struct.pack(">H", code) for code in codes) + struct.pack(">H", 0xFFFF)
    starts = ends
    deltas = b"".join(
        struct.pack(">H", (mapping[code] - code) % 0x10000) for code in codes
    ) + struct.pack(">H", 1)
    body = ends + b"\x00\x00" + starts + deltas + b"\x00\x00" * segments
    entry = segments.bit_length() - 1
    search = 2 * (1 << entry)
    return struct.pack(
        ">HHHHHHH", 4, 14 + len(body), 0, segments * 2, search, entry, segments * 2 - search
    ) + body


def _cmap(records):
    table = struct.pack(">HH", 0, len(records))
    offset = 4 + 8 * len(records)
    body = b""
    for platform, encoding, subtable in records:
        table += struct.pack(">HHI", platform, encoding, offset)
        offset += len(subtable)
        body += subtable
    return table + body


def _replace_cmap(program, cmap):
    """Rebuild the sfnt directory so a larger cmap remains a valid program."""
    count = struct.unpack(">H", program[4:6])[0]
    tables = {}
    for index in range(count):
        record = 12 + index * 16
        tag = program[record : record + 4]
        offset, length = struct.unpack(">II", program[record + 8 : record + 16])
        tables[tag] = program[offset : offset + length]
    if cmap is None:
        del tables[b"cmap"]
    else:
        tables[b"cmap"] = cmap
    head = bytearray(tables[b"head"])
    head[8:12] = b"\x00\x00\x00\x00"
    tables[b"head"] = bytes(head)

    tags = sorted(tables)
    count = len(tags)
    entry = count.bit_length() - 1
    search = (1 << entry) * 16
    header = struct.pack(">IHHHH", 0x00010000, count, search, entry, count * 16 - search)
    offset = 12 + count * 16
    directory = b""
    body = b""
    offsets = {}
    for tag in tags:
        data = tables[tag]
        padded = data + bytes((-len(data)) % 4)
        offsets[tag] = offset
        directory += struct.pack(">4sIII", tag, _checksum(data), offset, len(data))
        body += padded
        offset += len(padded)
    font = bytearray(header + directory + body)
    adjustment = (0xB1B0AFBA - _checksum(bytes(font))) & 0xFFFFFFFF
    struct.pack_into(">I", font, offsets[b"head"] + 8, adjustment)
    return bytes(font)


class _Fixture:
    def __init__(self, Writer):
        self.writer = Writer()
        self.next = 3  # catalog and page tree are written last
        self.pages = []

    def obj(self, body):
        number = self.next
        self.next += 1
        self.writer.obj(number, body)
        return number

    def stream(self, entries, data):
        number = self.next
        self.next += 1
        self.writer.stream(number, entries, data)
        return number

    def font(self, program, flags, encoding=b""):
        program_object = self.stream(b"/Length1 %d" % len(program), program)
        descriptor = self.obj(
            b"<< /Type /FontDescriptor /FontName /ABCDEF+Pdf2Symbol /Flags %d"
            b" /FontBBox [0 -200 600 750] /ItalicAngle 0 /Ascent 800 /Descent -200"
            b" /CapHeight 700 /StemV 80 /MissingWidth 600 /FontFile2 %d 0 R >>"
            % (flags, program_object)
        )
        return self.obj(
            b"<< /Type /Font /Subtype /TrueType /BaseFont /ABCDEF+Pdf2Symbol"
            + encoding
            + b" /FirstChar 65 /LastChar 65 /Widths [600] /FontDescriptor %d 0 R >>"
            % descriptor
        )

    def page(self, font):
        content = self.stream(b"", b"BT /F1 100 Tf 20 20 Td <41> Tj ET")
        page = self.obj(
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Contents %d 0 R"
            b" /Resources << /Font << /F1 %d 0 R >> >> >>" % (content, font)
        )
        self.pages.append(page)

    def finish(self, classic_table, write):
        self.writer.obj(1, b"<< /Type /Catalog /Pages 2 0 R >>")
        kids = b" ".join(b"%d 0 R" % page for page in self.pages)
        self.writer.obj(
            2, b"<< /Type /Pages /Kids [" + kids + b"] /Count %d >>" % len(self.pages)
        )
        classic_table(self.writer.out, self.writer.offsets, b"/Root 1 0 R", len(self.writer.out))
        write("symbolic-truetype.pdf", bytes(self.writer.out))


def make_symbolic_truetype(Writer, classic_table, write, truetype_font):
    base = truetype_font()
    symbol_only = _replace_cmap(base, _cmap([(3, 0, _format4({0xF041: 2}))]))
    dual = _replace_cmap(
        base,
        _cmap(
            [
                (3, 1, _format4({0x41: 1, 0x42: 2})),
                (3, 0, _format4({0x41: 1, 0xF041: 2})),
            ]
        ),
    )
    unknown = _replace_cmap(base, _cmap([(3, 2, _format4({0x41: 1}))]))
    missing = _replace_cmap(base, None)

    fixture = _Fixture(Writer)
    fixture.page(fixture.font(symbol_only, 4))
    fixture.page(fixture.font(dual, 4))
    # Pages 1 and 2 have identical program bytes and StandardEncoding. Only
    # descriptor /Flags differs, so this also exercises EmbeddedKey identity.
    fixture.page(fixture.font(dual, 32))
    fixture.page(fixture.font(dual, 32, b" /Encoding /WinAnsiEncoding"))
    fixture.page(fixture.font(unknown, 32))
    fixture.page(fixture.font(missing, 32))
    fixture.finish(classic_table, write)
