# Third-party notices

The crate ships data it did not write. This file is the notice that has to travel
with it.

## Adobe CMap resources

`vendor/adobe-cmaps/` holds four of Adobe's CMap resources, and
`src/data/japan1_90ms_rksj.bin` and `src/data/gb1_gbk_euc_h.bin` are generated
from them by `cargo xtask cmaps`:

- `90ms-RKSJ-H` — Shift-JIS byte codes to Adobe-Japan1 CIDs.
- `UniJIS-UCS2-H` — UTF-16BE code units to the same CIDs, read backwards so a
  code finds its text.
- `GBK-EUC-H` — GBK byte codes to Adobe-GB1 CIDs (one- and two-byte code space).
- `UniGB-UCS2-H` — UTF-16BE code units to the same GB1 CIDs, read backwards so a
  code finds its text.

All four are used under Adobe's BSD-3-Clause licence, reproduced in full in
`vendor/adobe-cmaps/LICENSE.md` and summarised here:

```text
Copyright 1990-2023 Adobe. All rights reserved.

Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions are met:

1. Redistributions of source code must retain the above copyright notice, this
   list of conditions and the following disclaimer.
2. Redistributions in binary form must reproduce the above copyright notice,
   this list of conditions and the following disclaimer in the documentation
   and/or other materials provided with the distribution.
3. Neither the name of Adobe nor the names of its contributors may be used to
   endorse or promote products derived from this software without specific prior
   written permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS" AND
ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE IMPLIED
WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE
DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT HOLDER OR CONTRIBUTORS BE LIABLE FOR
ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES
(INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES;
LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON
ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT
(INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE OF THIS
SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
```

The generated table is a derived work: it contains no Adobe code, only the
code → text pairs the two resources imply, ranked so that an ordinary ideograph
wins over a compatibility variant.

## CCITT fax run-length tables

`src/fax.rs` carries the ITU-T T.4/T.6 white and black run-length code tables as
data. They were transcribed mechanically from [`hayro-ccitt` 0.5.0][hayro]
(Apache-2.0 OR MIT) rather than typed from memory — the facts are the standard's,
the transcription is a courtesy. `hayro-ccitt` itself is **not** a dependency: its
`rust-version` is 1.92, so only the tables travel.

[hayro]: https://crates.io/crates/hayro-ccitt/0.5.0

## PDFium's expected JBIG2 rasters (BSD-3-Clause)

`corpus/reference/bitmap-composite-and-xnor.pbm` is a PBM conversion of
`third_party/jbig2/bitmap-composite-and-xnor_expected.pdf.0.png` from
[`pdfium_tests`][pdfium_tests] at commit `2bcc4fdc9abe4c4c115c82c486ac4c46f1d474c5`
(fetched 2026-11-17), and the same raster stands for `bitmap-p32-eof` because
pdfium's two expected PNGs are byte-identical. It is a reference raster, not code:
`crates/pdf2-render/tests/jbig2.rs` compares our decode against it, and the file
ships nowhere — `corpus/` is excluded from the published crate.

The same BSD-3-Clause terms as Adobe's CMaps above cover it; the PDFium project's
notice is:

```text
Copyright 2014 PDFium Authors. All rights reserved.

Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions are
met:

   * Redistributions of source code must retain the above copyright
notice, this list of conditions and the following disclaimer.
   * Redistributions in binary form must reproduce the above
copyright notice, this list of conditions and the following disclaimer
in the documentation and/or other materials provided with the
distribution.
   * Neither the name of Google Inc. nor the names of its
contributors may be used to endorse or promote products derived from
this software without specific prior written permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS
"AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT
LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR
A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT
OWNER OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL,
SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT
LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES; LOSS OF USE,
DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY
THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT
(INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE
OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
```

[pdfium_tests]: https://pdfium.googlesource.com/pdfium_tests

## Bundled standard-14 faces — Liberation fonts (SIL OFL 1.1)

`crates/pdf2-render/src/data/liberation/` carries subsetted, renamed derivatives
of Liberation fonts 2.1.5 (Arimo, Tinos and Cousine), copyright 2010 Google
Corporation and 2012 Red Hat, Inc., downloaded from
<https://github.com/liberationfonts/liberation-fonts/releases>. They are
licensed under the SIL Open Font License, Version 1.1; the full licence text is
in `crates/pdf2-render/src/data/liberation/LICENSE`. The faces were subsetted to
the Latin/WinAnsi range and renamed `Pdf2Sans`, `Pdf2Serif` and `Pdf2Mono` under
the OFL reserved-name clause; the outlines and metrics are unchanged.

## Bundled Unicode glyphs — GNU Unifont (SIL OFL 1.1)

`src/unicode_font/unifont.bin` is a compact copy of the Basic Multilingual
Plane and supplementary-plane glyphs from **GNU Unifont 16.0.04**
(<https://unifoundry.com/unifont/>), converted by `scripts/make_unifont.py` from
the official `font-builds/unifont_all-16.0.04.hex.gz` archive (SHA-256
`20e8b505f602488697979eefc69857f7f6106bceab702f5ac559f4f84e0e7494`). GNU
Unifont is dual-licensed under the SIL Open Font License 1.1 and GPLv2+ with
the GNU Font Embedding Exception; the OFL 1.1 text is reproduced in
`src/unicode_font/OFL-1.1.txt`. The data is used only to generate fallback Type
3 glyphs for authored Unicode text; existing PDFs are never rewritten through
it.

## pdf.js `src/core/ccitt.js` (Apache-2.0) — structure reference

`src/fax.rs`'s two-dimensional decoder follows the *structure* of
`src/core/ccitt.js` from mozilla/pdf.js, pinned at tag `v1.10.100` (fetched
2026-11-16; Apache-2.0, and the notice above covers the licence). What was taken is
the shape of the algorithm: the coding line as a list of change positions whose
parity carries the run colour (`_addPixels`/`_addPixelsNeg`), the reference
position tracked as `a0` advances, and the order of the mode codes. No code was
copied verbatim — the Rust is written against the same model, and the mode tables
come from the T.4 tables already cited above.

## Compact ICC Profiles (CC0 1.0 Universal)

`tests/fixtures/make_output_intent_proof.py` embeds `DisplayP3-v2-micro.icc`
from `saucecontrol/Compact-ICC-Profiles` to give the non-PDF/A output intent a
transform distinct from the PDF/A sRGB profile:

- Profile: https://github.com/saucecontrol/Compact-ICC-Profiles/blob/master/profiles/DisplayP3-v2-micro.icc
- Licence: CC0 1.0 Universal, https://github.com/saucecontrol/Compact-ICC-Profiles/blob/master/license

The profile is used only as generated test data outside the root benchmark
corpus. The synthetic CMYK LUT profile in the same generator is original to
this repository and needs no external licence. Generated fixture data is outside
cargo-deny's dependency graph, so no licence allowance entry is required there.

The same CC0 1.0 terms cover
`crates/pdf2-render/src/data/icc/CGATS001Compat-v2-micro.icc`, vendored for the
opt-in `icc-default-cmyk` renderer feature. The downloaded file is 8,464 bytes,
SHA-256 `73e1ba37d2bad5bab2a964f40a9eed96209666efc067c3322626214bbef234a0`;
the complete license is beside it in `LICENSE-CC0.txt`.

- Profile: https://github.com/saucecontrol/Compact-ICC-Profiles/blob/master/profiles/CGATS001Compat-v2-micro.icc
- Primary source and format notes: https://github.com/saucecontrol/Compact-ICC-Profiles#cmyk
- License: https://github.com/saucecontrol/Compact-ICC-Profiles/blob/master/license
- CC0 legal text: https://creativecommons.org/publicdomain/zero/1.0/legalcode

This profile contains only the perceptual `A2B0` display mapping, modeled on
CGATS TR 001-1995 and the appearance of U.S. Web Coated (SWOP) v2. It is a
last-resort profile for viewing unmanaged CMYK, not a universal SWOP
replacement, not a conversion-to-CMYK profile, and not an implementation of the
other rendering intents.
