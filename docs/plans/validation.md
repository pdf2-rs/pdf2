# Conformance validation — a verdict, not an architecture

Deferred item: **conformance validation** (`docs/DEFERRED.md` §1, rank 13). This file is a
decision, as the round plan asked: what validation this crate can own and will, and what it
will not. It is written as a plan because the answer is "one of the two", with the work that
follows from it.

## Clause

There is **no single clause**: conformance is a family of external profiles (ISO 19005
PDF/A parts 1–4, PDF 2.0's own rules, PDF/UA) layered on ISO 32000-2. The *structural*
invariants underneath them are ordinary clauses this crate already reads: **`7.5.4`**
cross-reference table, **`7.5.5`** file trailer (`/Size`, `/Root`, `/Prev`), **`7.5.8`**
cross-reference streams (`/W`, `/Index`), **`7.3.8`** stream objects (`/Length` and its
extent), **`7.7.3`** page tree (`/Kids`, `/Count`, `/Parent`), **`7.6`** encryption.

## Verdict

**Structural checking, and profile conformance, both in `pdf2-cli`.** `check --strict`
answers "is the file self-consistent"; `check --profile pdfa-2b` (later, per part) answers
"does it conform to a profile". **This reverses the 2026-11-17 verdict**, which refused
profile conformance as a different product: the owner decided PDF/A is not an option to
drop, so the honest plan is the one below rather than a refusal with good reasons.

The two are separable, and the split is what keeps the second from becoming a project this
crate cannot carry: the structural checks are facts the parser already computes, and the
profile rules are a **table of clauses with a reference implementation to check them
against**.

`check` today is a *functional* test — open, walk the pages, decode each content stream,
extract text, report what fails (`crates/pdf2-cli/src/commands.rs:144`). It answers "can this
crate read the file", not "is the file self-consistent". Those are different questions and
the second is the one a writer, a pipeline or a reviewer asks before trusting a document.

The structural checks are cheap because the parser computes most of them already, and each
one is a fact, not a heuristic:

| Check | What it asserts | Where the fact lives |
| --- | --- | --- |
| xref integrity | every in-use entry resolves to an object whose header number and generation match, at the stated offset | `src/document.rs`'s `get_object`, run over every entry |
| `/Size` coherence | `/Size` ≥ the highest object number + 1, and no entry exceeds it | the trailer and the xref map |
| `/Prev` chain | terminates, with no cycle | `read_xref_chain` already bounds it at `MAX_XREF_SECTIONS` |
| stream extent | each stream's `/Length` matches the bytes before `endstream`, direct or indirect | `src/parser.rs`'s stream reader |
| page tree | walking `/Kids` reaches every leaf once, `/Count` equals the leaf count, each page has a `/MediaBox` | `src/page.rs`'s `collect_pages` |
| object streams | `/N` and `/First` agree with the entries the stream actually holds | `object_streams` in `src/document.rs` |
| encryption dictionary | the handler is one this crate resolves, and `/ID` is present when the revision needs it | `src/crypto.rs` |

**What profile conformance costs, stated before it is built.** The ISO 19005 rules per part
are: version gating, forbidden constructs, metadata conformance (**an XMP model this crate
does not have**), font embedding rules, colour space rules, and the part-specific structural
requirements. The reference is `veraPDF` **1.30** (Open Preservation Foundation), which is
Java, and it is the oracle — the same relationship poppler has with this crate's renderer, so
verification is external and this crate stays a pure-Rust reader.

**Where the work goes**: a `pdfa` module in `pdf2-cli` (the library stays the reader) that
walks the profile's clauses over the object model, with a finding per clause — the same shape
`--strict` uses, so a report names a clause rather than an opinion. The Rust prior art
(`pdf-compliance`, `page_validation`, `pdf-lint`/Arlington) is worth reading and not worth
depending on; none of it is a validator a pipeline would stake compliance on yet.

## Design (structural mode)

1. **`check --strict`** in `crates/pdf2-cli/src/commands.rs`: the existing functional run,
   plus the seven checks above. Each produces a named finding (`xref`, `size`, `prev`,
   `length`, `page-tree`, `objstm`, `encrypt`), never a bare "damaged".
2. **Every check is bounded**: the xref walk is capped by the object limit, `/Prev` by
   `MAX_XREF_SECTIONS`, the page tree by `page_limit` — a validator that can be made to hang
   by its input is worse than none.
3. **Exit codes**: `0` clean, `1` findings, `2` the file does not open — the same contract
   `check` has now, so a pipeline can adopt the mode without changing its own logic.
4. **JSON**: every finding carries the clause it tested (`"7.5.5"`), so a report can be
   traced to the rule rather than to our opinion.
5. **No repair**: the mode reports; it never rewrites (ADR 0006's incremental writer is the
   only write path, and a validator that silently fixes a file is a different tool).

## Acceptance

Fixtures are **built in the test and never committed**, for the same reason the decompression
bomb is (`tests/fixtures` is the benchmark's input set): a deliberately damaged file would be
decoded by every other measurement.

- **Each check has a case that trips it and one that does not**: a byte-offset shifted by
  one (`xref`), a `/Size` one short (`size`), a `/Prev` pointing at itself (`prev`), a
  `/Length` one too long (`length`), a `/Count` that disagrees with the walk (`page-tree`),
  an `/ObjStm` whose `/N` exceeds its contents (`objstm`), and a `/Encrypt` whose `/ID` is
  missing (`encrypt`). Every one asserts the *finding name and clause*, not just "failed".
- **PDF/A is measured against veraPDF, not against our reading of the clause**: a subset of
  the veraPDF corpus (CC BY 4.0) — one file per profile part and per expected verdict — is
  validated by both tools in CI, and the two verdicts agree case by case. A disagreement is
  the bug, whichever side has it.
- **The committed corpus is clean under `--strict`**: `cargo run -p pdf2-cli -- check
  --strict` over `corpus/tier-a/*.pdf` reports zero findings — the control that proves the
  checks are not trigger-happy. Files that fail this are a bug in the check, not in the file,
  until proven otherwise.
- **The functional mode is unchanged**: `check` without `--strict` produces byte-identical
  output on the corpus, so adopting the mode is opt-in.

## Rounds

1. **The checks and their fixtures** — `--strict`, the seven findings, the damaged-file tests
   built in the test, and the corpus-as-control run. One round if the parser exposes what it
   already knows; two if `/Length` and `/Size` need plumbing out.
2. **The output contract** — exit codes, the clause in every JSON finding, and the
   `docs/FEATURES.md` row for rank 13 that says what is in scope, with a link here. Half a
   round.
3. **PDF/A, per part** — the `pdfa` module in `pdf2-cli`, one part at a time (2b first: it is
   the one a pipeline asks for), each clause a named finding, each part gated on the veraPDF
   corpus subset agreeing case by case. One round per part, and the XMP model the metadata
   rules need is the first of them to land. **Progress 2026-12-15 (1.12.0):** the profile
   family is in `crates/pdf2-cli/src/validate.rs` — `pdfa-1b`, `pdfa-2b`, `pdfa-3b` and
   `pdfa-4` share the object-model clauses — and `cargo xtask verapdf-agreement` accepts
   `--profile`; the full XMP model and colour-space clauses remain the next round.
   **Progress 2026-12-20 (1.55.2):** structured XMP writing
   (`MutableDocument::set_metadata_fields` and `pdf2 set-metadata-fields`) and the
   `pdfa-info-sync` (ISO 19005-1 §6.7.3, PDF/A-1b only), output-intent profile
   `/N`/payload (`pdfa-output-intent-profile`, §6.2.2/§6.2.3), PDF/A-4 font
   embedding (`pdfa-font`, §6.2.10.4.1) and PDF/A-1b embedded-file
   (`pdfa-embedded-files`, §6.1.11) findings landed in
   `crates/pdf2-cli/src/validate_clauses.rs` and `validate_info.rs`, with tests in
   `crates/pdf2-cli/tests/pdfa_clauses.rs`. **Progress 2026-12-21:** the
   object-model graphics, transparency, action and annotation clauses landed in
   `crates/pdf2-cli/src/validate_objects.rs` and `validate_actions.rs`:
   `pdfa-extgstate` (§6.2.8/§6.2.5 transfer functions and `/HTP`/`/HTO`),
   `pdfa-transparency` and `pdfa-blend-mode` (§6.4 for PDF/A-1; §6.2.10/§6.2.9
   blend modes), `pdfa-image` (§6.2.4/§6.2.8/§6.2.7.1 image dictionaries),
   `pdfa-form-xobject`/`pdfa-xobject` (§6.2.5–6.2.6/§6.2.9/§6.2.8 Form and
   reference XObject restrictions), `pdfa-action` (forbidden and named actions,
   `/AA` dictionaries, Widget actions: §6.6.1–6.6.3/§6.5.1–6.5.2/§6.4.1) and
   `pdfa-annotation` (permitted subtypes, `/F` flags, PDF/A-1 `/CA`:
   §6.5.2–6.5.3/§6.3.1–6.3.2). The resource and action walks are bounded and
   cycle-safe. Generated damaged fixtures live behind
   `tests/fixtures/make_pdfa_damaged.py`; text and JSON CLI tests are in
   `crates/pdf2-cli/tests/pdfa_graphics.rs`. **Progress 2026-12-21 (night):**
   the remaining structural, metadata and embedded-file object-model clauses
   landed in `validate_structure.rs`, `validate_metadata.rs` and
   `validate_embedded.rs`: `pdfa-stream` (external-file stream keys, LZWDecode
   and non-Identity Crypt filters; §6.1.7/§6.1.10, §6.1.7.1/§6.1.7.2,
   §6.1.6.1/§6.1.6.2), `pdfa-optional-content` (PDF/A-1 `/OCProperties` ban,
   configuration `/Name` presence/uniqueness, `/AS` ban; §6.1.13/§6.9/§6.10),
   `pdfa-metadata-stream` (`/Type /Metadata`, `/Subtype /XML`, PDF/A-1
   uncompressed metadata, XMP `bytes`/`encoding` header attributes; §6.7.2/
   §6.7.5/§6.6.2.1/§6.7.2.1), `pdfa-xmp` (PDF/A-4 `pdfaid:rev` 2020 and no
   base-4 conformance; §6.7.3) and `pdfa-embedded-file` (`/F`/`/UF`,
   `/AFRelationship`, MIME `/Subtype`; §6.8/§6.9). All walks are bounded and
   cycle-safe; generated damaged fixtures and text/JSON tests are in
   `crates/pdf2-cli/tests/pdfa_structure.rs`. **Progress 2026-12-22:** the
   shared font-embedding check moved to `validate_fonts.rs` and now exempts
   Type 3 fonts and resolves Type 0 composite font programs through
   `/DescendantFonts` instead of treating every composite font as unembedded;
   it reports §6.3.4 (PDF/A-1), §6.2.11.4.1 (PDF/A-2/3) and §6.2.10.4.1
   (PDF/A-4). Clean/damaged generated fixtures and text/JSON tests live in
   `crates/pdf2-cli/tests/pdfa_fonts.rs`. **Progress 2026-12-22 (night):**
   the annotation-appearance and interactive-form clauses landed in
   `validate_forms.rs`: `pdfa-appearance` (required `/AP`, `/AP` key set only
   `/N`, and `/N` appearance stream versus Button state dictionary;
   §6.9-2/§6.5.3-4–6 for PDF/A-1, §6.3.3-1–4 for PDF/A-2/3/4) and
   `pdfa-form` (AcroForm `/NeedAppearances true`, `/XFA`, catalog
   `/NeedsRendering`; §6.9-1 for PDF/A-1, §6.4.1-3/§6.4.2-1/-2 for PDF/A-2/3,
   §6.4.1-2/§6.4.2-1/-2 for PDF/A-4). All walks are bounded and cycle-safe;
   generated clean and damaged fixtures (`pdfa2b-clean-forms.pdf`,
   `pdfa2b-damaged-forms.pdf`) and text/JSON tests are in
   `crates/pdf2-cli/tests/pdfa_forms.rs`. **Progress 2026-12-22 (late):**
   `validate_fonts.rs` now recurses through Form XObject `/Resources` (visited
   objects, depth and dictionary budgets), and PostScript XObject detection
   moved into the shared `validate_objects.rs` resource walker with the
   profile clauses §6.2.7 (PDF/A-1) and §6.2.9 (PDF/A-2/3) instead of the
   wrong page-only §6.1.3 check. Generated `pdfa2b-clean-nested.pdf` and
   `pdfa2b-damaged-nested.pdf` fixtures and `crates/pdf2-cli/tests/pdfa_nested_resources.rs`
   pin both. **Progress 2026-12-22 (extra):** `validate_info.rs` now checks
   `/Info /Keywords` against `pdf:Keywords` and `/Info /Creator` against
   `xmp:CreatorTool` for PDF/A-1b (`§6.7.3-5/-6`), closing the two remaining
   standard-field gaps; `pdfa1b-damaged-info-sync.pdf` and
   `crates/pdf2-cli/tests/pdfa_info_sync.rs` pin the text/JSON findings and the
   PDF/A-2 profile exclusion. **Progress 2026-12-22 (last):**
   `pdfa2b_output_intent` now checks PDF/A-1's `/S /GTS_PDFA1` requirement
   (§6.2.2-1) and the shared indirect `/DestOutputProfile` rule for multiple
   output intents (§6.2.2-2 / §6.2.3-2); `pdfa1b-damaged-output-intents.pdf`
   and `crates/pdf2-cli/tests/pdfa_output_intents.rs` pin the findings and the
   PDF/A-2 profile behavior. **Progress 2026-12-22 (correction):**
   `pdfa4_catalog_version` now reads the catalog `/Version` name object
   (ISO 32000-2 defines it as a name), so `/Version /1.7` trips §6.1.12-1 the
   way real files write it; `pdfa_clauses.rs` pins the name and string forms.
   **Progress 2026-12-22 (extra 2):**
   `validate_pdfa4.rs`, `validate_metadata.rs`, `validate_fonts.rs` and
   `validate_info.rs` add PDF/A-4 catalog `/Perms` keys (§6.1.11),
   `/DestOutputProfileRef` output-intent prohibition (§6.2.3), the XMP
   Identification namespace URI (§6.7.3), embedded Type 2 CIDFont
   `/CIDToGIDMap` (§6.2.10.3.2), and PDF/A-1b standard `/Info` keys (§6.7.3).
   Generated clean/damaged fixtures (`pdfa4-damaged-catalog.pdf`,
   `pdfa4-damaged-cidtogid.pdf`, `pdfa4-clean-catalog.pdf`,
   `pdfa1b-damaged-info-keys.pdf`) and text/JSON tests in
   `crates/pdf2-cli/tests/pdfa_extra.rs` pin them. **Progress 2026-12-22
   (correction):** `dates_equivalent` in `validate_info.rs` now compares UTC
   instants when both `/Info` and XMP dates carry timezone offsets, so
   `2020-01-01T00:00:00+01:00` and `2019-12-31T23:00:00Z` no longer produce a
   false `pdfa-info-sync` finding (§6.7.3); `pdfa_clauses.rs` pins both the
   equal-instant and differing-instant cases. **Progress 2026-12-22
   (completeness):** five more clause groups landed with bounded, cycle-safe
   walks: `pdfa-device-colour` (content-stream `rg`/`RG`/`k`/`K`/`g`/`G` and
   `cs`/`CS` device space use with Default colour-space, RGB/CMYK output-intent
   and PDF/A-4 transparency blending-space handling; §6.2.3.3 for PDF/A-1,
   §6.2.4.3 for PDF/A-2/3/4) in `validate_colour.rs`; `pdfa-halftone`
   (`/HalftoneType` 1/5, no `/HalftoneName`, no primary/default
   `/TransferFunction`; §6.2.5 for PDF/A-2/3/4) in `validate_halftone.rs`;
   `pdfa-font-dict` (`/Type /Font`, valid `/Subtype`, `/BaseFont` and
   `/FontFile3` subtype; §6.3.2/§6.2.11.2/§6.2.10.2) in `validate_fonts.rs`;
   `pdfa-embedded-association` (every `/EF` filespec associated from an `/AF`
   array; §6.8 for PDF/A-3) in `validate_embedded.rs`; and `pdfa-oc-order`
   (configuration `/Order` lists every OCG; §6.9 for PDF/A-2/3, §6.10 for
   PDF/A-4) in `validate_oc.rs`. Generated clean/damaged fixture pairs behind
   `tests/fixtures/make_pdfa_validation.py` and text/JSON tests in
   `crates/pdf2-cli/tests/pdfa_validation_completeness.rs` pin them.
   **Progress 2026-12-22 (wave 9):** five further clause groups with bounded,
   cycle-safe walks: `pdfa-prohibited` (catalog `/Names /AlternatePresentations`,
   page `/PresSteps`, catalog `/Requirements`; §6.10–§6.11 for PDF/A-2/3,
   §6.11–§6.12 for PDF/A-4) in `validate_prohibited.rs`;
   `pdfa-rendering-intent` (`ri`, image `/Intent`, ExtGState `/RI`; §6.2.9 for
   PDF/A-1, §6.2.6 for PDF/A-2/3) in `validate_intent.rs`;
   `pdfa-xmp-encoding` (every metadata stream must be UTF-8; §6.6.2.1 for
   PDF/A-2/3, §6.7.2.1 for PDF/A-4) in `validate_xmp_encoding.rs`;
   `pdfa-embedded-compliance` (PDF/A-2 §6.8 requires embedded files to be
   PDF/A-1/2; PDF/A-4 §6.9 requires PDF/A-1/2/4) in
   `validate_embedded_pdfa.rs`; and `pdfa-limits` (`q`/`Q` nesting ≤ 28;
   §6.1.12 for PDF/A-1, §6.1.13 for PDF/A-2/3, plus page boundaries 3–14400
   units) in `validate_limits.rs`. Generated clean/damaged pairs behind
   `tests/fixtures/make_pdfa_validation2.py` and text/JSON tests in
   `crates/pdf2-cli/tests/pdfa_validation_wave9.rs` pin them.
   **Progress 2026-12-22 (wave 10):** five further clause groups with bounded,
   cycle-safe walks: `pdfa-icc-based` (ICCBased colour spaces must embed an ICC
   profile stream with a valid device class, colour space, version and `/N`;
   §6.2.3.2 for PDF/A-1, §6.2.4.2 for PDF/A-2/3/4) in `validate_icc.rs`;
   `pdfa-separation` (DeviceN/NChannel spot colorants defined in `/Colorants`,
   same-name Separation alternate/tint consistency; §6.2.4.4 for PDF/A-2/3/4)
   in `validate_separation.rs`; `pdfa-font-encoding` (TrueType symbolic
   `/Encoding` prohibition and non-symbolic `/WinAnsiEncoding` or
   `/MacRomanEncoding` base encoding; §6.3.7 for PDF/A-1, §6.2.11.6 for
   PDF/A-2/3, §6.2.10.6 for PDF/A-4) in `validate_font_encoding.rs`;
   `pdfa-composite-font` (embedded CMap requirement, `/WMode` agreement,
   permitted `/UseCMap`, CIDSystemInfo consistency and Type 2 CIDFont
   `/CIDToGIDMap`; §6.3.3.1–§6.3.3.3, §6.2.11.3.1–§6.2.11.3.3 and
   §6.2.10.3.1–§6.2.10.3.3) in `validate_composite.rs`; and
   `pdfa-inline-image` (inline image filter subset and PDF/A-4 `/L` length;
   §6.1.10 for PDF/A-2/3, §6.1.9 for PDF/A-4) in `validate_inline.rs`.
   Generated clean/damaged pairs behind `tests/fixtures/make_pdfa_validation3.py`
   and text/JSON tests in `crates/pdf2-cli/tests/pdfa_validation_wave10.rs`
   pin them. **Progress 2026-12-23 (wave 11):** five further clause groups with
   bounded, cycle-safe walks: `pdfa-content-operator` (undefined content-stream
   operators even inside `BX`/`EX`; §6.2.10 for PDF/A-1, §6.2.2 for
   PDF/A-2/3/4) and `pdfa-content-resource` (resource-referencing operators
   require a Resources dictionary and its named entry; §6.2.2 for
   PDF/A-2/3/4) in `validate_content.rs`; `pdfa-utf8-names` (font,
   Separation/DeviceN colorant and structure type names valid UTF-8 after
   `#xx` expansion; §6.1.8 for PDF/A-2/3, §6.1.7 for PDF/A-4) in
   `validate_utf8_names.rs`; `pdfa-value-limits` (integer and real ranges,
   string and name lengths, PDF/A-1 array/dictionary capacity, the
   indirect-object ceiling and DeviceN component counts; §6.1.12 for PDF/A-1,
   §6.1.13 for PDF/A-2/3) in `validate_value_limits.rs`; and
   `pdfa-icc-identity` (a CMYK destination ICCBased profile shall not be
   identical to the output-intent or current transparency blending profile;
   §6.2.4.2 for PDF/A-4) in `validate_icc_identity.rs`. Generated clean/damaged
   pairs behind `tests/fixtures/make_pdfa_validation4.py` and text/JSON tests
   in    `crates/pdf2-cli/tests/pdfa_validation_wave11.rs` pin them.
   **Progress 2026-12-23 (wave 12):** four further clause groups with bounded,
   cycle-safe walks: `pdfa-perms` (`/Perms` may carry only `/UR3` and
   `/DocMDP`, and a `/DocMDP` signature reference dictionary may not carry the
   legacy `DigestLocation`/`DigestMethod`/`DigestValue` keys; §6.1.12 for
   PDF/A-2/3) in `validate_permissions.rs`; `pdfa-signature` (a signature
   dictionary's `/ByteRange` must cover the entire file except the signature
   value; §6.4.3-1 for PDF/A-2/3) in `validate_signature.rs`;
   `pdfa-jpeg2000` (`/JPXDecode` images: colour-channel count 1/3/4, colour
   space specifications and their APPROX field, permitted colr METH values, no
   CIEJab enumerated colour space, and bit-depth range/uniformity;
   §6.2.8.3 for PDF/A-2/3, §6.2.7.3 for PDF/A-4) in `validate_jpeg2000.rs`;
   and `pdfa-overprint` (overprint mode `/OPM 1` with an ICCBased CMYK fill or
   stroke colour while the matching overprinting flag is enabled;
   §6.2.4.2-2 for PDF/A-2/3/4) in `validate_overprint.rs`. Generated
   clean/damaged pairs behind `tests/fixtures/make_pdfa_validation5.py` and
   text/JSON tests in `crates/pdf2-cli/tests/pdfa_validation_wave12.rs` pin
   them. **Progress 2026-12-23 (wave 13):** five further clause groups with
   bounded walks: `pdfa-identification-schema` (the PDF/A Identification
   namespace must be bound to the `pdfaid` prefix; §6.7.11 for PDF/A-1,
   §6.6.4 for PDF/A-2/3, §6.7.3 for PDF/A-4) in
   `validate_identification_schema.rs`; `pdfa-hex-string` (hexadecimal strings
   need an even count of digits in `0`–`9`/`A`–`F`/`a`–`f`; §6.1.6 for
   PDF/A-1/2/3, §6.1.5 for PDF/A-4) in `validate_hex_strings.rs`;
   `pdfa-font-subset` (six-uppercase-letter subset tags and descriptor
   `/FontName` matching `/BaseFont`; §6.3.5 for PDF/A-1, §6.2.11.4.2 for
   PDF/A-2/3, §6.2.10.4.2 for PDF/A-4) in `validate_font_subset.rs`;
   `pdfa-cid-system-info` (CIDFont Supplement at least the embedded CMap's and
   predefined CMap Registry/Ordering family; §6.3.3.x, §6.2.11.3.x,
   §6.2.10.3.x) in `validate_cid_system_info.rs`; and `pdfa-indexed-base`
   (an Indexed base cannot be Indexed or Pattern, and a device base requires
   the matching output intent or Default colour space; §6.2.3.3 for PDF/A-1,
   §6.2.4.5 for PDF/A-2/3/4) in `validate_indexed_base.rs`. Generated
   clean/damaged pairs behind `tests/fixtures/make_pdfa_validation6.py` and
   text/JSON tests in `crates/pdf2-cli/tests/pdfa_validation_wave13.rs` pin
   them. **Progress 2026-12-23 (wave 14):** five further clause groups with
   bounded raw and content walks: `pdfa-xref-format` (single EOL after the
   `xref` keyword, no whitespace before it and no extra EOL before the
   subsection header; §6.1.4) in `validate_file_syntax.rs`;
   `pdfa-indirect-object` (object number preceded by EOL, single whitespace
   between number/generation and generation/`obj`, `obj` followed by EOL and
   `endobj` preceded/followed by EOL; §6.1.8 for PDF/A-1/4, §6.1.9 for
   PDF/A-2/3) in `validate_file_syntax.rs`; `pdfa-stream-syntax` (`stream`
   followed by CRLF/LF without extra whitespace and `endstream` preceded by
   EOL; §6.1.7 for PDF/A-1, §6.1.7.1 for PDF/A-2/3, §6.1.6.1 for PDF/A-4) in
   `validate_file_syntax.rs`; `pdfa-inline-image-props` (inline image
   `/Interpolate` not true and `/Intent` a standard rendering intent; §6.2.4
   for PDF/A-1, §6.2.8.1 for PDF/A-2/3, §6.2.7.1 for PDF/A-4) in
   `validate_inline_props.rs`; and `pdfa-image-colour` (Image XObject and
   inline image device colour spaces need a matching Default colour space or
   output intent; §6.2.3.3 for PDF/A-1, §6.2.4.3 for PDF/A-2/3/4) in
   `validate_image_colour.rs`. Generated clean/damaged pairs behind
   `tests/fixtures/make_pdfa_validation7.py` and text/JSON tests in
   `crates/pdf2-cli/tests/pdfa_validation_wave14.rs` pin them.
   **Progress 2026-12-23 (wave 15):** four further clause groups with bounded
   walks: `pdfa-font-widths` (simple fonts carry integer `/FirstChar` and
   `/LastChar` and a `/Widths` array of `LastChar - FirstChar + 1` entries,
   standard 14 exempt; §6.3.2 for PDF/A-1, §6.2.11.2 for PDF/A-2/3,
   §6.2.10.2 for PDF/A-4) in `validate_font_widths.rs`; `pdfa-notdef`
   (text-showing operators `Tj`/`TJ`/`'`/`"` referencing a code mapped to
   `.notdef` by a simple font's `/Encoding /Differences`; §6.2.11.8 for
   PDF/A-2/3, §6.2.10.9 for PDF/A-4) in `validate_notdef.rs`;
   `pdfa-trailing-data` (no data after the last `%%EOF` marker except a
   single optional EOL; §6.1.3 for PDF/A-1/2/3) in `validate_trailing_data.rs`;
   and `pdfa-tounicode` (a PDF/A-4 `/ToUnicode` CMap's values must be
   non-zero and not U+FEFF or U+FFFE; §6.2.10.7) in `validate_tounicode.rs`.
   Generated clean/damaged pairs behind
   `tests/fixtures/make_pdfa_validation8.py` and text/JSON tests in
   `crates/pdf2-cli/tests/pdfa_validation_wave15.rs` pin them.

   **Progress 2026-12-23 (wave 18):** five further clause groups distinct
   from waves 11–15: `pdfa-type3-font` (Type 3 font dictionary entries and
   path-only glyph procedures; §6.3.6 for PDF/A-1, §6.2.11.5 for PDF/A-2/3,
   §6.2.10.5 for PDF/A-4) and `pdfa-font-program` (embedded font program
   format matches the Type 1, TrueType or CIDFontType0/CIDFontType2 subtype;
   §6.3.4/§6.2.11.4.2/§6.2.10.4.2) in `validate_font_program.rs`;
   `pdfa-black-generation` (ExtGState `/BG`, `/BG2`, `/UCR` and `/UCR2`
   prohibition; §6.2.8 for PDF/A-1, §6.2.5 for PDF/A-2/3/4) in
   `validate_extgstate_keys.rs`; `pdfa-annotation-dict` (annotation `/Subtype`
   name and four-number `/Rect`; §6.5.2 for PDF/A-1, §6.3.1 for PDF/A-2/3/4)
   and `pdfa-form-field` (valid or `/Parent`-inherited `/FT` field type; §6.9
   for PDF/A-1, §6.4.1 for PDF/A-2/3/4) in `validate_annotation_dict.rs`.
   Generated clean/damaged pairs behind `tests/fixtures/make_pdfa_validation9.py`
   and text/JSON tests in `crates/pdf2-cli/tests/pdfa_validation_wave18.rs`
   pin them. **Progress 2026-12-24 (wave 19):** three further clause groups:
   `pdfa-truetype-cmap` (an embedded TrueType font program carries a `cmap`
   table; §6.3.4 for PDF/A-1, §6.2.11.4.2 for PDF/A-2/3, §6.2.10.4.2 for
   PDF/A-4) in `validate_truetype_cmap.rs`, `pdfa-truetype-cmap-encoding`
   (the embedded TrueType `cmap` encoding records match the font's symbolic
   flag; §6.3.7 for PDF/A-1, §6.2.11.6 for PDF/A-2/3, §6.2.10.6 for
   PDF/A-4) in `validate_truetype_cmap_encoding.rs`, and `pdfa-ocg-name`
   (optional-content group dictionaries carry a non-empty `/Name` text string
   and `/Intent` `/View` or `/Design`; §6.9 for PDF/A-2/3, §6.10 for
   PDF/A-4) in `validate_ocg_name.rs`. Generated clean/damaged pairs behind
   `tests/fixtures/make_pdfa_validation10.py` and text/JSON tests in
   `crates/pdf2-cli/tests/pdfa_validation_wave19.rs` pin them. **Progress
   2026-12-24 (wave 20):** five further clause groups with bounded walks:
   `pdfa-output-intent-class` (the profile named by an output intent's
   `/DestOutputProfile` must be an output or monitor ICC profile; §6.2.3) in
   `validate_output_intent_class.rs`; `pdfa-page-transparency` (without a
   PDF/A output intent, a page using transparency needs a `/Group /CS`
   blending colour space; §6.2.10 for PDF/A-2/3, §6.2.9 for PDF/A-4) in
   `validate_page_transparency.rs`; `pdfa-annotation-blend` (annotation `/BM`
   values must be ISO 32000 blend modes; §6.2.10/§6.2.9) in
   `validate_annotation_blend.rs`; `pdfa4-perms-docmdp` (PDF/A-4 permits only
   `/DocMDP` in the catalog `/Perms` dictionary; §6.1.11) in
   `validate_pdfa4_perms.rs`; and `pdfa4-output-intent-count` (at most one
   PDF/A output intent; §6.2.3) in `validate_output_intent_count.rs`. The
   existing `pdfa4-clean-catalog.pdf` fixture now drops `/UR3` from `/Perms`
   to match the PDF/A-4 rule. Generated clean/damaged pairs behind
   `tests/fixtures/make_pdfa_validation11.py` and text/JSON tests in
   `crates/pdf2-cli/tests/pdfa_validation_wave20.rs` pin them. **Progress
   2026-12-24 (wave 21):** five further PDF 2.0 conformance checks with
   bounded walks: `pdf2-page-labels` (catalog `/PageLabels` number tree keys
   strictly ascend and each label dictionary's `/S`, `/St` and `/P` are typed;
   §12.4.2) in `validate_page_labels.rs`; `pdf2-form-field-name` (sibling
   form fields have distinct non-empty `/T` partial names; §12.7.3.2) in
   `validate_form_names.rs`; `pdf2-choice-options` (choice `/Opt` entries are
   text strings or two-string export/display arrays and `/I` indices are in
   range; §12.7.4.4) in `validate_choice_options.rs`; `pdf2-stream-filter`
   (stream `/Filter` names and `/DecodeParms` shapes agree; §7.3.8.2) in
   `validate_stream_filters.rs`; and `pdf2-annotation-quadpoints` (annotation
   `/QuadPoints` is a non-zero multiple of eight numbers; §12.5.6.5) in
   `validate_quadpoints.rs`. Generated clean/damaged pairs behind
   `tests/fixtures/make_pdfa_validation12.py` and text/JSON tests in
   `crates/pdf2-cli/tests/pdfa_validation_wave21.rs`    pin them. **Progress 2026-12-24 (wave 22):** five further clause groups with bounded walks:
   `pdfa-signature-subfilter` (PDF/A-2/3 signature `/SubFilter` is
   `/adbe.pkcs7.detached` or `/ETSI.CAdES.detached`; §6.4.3) in
   `validate_signature_subfilter.rs`; `pdfa-appearance-bbox` (normal
   appearance streams carry a four-number `/BBox`; §6.3.3 for PDF/A-2/3/4) in
   `validate_annotation_bbox.rs`; and the PDF 2.0 annotation clauses
   `pdf2-annotation-opacity` (`/CA` in 0..1), `pdf2-annotation-popup`
   (`/Popup` targets a Popup annotation and a Popup carries `/Parent`) and
   `pdf2-annotation-reply` (`/IRT` targets an annotation and `/RT` is `/R` or
   `/G`; ISO 32000-2 §12.5.3) in `validate_annotation_opacity.rs`,
   `validate_annotation_popup.rs` and `validate_annotation_reply.rs`.
   Generated clean/damaged pairs behind `tests/fixtures/make_pdfa_validation13.py`
   and text/JSON tests in `crates/pdf2-cli/tests/pdfa_validation_wave22.rs`
   pin them. **Progress 2026-12-24 (wave 24):** five bounded PDF 2.0
   navigation and structure clause groups: `pdf2-outline` (outline item
   `/Title`, `/Parent` and `/Count`; §12.3.3) in `validate_outline.rs`;
   `pdf2-destination` (explicit destination arrays and fit-type argument
   counts; §12.3.2.2) in `validate_destination.rs`; `pdf2-action-dictionary`
   (action `/S` and `/Next` shape; §12.6.2) in `validate_action_dict.rs`;
   `pdf2-page-transition` (page `/Trans` style and timing; §12.4.4) in
   `validate_page_transition.rs`; and `pdf2-name-tree` (name-tree `/Names`,
   `/Limits` and `/Kids`; §7.9.6) in `validate_name_tree.rs`, dispatched by
   `validate_wave24.rs`. Generated clean/damaged pairs behind
   `tests/fixtures/make_pdfa_validation14.py` and text/JSON tests in
   `crates/pdf2-cli/tests/pdfa_validation_wave24.rs` pin them. **Progress
   2026-12-24 (wave 25):** five bounded presentation-detail clauses:
   `pdf2-annotation-border` (annotation `/Border` styles and values; §12.5.4)
   in `validate_annotation_border.rs`; `pdf2-annotation-colour` (annotation
   `/C`/`/IC` colour arrays; §12.5.3) in `validate_annotation_colour.rs`;
   `pdf2-page-tabs` (page `/Tabs` tab-order names; §7.7.3.3) in
   `validate_page_tabs.rs`; `pdf2-catalog-display` (catalog `/PageMode` and
   `/PageLayout` names; §7.7.2) in `validate_catalog_display.rs`; and
   `pdf2-viewer-preferences` (`/ViewerPreferences` flags and name modes;
   §12.2) in `validate_viewer_preferences.rs`, dispatched by
   `validate_wave25.rs`. Generated clean/damaged pairs behind
   `tests/fixtures/make_pdfa_validation15.py` and text/JSON tests in
   `crates/pdf2-cli/tests/pdfa_validation_wave25.rs` pin them. **Progress
   2026-12-26 (wave 16):** `pdfa-xmp-syntax` checks XML and the implemented
   XMP package shape, and `pdfa-xmp-extension` checks discovered PDF/A-1/2/3
   extension-schema containers, schemas, properties, types and fields through
   the shared bounded `pdf2::xmp_xml` read model. PDF/A-4 dispatches syntax only,
   and PDF/A-1 metadata `/Filter` rejection includes non-catalog streams.
   **Audit fixes 2026-12-26:** strict parsing now covers attribute separation,
   QNames, XML 1.0 characters and names, XML-only whitespace, declarations,
   entity decoding, line-end/attribute normalization and aggregate allocation
   bounds. Public limits are 1 MiB input, 128 depth, 16,384 elements, 256
   attributes/element, 32,768 total nodes (including comments/CDATA/PIs), 65,536
   total attributes and 4 MiB decoded-tree bytes. Legacy preservation keeps its
   lexical/namespace leniency; both modes share the resource bounds.
   Identification uses parsed expanded properties and decoded namespace
   declarations, not raw byte markers. Metadata object/stream exhaustion emits
   findings in syntax, extension, encoding and PDF/A-1 filter rules, with the
   catalog slot reserved. Every secondary XMP decode is capped at 1 MiB during
   filtering. Extension candidates exclude namespace declarations and match the
   extension URI exactly; damaged containers in extension context remain visible.
   Standardized types are profile-specific, custom types come only from valid
   `pdfaSchema:valueType` sequences, RDF shorthand/reserved attributes are
   checked, and required URIs validate RFC 3986 characters, percent escapes and
  IP-literal brackets (not scheme-specific semantics).
   `properties`, `property_values`, `has_property` and `Element::simple_text`
   expose decoded, normalized, untrimmed values for the Info/XMP comparison
   follow-up. Reads are limited to attributes and direct child elements of
   direct `rdf:Description` children of the top-level `rdf:RDF`; nested struct
   fields are ignored. Identification prefix/namespace checks use those actual
   properties, not unused declarations. Structured values remain in the tree.
   Regressions live in `src/xmp_xml/conformance_tests.rs`,
   `crates/pdf2-cli/tests/pdfa_validation_xmp_audit.rs` and generated fixtures
   from `make_pdfa_xmp_audit.py`, called through `make_pdfa_validation16` and the
   `make_pdfa_damaged(write)` chain used by `cargo fixtures`.
   **Implemented boundary:** this is not full PDF/A or RDF Schema conformance.
   Extension-property membership and property-value correctness remain deferred,
   as do per-profile veraPDF corpus slices beyond PDF/A-2b; `ok:true` covers only
   the implemented checks.
   **Info/XMP follow-up 2026-12-26:** PDF/A-1b §6.7.3 non-date comparisons use
   the strict shared `pdf2::xmp_xml` tree and its expanded top-level property
   view. Simple values and direct RDF container items retain decoded,
   normalized, untrimmed text; nested wrappers are not flattened, and `/Info
   /Author` requires one `dc:creator` item. Strict XML failures remain owned by
   `pdfa-xmp-syntax`. `make_pdfa_info_whitespace.py` and the CLI/unit regressions
   cover alternate prefixes, predefined/numeric entities, CDATA, comments,
   nested markup, one-sided whitespace and creator cardinality.

   **Measured veraPDF agreement 2026-12-26:** the veraPDF corpus `staging`
   tree and CLI 1.31.270 were run locally with `cargo xtask verapdf-agreement`
   over the four gated slices. PDF/A-2b §6.1.2 File header: 10 agree, 0
   disagree, 0 unparseable; §6.1.3 File trailer: 5/0/0; §6.2.9.3 PostScript
   XObjects: 1/0/0; PDF/A-1b §6.7.3 Document information dictionary: 17/0/0;
   total **33 agree, 0 disagree, 0 unparseable**. Other corpus clauses and
   profiles remain outside these measured slices.
