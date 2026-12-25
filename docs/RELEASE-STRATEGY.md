# Release strategy

`pdf2` ships the library, renderer, CLI, wasm crate and npm package as one
versioned group ([ADR 0009](adr/0009-one-version-per-group.md)). Releases are
**themed and serialized**: a feature release carries its feature bundle plus
the one or two measured performance PRs allowed below, but no standalone
correctness or security fixes. A maintenance release carries only performance,
correctness and security work; it does not carry a new feature or quietly
change what a page looks like. Every window reserves the maintenance-only
release specified below.

The mechanical steps are automated by `scripts/release.sh`
([RELEASING.md](RELEASING.md)); what follows is the policy that decides
when to run it and what belongs in the release.

## The sequence

The four windows repeat in this order:

1. **Features** — new public API, rendering or text coverage, CLI commands,
   wasm bindings, document-model additions; anything a user can now do that
   they could not do before.
2. **Performance** — the same observable output and API delivered faster or
   with less memory: algorithms, data structures, caching, streaming. A
   performance release may publish the opt-in API needed to make the measured
   win reachable (e.g. a cache or a cached render entry point), but it does not
   change the pixels an existing call produces. Every performance entry
   reports measured before/after numbers, the workload, command, machine and
   repetition count in its PR and `CHANGELOG.md` entry; a claim without a
   measurement is not a performance change.
3. **Correctness** — the output was wrong or incomplete and is now right:
   parser repairs, rendering and text-extraction fixes, spec conformance,
   robustness on malformed input short of a security finding.
4. **Security** — hardening the untrusted-input surface: panic and unbounded
   recursion fixes, resource-limit bypasses, crypto defects, dependency
   advisories.

An empty window is skipped — move to the next one without cutting a release.
Order is never inverted, and a feature release never mixes in maintenance
work. Documentation, CI and release tooling that are required to ship the
window can ride in it; standalone chores wait for any window.

### Maintenance releases and parallel queues

Bundle size is set so releases are substantial and crates.io's 20-version
24-hour quota is not stressed: a **feature release** carries **10-15 features**
(one feature per PR), while a **maintenance-only release** carries **3-6
correctness, 3-6 performance and 3-6 security fixes** (one fix per PR). A
smaller bundle waits for more PRs instead of cutting a thin release.

Every release includes at least one **Performance** entry with before/after
numbers and a reproducible workload; feature releases carry their feature bundle
plus one or two measured performance PRs, while maintenance releases keep the
dedicated performance block. `scripts/release.sh` records the release host's
corpus render wall time in `docs/render-time-history.json` and regenerates the
performance table and Mermaid graph in `README.md` from that committed history.
Each release window reserves at least one **maintenance-only release**
(`--theme maintenance`): it carries performance, correctness and security
entries under their own `Keep a Changelog` headings (`Performance`, `Fixed`,
`Security`) and no `Added` entries. A maintenance release is a **patch** bump
on the current minor line (for example `1.28.0` → `1.28.1`), never a new
minor feature version; feature releases are minor bumps. Feature PRs and
maintenance PRs are prepared in parallel; maintenance work is never folded
into a feature release because the feature bundle ran out of time, and
feature work never consumes the maintenance slot. A feature window that
finishes early cuts its feature release and then cuts the pending maintenance
release rather than adding more features to fill the slot. Urgent security
fixes still follow the
out-of-band rule below.

### Where the train starts

`1.11.0` ships the performance work that landed after `1.10.0` (the rendered
image cache, the streaming decoder and the rasteriser data-structure pass).
The next scheduled window is therefore:

| Version | Window | Example version rule |
| --- | --- | --- |
| `1.12.0` | Features | minor: new API/capability |
| next | Performance | patch if no public API change, otherwise minor |
| next | Correctness | patch |
| next | Security | patch (or an out-of-band patch, below) |
| next | Features | new minor |

The example version rule follows SemVer rather than the slot: baseline 1.x
semantics apply, so a breaking change is a major bump wherever it appears.
Every release still publishes all five artefacts at one number (ADR 0009).

The open window's work is in [`RELEASE-1.12-PLAN.md`](RELEASE-1.12-PLAN.md):
F1 standard-14 outline faces, F2 form text appearance regeneration and F3
PDF/A profile completion. While it is open, `main` takes only those features
and their required tests and docs.

### Merge windows

The publish workflows require a tag to point at a commit that is an ancestor
of `main`, so the release line is `main`. To keep one theme per release, while
a window is open only PRs matching that theme merge to `main`:

- Other work stays in its open PR/branch (or a draft PR) until its own window.
  Do not merge a correctness fix during a features window "because it is
  small": it belongs to the correctness slot.
- A mixed PR is split by concern before merge.
- A small fix without which a feature does not work travels with that feature
  as part of its implementation, described under the feature, not as a
  separate correctness item.
- When the window's work is complete, cut the release, then open the next
  window. `main` is releasable at every tag point.

### Urgent security out-of-band releases

A vulnerability or a remotely triggerable DoS is not held for the security
window. Cut it as an out-of-band patch on the current line as soon as the fix
is reviewed, with the `Security` changelog heading. It does not consume the
scheduled security window; if the next security window has no work when it is
reached, skip it.

## Release notes and the changelog

Every release has one `CHANGELOG.md` section written before the tag:

- the intro sentence names the user-visible outcome, not the internal work;
- `Keep a Changelog` headings describe the window (`Added` for features,
  `Performance`, `Fixed` for correctness, `Security` for security);
- every item names the concrete failing case or the measured result and a
  commit/PR can be traced from it;
- rendered output changes belong to a correctness release even when they make
  the renderer faster; a performance release states that existing output is
  unchanged and names the test that proves it.

## Automation

With the docs and script in the repository, cutting a release is:

```sh
scripts/release.sh 1.12.0 --theme features --notes /path/to/notes.md
```

The script:

1. refuses a dirty or stale `main`, validates the version against the
   workspace's `[workspace.package] version`, requires a notes file, and
   refuses a new release while any crate still has 20 versions in the rolling
   24-hour crates.io window (the error names the oldest version and when its
   slot frees);
2. bumps the one group version (`Cargo.toml` `[workspace.package]`,
   `crates/pdf2-wasm/package.json`, every path-dependency pin), inserts the
   `CHANGELOG.md` section dated today between the header and the previous
   section, and records the new state in `docs/RELEASING.md`;
3. runs `cargo gate --full`;
4. commits `chore: prepare the <version> release` on `release/<version>`,
   pushes it, opens the PR, waits for all checks, and squash-merges it;
5. waits for the `main` CI run and the Pages deploy on the merged commit;
6. tags and pushes the five tags **one per push**, in dependency order
   (`pdf2-v*`, `render-v*`, `cli-v*`, `wasm-v*`, `npm-v*`), waiting for each
   publish workflow before pushing the next so a dependent crate never starts
   before its dependency exists;
7. verifies from the registries and released artefacts — crates.io API for all
   four crates, `npm view` for `pdf2-wasm`, `gh release` for all five tags,
   the `docs.rs` page, and the live Pages `build.json` revision — and fails if
   any is minted late or missing.

`--dry-run` validates the tree, version, tags, notes file and crates.io quota
and prints the plan without modifying anything. Re-running the script with the
version that is already on `main` resumes at step 5: it skips an already-pushed
tag and completes the remaining tags and verification.

Crates.io enforces two publish limits that matter to a group release: a crate
gets **20 new versions per rolling 24 hours**, beyond which the API answers
HTTP 429 ("too many versions of this crate in the last 24 hours"), and the
account's leaky bucket allows a burst of 30 versions, then one per minute.
Because the group publishes four crates at the same number and they age out of
the 24-hour window at slightly different times, the release script checks all
four before creating a release branch, refusing rather than merging a release
commit that would leave `main` and the Pages demo ahead of the registries.
