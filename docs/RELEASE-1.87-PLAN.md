# Release 1.87 plan — feature window after 1.86.1

Starting point: `main` at `84005035` (1.86.1 maintenance release). This window
was **features**: ten additive, semver-safe capabilities, one per PR, followed
by the `1.87.0` gate, release PR and five-artefact verification through
`scripts/release.sh`.

Constraints unchanged: every public item documented; no new variants to
exhaustive public enums and no new fields on existing public structs;
`no_std`/`alloc`; MSRV 1.100; bounded readers with finite/entry/depth caps; one
in-test or generated fixture per capability; one `docs/FEATURES.md` row and
synced gated `docs/OBJECTIVES.md` counts; file-length budgets (`xtask lines`).

## Feature queue — ten shipped capabilities

| # | Feature | PR |
| --- | --- | --- |
| 1 | FreeText `/DS` default style string | `#1755` |
| 2 | Annotation `/RC` rich-text strings | `#1756` |
| 3 | Outline `/C` title colour | `#1757` |
| 4 | Annotation `/BE` border effect | `#1758` |
| 5 | Caret `/Sy` symbol | `#1759` |
| 6 | Page ExtGState print/colour-state entries (`/OP`, `/op`, `/OPM`, `/RI`, `/TR`, `/TR2`, `/HT`) | `#1760` |
| 7 | Choice field `/TI` first-visible-option index | `#1761`, corrected in `#1765` |
| 8 | FreeText `/LE` callout line endings | `#1762` |
| 9 | `/GoToE` and `/GoToDp` actions (parallel extended model) | `#1763` |
| 10 | Page `/PresSteps` sub-page navigation chains | `#1764` |

## Outcome (2026-12-30)

Released **1.87.0** at commit
`42ae6941d1981a54424ede41ac78c0f60aaad4b6` (prep PR `#1767`). Feature PRs
merged first, their ledger rows landed together in `#1766` (`docs/FEATURES.md`
`## Release 1.87`, counts 243 status rows / 212 shipped), and the gate passed
on the release tree.

Two pre-release corrections mattered:

- `#1765` corrected `/TI` before the tag: Table 231 defines it as a choice
  field's scrollable-list first visible option index (default 0), not an
  inheritable field tab-order index. The read/author API is now
  `form_choice_top_indexes`/`set_choice_top_index`, reading only a choice
  field's own dictionary; CLI/wasm names and tests match. The same PR extracted
  `crates/pdf2-cli/src/forms_command.rs` to bring `commands.rs` back under its
  2778-line legacy allowance.
- The ten ledger rows were deferred from individual feature branches to `#1766`
  to avoid repeated docs conflicts during sequential merges; `xtask ledger`
  passes on the released tree.

The exact 1.87.0 full gate passed: npm **3,801,104 / 3,932,160** gzip (131,056 B
headroom), demo **3,942,012 / 4,096,000** gzip (153,988 B headroom), browser
smoke **535,888 / 542,720**, WASI smoke **547,006 / 552,960**, with benchmarks
within the 10% tolerance. No wasm budget change was needed for this window.

## `1.87.1` maintenance outcome

Twelve maintenance PRs landed after `1.87.0`: `#1769` (cap FreeText callout
authoring to the reader's 4096-coordinate limit), `#1770` (bound form `/RV`
stream decoding), `#1771` (reject popup links where duplicate `/Annots` entries
name one object), `#1772` (require `/Type /DPart` for `/GoToDp /Dp`),
`#1773` (accept PDF 2.0 `/U` underline border style), `#1774` (validate scalar
`/MaxLen`), `#1775` (strictly validate annotation dash arrays), `#1776` (bound
PDF/A blend-mode validation scanning), `#1777` (reject undeclared OCG groups in
builder PresSteps actions), `#1778` (reject empty `/GoToE`/`/GoToDp` names on
read), `#1779` (cap aggregate PresSteps action entries during authoring) and
`#1780` (validate direct and first-node PresSteps `/Prev` links). `#1781`
split `tests/page_pressteps.rs` into a second test target after the three
PresSteps fixes exceeded the 500-line file cap.

`1.87.1` was released from `95b1d56e189c54f42abe6b5ad6cc46252e19decf`
(`chore: prepare the 1.87.1 release (#1782)`) through `scripts/release.sh`
after a green `cargo gate --full`, green release PR and post-merge main
CI/Pages, and the five tagged publish workflows. The final gate measured npm
**3,801,075 B gzip** (ceiling **3,932,160**, 131,085 B headroom), demo
**3,943,131 B gzip** (ceiling **4,096,000**, 152,869 B headroom), browser smoke
**535,113 B gzip** (ceiling **542,720**) and WASI smoke **546,025 B gzip**
(ceiling **552,960**), with benchmarks within the 10% gate.
