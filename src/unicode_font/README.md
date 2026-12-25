# Bundled Unicode glyphs

`unifont.bin` is a compact copy of the Unicode Basic Multilingual Plane and
supplementary-plane glyphs from **GNU Unifont 16.0.04**
(<https://unifoundry.com/unifont/>):

- Source archive: `font-builds/unifont_all-16.0.04.hex.gz`
  (SHA-256 `20e8b505f602488697979eefc69857f7f6106bceab702f5ac559f4f84e0e7494`),
  downloaded from <https://unifoundry.com/pub/unifont/unifont-16.0.04/font-builds/>.
- Regenerate directly from the gzip archive with
  `python3 scripts/make_unifont.py unifont_all-16.0.04.hex.gz src/unicode_font/unifont.bin`.
- Converted by `scripts/make_unifont.py`; each entry is a little-endian tagged
  code point plus a 16×16 (or 8×16) monochrome bitmap.
- Licence: SIL Open Font License 1.1, reproduced in `OFL-1.1.txt`; the font is
  dual-licensed by the Unifont project under the OFL 1.1 and GPLv2+ with the
  GNU font embedding exception. The full notice is in `THIRD-PARTY-NOTICES.md`.

The table is used only for authoring Unicode text that the built-in Latin
WinAnsi fonts cannot represent; existing PDFs are never rewritten with it.
