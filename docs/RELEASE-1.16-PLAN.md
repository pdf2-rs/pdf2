# Release window 1.16.0 — Features, Performance, Correctness, Security

Status: **open**, opened 2026-12-15 11:05 CET. The last release is `1.15.4`.
The policy is [`RELEASE-STRATEGY.md`](RELEASE-STRATEGY.md): one theme per
release, in sequence Features → Performance → Correctness → Security →
Features. A Features release in this window must bundle **several user-visible
features**, not a single small one; the 1.15.0 single-feature release was too
small. This window closes on the local clock at **15:00 CET**, regardless of
branch state.

## Timed slices

| Slot | Window | Cutoff | Contents |
| --- | --- | --- | --- |
| 1 | **Features** `1.16.0` | cut complete by 12:45 | Bundle: form appearance completion (multi-line wrapping, comb cells, choice selected-option display) **and** document metadata (public `PdfDate` parse/format, structured XMP metadata read, `pdf2 info` metadata reporting). |
| 2 | **Performance** `1.16.1` | cut complete by 13:30 | One measured hotspot improvement with unchanged output/API; names the measurement and the proof. |
| 3 | **Correctness** `1.16.2` | cut complete by 14:15 | One concrete wrong-output/parser fix reproduced before the fix and pinned by a regression test. |
| 4 | **Security** `1.16.3` | cut complete by 14:45 | One untrusted-input resource/recursion/parser finding with a bounded regression case; skip the slot if no real finding is ready. |
| 5 | **Close** | 15:00 | Verify `main`, CI, registries, GitHub releases, docs.rs and live Pages build; stop on the clock. |

## 1.16.0 bundle

### Form appearance completion

- **Multi-line `Tx`** (`/Ff` bit 12): split on newlines and wrap words/long
  runs to the widget width; place lines top-down with leading; quadding applies
  per line. Bounded by the value length and widget height.
- **Comb `Tx`** (`/Ff` bit 24 with `/MaxLen`): distribute up to `/MaxLen`
  characters into equal cells, each centred in its cell, rather than treating
  the value as one run.
- **Choice `Ch`** appearance: resolve the selected value through `/Opt`
  (string or `[export display]` pairs), draw the display text in the widget;
  unsupported choice shapes keep the `/NeedAppearances` hand-off.
- Fixture `forms-fill.pdf` grows a multi-line field, a comb field and a choice
  field; `tests/edit.rs` proves `/AP /N` contents and hand-off branches, and
  `crates/pdf2-render/tests/forms_fill.rs` proves the reopened pages draw the
  expected dark glyph pixels for each shape. Existing single-line/button/
  refusal tests stay green.

### Document metadata

- **`PdfDate`** (`src/object.rs` or a new module): parse and format PDF date
  strings (`D:YYYYMMDDHHmmSSOHH'mm'`, optional fields, `Z`/`+`/`-` offsets);
  malformed dates are refused with a named error. Unit tests cover full,
  truncated, UTC, offset, apostrophe and invalid forms.
- **Structured XMP read**: bounded parse of the catalog `/Metadata` packet for
  title, creator, description, producer, creation date and modification date
  (dc/pdf/xmp namespaces, element or attribute forms), exposed as a public
  `Document` method returning a typed metadata struct; existing raw
  `Document::metadata()` remains unchanged.
- **`pdf2 info`** prints and includes in `--json` the structured metadata when
  present, leaving the existing version/pages/encrypted/metadata fields intact;
  CLI tests cover a document with XMP and one without.
- Docs/ledger rows for `7.9`, `14.3` and `12.7` updated with the new coverage.

## Patch slice acceptance

2. **Performance**: before/after measured with a micro-benchmark or a
   `pdf2-bench` group; existing output/API unchanged; `cargo gate --full` green;
   baseline re-recorded only if fixture totals move and the reason is named.
3. **Correctness**: failing case named in the release notes and reproduced,
   regression test, gate green, docs/ledger updated where documented.
4. **Security**: crafted input that exceeded the bound now errors/reports
   within it; regression test and gate green.

## Close

Verify from current-state evidence at the cutoff: `main` commit and clean
tree, latest CI run, all four crates and npm at the final version, all five
GitHub releases, docs.rs status and the live Pages `build.json` revision — then
stop on the local clock at 15:00 even if a branch or PR is still queued.
