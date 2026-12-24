# Bundled Unicode glyphs

`unifont.bin` is a compact copy of the Unicode Basic Multilingual Plane glyphs
from **GNU Unifont 16.0.04** (<https://unifoundry.com/unifont/>):

- Source archive: `unifont-16.0.04.hex.gz`
  (SHA-256 `f9c8c7802453f47be02677176aeac2342ee96d354fad7a26cedcce48e68e1d9f`).
- Converted by `scripts/make_unifont.py`; each entry is a little-endian tagged
  code point plus a 16×16 (or 8×16) monochrome bitmap.
- Licence: SIL Open Font License 1.1, reproduced in `OFL-1.1.txt`; the font is
  dual-licensed by the Unifont project under the OFL 1.1 and GPLv2+ with the
  GNU font embedding exception. The full notice is in `THIRD-PARTY-NOTICES.md`.

The table is used only for authoring Unicode text that the built-in Latin
WinAnsi fonts cannot represent; existing PDFs are never rewritten with it.
