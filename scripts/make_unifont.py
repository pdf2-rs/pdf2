#!/usr/bin/env python3
"""Convert GNU Unifont's `.hex` text file into the compact bundled table.

Usage:
    python3 scripts/make_unifont.py unifont_all-16.0.04.hex.gz src/unicode_font/unifont.bin

The input may be plain text or gzip-compressed. `unifont_all` is the official
build containing the BMP and supplementary-plane glyphs.

Each entry is 36 bytes: a little-endian u32 code point with bit 31 set for a
16-pixel-wide glyph, followed by 32 bitmap bytes (rows top to bottom, high bit
leftmost). 8-pixel-wide glyphs occupy the first 16 bytes; the rest are zero.
Entries are sorted by code point so the reader can binary-search the file.
"""
import gzip
import struct
import sys


def main(source: str, target: str) -> None:
    entries = []
    opener = gzip.open if source.endswith(".gz") else open
    with opener(source, "rt", encoding="ascii") as handle:
        for line in handle:
            line = line.strip()
            if not line:
                continue
            code_s, hex_bits = line.split(":", 1)
            code = int(code_s, 16)
            if code > 0x10FFFF:
                raise SystemExit(f"code point outside Unicode: U+{code:X}")
            bits = bytes.fromhex(hex_bits)
            if len(bits) == 16:
                width = 8
                bits += bytes(16)
            elif len(bits) == 32:
                width = 16
            else:
                raise SystemExit(f"unexpected glyph width for U+{code:04X}: {len(bits)} bytes")
            entries.append((code, width, bits))
    entries.sort()
    with open(target, "wb") as out:
        for code, width, bits in entries:
            tag = code | (0x8000_0000 if width == 16 else 0)
            out.write(struct.pack("<I", tag))
            out.write(bits)


if __name__ == "__main__":
    if len(sys.argv) != 3:
        raise SystemExit(__doc__)
    main(sys.argv[1], sys.argv[2])
