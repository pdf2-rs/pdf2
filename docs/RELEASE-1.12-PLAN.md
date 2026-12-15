# Release window 1.12.0 — Features

Status: **open**, opened 2026-12-15 after `1.11.0` (Performance) shipped. The
previous release was `1.11.0`; the next window after this one is Performance.
The policy is [`RELEASE-STRATEGY.md`](RELEASE-STRATEGY.md): while this window is
open only feature work — and the documentation, CI and tests the features need
— merges to `main`. Correctness, performance and security work waits for its
own window unless it is part of a feature's implementation.

`1.12.0` is a **minor** release: every track below adds a capability or public
API. All five artefacts still move at one number ([ADR 0009](adr/0009-one-version-per-group.md)).

## Starting state, measured 2026-12-15

- `main` is `d8da798` (the post-release CI fix on top of the `1.11.0` tag at
  `26d208f`); `cargo gate --full` is green and the live demo is `1.11.0`.
- The renderer still draws every base-14 font with its 5×7 bitmap alphabet
  (`crates/pdf2-render/src/font.rs`'s `builtin_glyph`). `ShowText-ShadingPattern.pdf`
  measures **21.271 mean against the engines' 1.400** because its standard-14
  rows use the fallback (`docs/RENDERING-QUALITY.md`), and the standard-14 plan
  is a refusal, not scheduled work (`docs/plans/standard-14-fonts.md`).
- `MutableDocument::set_text` writes `/V` and asks viewers to regenerate the
  appearance with `/NeedAppearances true`; a saved text field has no new `/AP`
  stream (`src/edit.rs`). The button half already authors `/AS` because the
  document supplies the appearance states.
- `pdf2 check --profile` knows `pdfa-2b` and `pdfa-4`; the remaining PDF/A-2b
  clauses (colour spaces, the full XMP metadata model), PDF/A-1b and PDF/A-3b,
  and the wider veraPDF agreement remain in `docs/plans/validation.md`.
  `tier-b.yml` currently gates only the 2b file-header, trailer and PostScript
  XObject corpus slices.

## Scope

Three tracks. F1 is the headline fidelity feature and F2 depends on it; F3 is
independent and can run in parallel. Each track has its own rounds and proof.

| Track | Capability | Why now (evidence) | Depends on |
| --- | --- | --- | --- |
| **F1** | **Real standard-14 outlines** | Standard-14 text is visibly wrong today (5×7 bitmap; **21.271 vs 1.400** mean on `ShowText-ShadingPattern.pdf`). The licence and size questions have named answers (Liberation faces, OFL-1.1, ≈57 KiB compressed for three regular faces by the existing bound) and a spike method. | Owner approval of OFL-1.1; measurement round |
| **F2** | **Form text appearance regeneration** | `set_text` currently leaves a text field without a new `/AP` and relies on `/NeedAppearances true`, which some viewers ignore. The button path already proves the overlay writer and appearance selection. | F1 (our renderer must draw the generated Helvetica, Times and Courier appearances correctly) |
| **F3** | **PDF/A profile completion** | `check --profile` is opt-in and useful today, but the profile model still omits the XMP metadata schema, colour-space clauses, PDF/A-1b and PDF/A-3b, and gates only three 2b corpus slices. A validator with undocumented gaps is worse than one that names them. | — |

**Night-shift slice (2026-12-15).** To fit a release train into the
00:26–06:00 window, `1.12.0` ships **F3's profile family**: `pdfa-1b`,
`pdfa-2b`, `pdfa-3b` and `pdfa-4` through the shared object-model clauses and
the `check --profile` selector, with the XMP/colour-space remainder recorded
in `docs/plans/validation.md`. **F1** (standard-14 outline faces) ships in
`1.13.0`; **F2** (form text appearance regeneration) moves to the following
Features window after its dependency has landed.

### F1 — Standard-14 fonts with real outlines

**Decision required before implementation.** Lift the standard-14 refusal by
adding `OFL-1.1` to `deny.toml`'s allow-list and recording the Liberation
(Arimo / Tinos / Cousine) notice in `THIRD-PARTY-NOTICES.md`, with the exact
font version and source recorded beside the generated data. The existing plan
([`docs/plans/standard-14-fonts.md`](plans/standard-14-fonts.md)) is the design
starting point; its 2026-11-17 refusal is superseded if this decision is
granted.

**Rounds**

1. **Licence and size spike (decision round).** Add OFL-1.1 and the notice;
   vendor the chosen Liberation faces with provenance; run the ADR 0005 spike
   (embed behind a temporary feature, build the npm and demo bundles, measure
   raw and gzip, then revert) and record the delta in `docs/PERFORMANCE.md`.
   Choose the smallest face set that covers Latin-1/WinAnsi for the three
   families; if the measured delta does not fit the bundle with headroom,
   subset the faces or take a non-default `base14` feature and record the
   trade-off in the same table. No implementation code merges before the
   number and the choice are recorded.
2. **Face loader and mapping.** Add `Font::Base14` beside the existing font
   variants, fed by the embedded programs and selected from the standard-14
   names (`Helvetica`, `Times`, `Courier` and their bold/italic styles).
   `/Widths` keeps driving advances; a face supplies shapes only. Symbol and
   ZapfDingbats stay on the honest fallback and are named in the page report
   rather than drawn as wrong glyphs.
3. **Proof and re-bless.** Add a generated fixture whose standard-14 text has
   arithmetic advances and recognisable glyph shapes; add
   `ShowText-ShadingPattern.pdf` to the oracle cases; re-bless every affected
   golden with the before/after and the clause that justifies it; update
   `docs/RENDERING.md`, `docs/RENDERING-QUALITY.md`, the README rendering
   summary and the size budgets beside their constants.

**Acceptance**

- `cargo test -p pdf2-render` passes with the new base-14 fixture; the
  existing embedded-font and text fixtures are unchanged.
- `ShowText-ShadingPattern.pdf` is inside the calibrated 4×4 tolerance and
  its 1×1 mean moves from **21.271** toward the engines' **1.400**; the
  measurement is recorded in `docs/RENDERING-QUALITY.md`.
- `cargo run -p pdf2-cli -- render` of the base-14 fixture draws outlines, not
  the 5×7 alphabet; `cargo xtask wasm-package` passes the budgets recorded by
  the spike.
- `cargo gate --full` passes, including the `no_std` builds.

**Non-goals:** bundled faces for Symbol/ZapfDingbats (no metric-compatible
permissive face in hand); system-font discovery; font subsetting or embedding
in the writer.

### F2 — Form text appearance regeneration

**Scope:** single-line `Tx` fields whose `/DA` and `/DR` font resource can be
resolved. The generated `/AP /N` is a Form XObject carrying `/BBox`,
`/Resources`, the text matrix and the `/DA` font, size, colour and quadding;
the widget's normal appearance is replaced through the overlay model. Choice,
multi-line and comb fields keep the existing `/NeedAppearances true` hand-off
and are listed in the docs as not regenerated in this round.

**API rule:** keep `MutableDocument::set_text(name, value, need_appearances)`'s
existing contract. With `None`, regenerate when this window's supported shape
is present, otherwise fall back to setting `/NeedAppearances true` as today;
`Some(true)` preserves the old hand-off explicitly; `Some(false)` attempts
regeneration and returns the named refusal when it cannot. The existing
field-name, type and signature refusals stay.

**Rounds**

1. Parse the inherited `/DA` and the `/DR` font resource, build the appearance
   content stream for the field's widget rectangle, and write `/AP /N`
   (including a shared `/Resources` dictionary) without disturbing the field
   dictionary's `/V`.
2. Integrate with `save_incremental`, preserve encrypted bases, add the
   fallback/refusal tests, and render the reopened saved file with the base-14
   faces to prove the new value is drawn without viewer regeneration.

**Acceptance**

- `tests/fixtures/forms-fill.pdf` round-trips `Name.First = Ada` through
  `save_incremental`; the reopened page renders the new value, and the
  widget's `/AP /N` is a stream rather than the pre-fill value.
- `/AcroForm /NeedAppearances` is not set to `true` when the appearance was
  regenerated; a field with no resolvable `/DA` still sets it and reports the
  fallback. The four existing refusals and the button `/AS` pixel assertion
  stay green.
- `cargo test -p pdf2 --test edit` and `-p pdf2-render --test forms_fill`
  pass; `cargo gate --full` passes; `docs/FEATURES.md`'s `12.7` row names
  appearances regenerated and what remains on hand-off.

### F3 — PDF/A profile completion

**Scope:** the clauses a reader can decide from the object model for the four
parts this CLI names — `pdfa-1b`, `pdfa-2b`, `pdfa-3b` and `pdfa-4` — behind
the existing `check --profile` switch. No profile conversion and no writer
rewrite to a profile (ADR 0001 non-goal 4).

**Rounds**

1. **Shared XMP and colour-space model.** Add the bounded XMP packet reader the
   metadata rules need (declaration, `pdfaid:part`, conformance, the required
   identification and output-intent statements) and the colour-space clauses
   (DeviceRGB/CMYK, ICCBased, Separation, DeviceN and the PDF/A-1b ban on
   transparency). Every walk is bounded; an unbounded validator is a DoS.
2. **Profiles 1b and 3b.** Add the two profile tables, teach `--profile` to
   select them (unknown names list all four), and add a damaged fixture per
   clause beside the controls that do not trip it. PDF/A-3b's embedded-file
   allowance and PDF/A-1b's stricter graphics rules are named differences, not
   copy-paste.
3. **veraPDF agreement.** Extend `cargo xtask verapdf-agreement` and the
   scheduled `tier-b.yml` job from the three 2b slices to one directory per
   supported profile, with any remaining scope boundary written in the job
   summary and `docs/plans/validation.md` rather than silently skipped.

**Acceptance**

- `cargo test -p pdf2-cli --test pdfa` covers each profile with a conforming
  control and a failing fixture per clause; `check` without `--profile` is
  byte-identical to today.
- `cargo xtask verapdf-agreement` agrees case by case on the committed corpus
  slices for 1b, 2b, 3b and 4; `tier-b.yml` publishes the agreement and the
  Tier B histogram.
- The committed corpus is clean under the strict checks; `cargo gate --full`
  passes; `docs/FEATURES.md`'s validation row and `docs/plans/validation.md`
  move from partial to named scope.

## Out of scope for this window

- **Default `/DeviceCMYK` profile and `/OutputIntents` conversion** — rank 10b's
  remaining gap is a permissive default profile that fits the wasm budget, not
  a formula (the measured 8.455 vs 2.000 gap; `docs/RENDERING-QUALITY.md`). It
  needs its own licence/size decision; the existing `icc` feature continues to
  manage `/ICCBased` profiles.
- **New-document encryption and `/ID` in `DocumentBuilder`** — needs a
  randomness API decision (`no_std` has no RNG) and is not needed for this
  window's tracks. Incremental saves already carry encryption and rewrite
  `/ID`'s second string.
- **Extraction correctness leftovers** — MacRomanEncoding's upper half and
  PDFDocEncoding were taken in the 1.12.2 Correctness window; dates in the
  object model remain for a later correctness window.
- **Composite fonts without `/ToUnicode` and without `cmap`/`post`** — the
  remaining corpus file has absent data (`arial_unicode_en_cidfont.pdf`), so a
  glyph-name fallback cannot fix it without guessing; revisit only with a
  Tier B case that carries a recoverable table.
- **Structured wasm errors** — every failure still crosses as a message
  string; a stable error taxonomy is a public API commitment for the 1.x
  freeze and waits until a binding consumer asks for it.
- **Refused or deferred by the ADR and the register:** JavaScript/XFA,
  annotations authoring, tagged-PDF writing and PDF/UA conformance,
  PDF/A conversion, linearisation writing, additional CMap data with no corpus
  demand, >16-bit image samples, and non-bilinear `/Interpolate` filters.

## Milestones

- **M0 — decisions and baselines.** OFL-1.1 decision and F1 face/size spike
  recorded; `ShowText-ShadingPattern.pdf` baseline re-measured; F3 profile
  table and veraPDF slice list written.
- **M1 — F1 merged.** Face loader, fixture, oracle case and golden re-bless
  green; no `font:` report for the fixture.
- **M2 — F2 merged.** Form appearance regeneration round-trips and renders;
  fallback and refusals pinned.
- **M3 — F3 merged.** All four profiles implemented and gated against
  veraPDF; the workflow summary names the scope.
- **M4 — release cut.** Update the docs listed below, draft the feature notes,
  run `scripts/release.sh 1.12.0 --theme features --notes <file>` and verify
  the registries, docs.rs and the deployed demo.

## Window exit criteria

1. F1, F2 and F3 are merged on `main`; no PR in this window mixes a
   correctness, performance or security change that is not required by one of
   these tracks (any necessary fix is named in its PR body and commit message).
2. `cargo gate --full` is green on the final commit; the oracle gate passes
   the new base-14 case; `cargo xtask verapdf-agreement` agrees for all four
   profiles; `cargo xtask corpus` still reports the 25 committed files (24
   fully readable, 25 rendered) unless a committed fixture changes the count.
3. `docs/RENDERING.md`, `docs/RENDERING-QUALITY.md`, `docs/FEATURES.md`,
   `docs/DEFERRED.md`, `docs/plans/standard-14-fonts.md`,
   `docs/plans/forms.md`, `docs/plans/validation.md`, `README.md` and
   `docs/PERFORMANCE.md` describe the shipped state; the size budgets in
   `crates/pdf2-wasm/check.mjs` and `crates/pdf2-wasm-smoke/smoke.mjs` carry
   their measured numbers.
4. The release notes use the `Added` heading from `RELEASE-STRATEGY.md`, name
   the three capabilities and their measured results, and `1.12.0` is tagged and
   verified through `scripts/release.sh`. Then open the Performance window.

## Risks and responses

- **OFL licence or face size is not acceptable.** Stop before F1 code; F2 is
  deferred with it, and the window proceeds with F3 alone. Record the decision
  in `docs/plans/standard-14-fonts.md` so it is not re-litigated.
- **Golden and oracle movement from base-14 faces.** Measure the before/after
  first; treat every re-bless as a review event with its clause named; keep
  the base-14 fixture's advances arithmetic, not snapshot-only.
- **Generated form appearances differ across viewers.** Prove the round trip
  with our renderer and keep `/NeedAppearances true` for every shape that is
  not explicitly regenerated; never silently mark an unsupported field as
  regenerated.
- **PDF/A clauses are broad and easy to over-claim.** Limit findings to object
  model facts, bound every walk, gate against veraPDF per profile, and write
  each remaining scope boundary in the job summary and plan.
