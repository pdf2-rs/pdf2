# Bundled standard-14 faces

`Pdf2Sans-*.ttf`, `Pdf2Serif-*.ttf` and `Pdf2Mono-*.ttf` are the bundled
standard-14 text faces used when a PDF has a Helvetica, Times or Courier font
with no embedded program.

- Source: Liberation fonts 2.1.5 (`liberation-fonts-ttf-2.1.5.tar.gz` from
  <https://github.com/liberationfonts/liberation-fonts/releases>), copyright
  2010 Google Corporation and 2012 Red Hat, Inc.
- Licence: SIL Open Font License 1.1 — the full text is in `LICENSE` in this
  directory and in `THIRD-PARTY-NOTICES.md`.
- Generation: each face was subset with `pyftsubset --unicodes='U+0020-007E,
  U+00A0-00FF,U+2013-2014,U+2018-201D,U+2022,U+2026,U+20AC,U+2030,
  U+2039-203A,U+2044,U+2122,U+FB01-FB02' --layout-features='' --no-hinting
  --desubroutinize`, then the `name` table was renamed `Pdf2Sans` / `Pdf2Serif`
  / `Pdf2Mono` so the OFL reserved-name clause is respected. Outlines and
  metrics are unchanged; the PDF document's `/Widths` still drives placement.
