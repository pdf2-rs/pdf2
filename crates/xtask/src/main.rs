//! Repository chores, so that "run the gate" is one command rather than a
//! remembered sequence of five.
//!
//! ```text
//! cargo gate                 # what the CI Gate job runs
//! cargo gate --full          # plus no_std, wasm and the benchmark budget
//! cargo fixtures             # regenerate tests/fixtures/*.pdf
//! cargo bless                # re-render the committed goldens
//! ```
//!
//! `--full` needs the `wasm32-unknown-unknown`, `wasm32-wasip1` and
//! `thumbv7em-none-eabihf` targets and `wasm-bindgen-cli` 0.2.127 installed;
//! each step says what to install when it is missing.

use std::process::{Command, ExitCode};

mod lines;

const GATE_STEPS: &[&str] = &[
    "lines", "format", "clippy", "test", "features", "docs", "ledger", "versions",
];

fn main() -> ExitCode {
    // Every chore names paths relative to the workspace root (`docs/…`,
    // `corpus/…`, `crates/…`), and `cargo run` keeps the caller's directory, so
    // a gate run from a subdirectory used to fail on a missing file. Resolve the
    // root from this crate's manifest and work from there.
    if let Err(error) = enter_workspace_root() {
        eprintln!("error: {error}");
        return ExitCode::from(1);
    }
    let mut args = std::env::args().skip(1).collect::<Vec<_>>();
    let full = args.iter().any(|arg| arg == "--full");
    args.retain(|arg| arg != "--full");
    let command = args.first().map_or("gate", String::as_str);

    let result = match command {
        "gate" => gate(full),
        "format" => step("format"),
        "clippy" => step("clippy"),
        "test" => step("test"),
        "docs" => step("docs"),
        "lines" => lines::check(),
        "ledger" => ledger(),
        "objective" => objective(),
        "versions" => versions(),
        "no-std" => no_std(),
        "wasm" => wasm(),
        "wasm-package" => wasm_package(),
        "demo" => demo(),
        "corpus" => corpus(),
        "tier-b" => tier_b(&args[1..]),
        "verapdf-agreement" => verapdf_agreement(&args[1..]),
        "bench" => bench(),
        "fixtures" => fixtures(),
        "cmaps" => cmaps(),
        "bless" => bless(),
        "help" | "--help" | "-h" => {
            println!("{USAGE}");
            Ok(())
        }
        other => Err(format!("unknown chore `{other}`\n\n{USAGE}")),
    };

    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("error: {message}");
            ExitCode::from(1)
        }
    }
}

const USAGE: &str = "\
the repository chores

Usage:
  cargo gate [--full]   run every gate step (CI's Gate job; --full adds the rest)
  cargo fixtures        regenerate tests/fixtures/*.pdf
  cargo bless           re-render the committed golden PNGs

  Everything else is `cargo run -q -p xtask -- <chore>`: only `gate`, `fixtures` and
  `bless` have an alias in `.cargo/config.toml`, so `cargo xtask <chore>` is not a
  command and never was.

  format      check formatting only
  clippy      clippy over the workspace, warnings denied
  test        test the workspace and the library's features
  docs        rustdoc over the workspace, warnings denied
  no-std      build and lint the library without std
  wasm        build the wasm modules, smoke test, check size budgets
  wasm-package
              build the npm package into crates/pdf2-wasm/pkg
  demo        build the demo and drive it in a real browser
  corpus      run the Tier A corpus through the CLI and the renderer
  tier-b <dir>...
              measure a Tier B tree and write a failure histogram
  verapdf-agreement [--profile <name>] <dir>
              gate the PDF/A clauses against the veraPDF corpus: both this
              validator and veraPDF verdict each file, and the verdicts must
              agree case by case (rank 13's exit). <dir> is a veraPDF-corpus
              directory such as `PDF_A-2b/6.1 File structure/6.1.3 File trailer`.
              The profile defaults to `pdfa-2b`; `pdfa-1b`, `pdfa-3b` and
              `pdfa-4` are accepted.
  lines       check hand-written source files against the 500-line limit
  ledger      check that docs/FEATURES.md and the roadmap agree
  objective   print the counts docs/OBJECTIVES.md quotes, from the documents
  versions    check the one version the whole shipped group carries
  bench       measure and compare with docs/performance-baseline.json
  cmaps       rebuild the generated CMap tables from vendor/adobe-cmaps

Exit codes: 0 all good, 1 a step failed.";

/// Change into the workspace root, where every chore's paths are relative.
fn enter_workspace_root() -> Result<(), String> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let root = root
        .canonicalize()
        .map_err(|error| format!("workspace root {}: {error}", root.display()))?;
    std::env::set_current_dir(&root)
        .map_err(|error| format!("changing to {}: {error}", root.display()))
}

/// The crates that ship: the library and the three tools built from it.
const SHIPPED: &[&str] = &["pdf2", "pdf2-render", "pdf2-cli", "pdf2-wasm"];

/// `cargo pkgid`'s answer for a package, which ends in `#<version>`.
fn package_version(package: &str) -> Result<String, String> {
    let output = Command::new("cargo")
        .args(["pkgid", "-p", package])
        .output()
        .map_err(|error| format!("running cargo pkgid for {package}: {error}"))?;
    if !output.status.success() {
        return Err(format!(
            "cargo pkgid -p {package} failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    let answer = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    answer
        .rsplit_once('#')
        .map(|(_, version)| version.to_owned())
        .ok_or_else(|| format!("cargo pkgid -p {package} answered {answer:?}"))
}

/// Every manifest that can carry a path dependency: the root and each member.
///
/// `crates/*/Cargo.toml` is the workspace's own layout (`[workspace] members`),
/// and a member added there without a manifest would fail to build long before
/// this check ran.
fn workspace_manifests() -> Result<Vec<String>, String> {
    let mut manifests = vec!["Cargo.toml".to_owned()];
    let entries =
        std::fs::read_dir("crates").map_err(|error| format!("reading crates/: {error}"))?;
    for entry in entries {
        let entry = entry.map_err(|error| format!("reading crates/: {error}"))?;
        let manifest = entry.path().join("Cargo.toml");
        if manifest.is_file() {
            manifests.push(manifest.display().to_string());
        }
    }
    manifests.sort();
    Ok(manifests)
}

/// One version for the whole shipped group (ADR 0009).
///
/// The manifests inherit `[workspace.package] version`, so they cannot drift;
/// `crates/pdf2-wasm/package.json` and the CHANGELOG heading are copies Cargo
/// cannot reach, and this is what keeps them in step.
fn versions() -> Result<(), String> {
    let mut problems = Vec::new();
    let group = package_version("pdf2")?;
    for package in SHIPPED {
        let manifest = match *package {
            "pdf2" => "Cargo.toml".to_owned(),
            other => format!("crates/{other}/Cargo.toml"),
        };
        let text = std::fs::read_to_string(&manifest)
            .map_err(|error| format!("reading {manifest}: {error}"))?;
        // A literal here would be a second copy of the number, which is the
        // drift this check exists to prevent.
        if !text
            .lines()
            .any(|line| line.trim() == "version.workspace = true")
        {
            problems.push(format!(
                "{manifest}: `version.workspace = true` is missing, so this crate carries its own copy"
            ));
        }
        let version = package_version(package)?;
        if version != group {
            problems.push(format!("{package} is {version}, the group is {group}"));
        }
    }

    let manifest = std::fs::read_to_string("crates/pdf2-wasm/package.json")
        .map_err(|error| format!("reading package.json: {error}"))?;
    let npm = manifest
        .split("\"version\": \"")
        .nth(1)
        .and_then(|rest| rest.split('"').next())
        .ok_or_else(|| "package.json has no version".to_owned())?;
    if npm != group {
        problems.push(format!(
            "crates/pdf2-wasm/package.json is {npm}, the group is {group}"
        ));
    }

    // A path dependency's `version` is the one number Cargo does *not* inherit:
    // it is written by hand in six manifests, and `AGENTS.md`'s release checklist
    // says it moves with the bump. Until this check existed the gate was green
    // with every pin a year behind the group (`1.6.0` against `1.8.0`), because
    // `cargo pkgid` reads the package's own version and never the requirement.
    for manifest in workspace_manifests()? {
        let text = std::fs::read_to_string(&manifest)
            .map_err(|error| format!("reading {manifest}: {error}"))?;
        for (number, line) in text.lines().enumerate() {
            // Only a dependency's inline table carries both keys: `[[bin]] path`
            // has a path and no version, and is not a package reference at all.
            let Some((_, table)) = line.split_once('{') else {
                continue;
            };
            if !line.contains('=') || !table.contains("path = \"") {
                continue;
            }
            let Some((_, after_version)) = table.split_once("version = \"") else {
                // A path dependency without a version is a different problem:
                // `cargo publish` refuses it, and `AGENTS.md` names it too.
                let line = number + 1;
                problems.push(format!(
                    "{manifest}:{line}: a path dependency has no version requirement"
                ));
                continue;
            };
            let Some((pin, _)) = after_version.split_once('"') else {
                continue;
            };
            if pin != group {
                let line = number + 1;
                problems.push(format!(
                    "{manifest}:{line}: a path dependency pins version {pin}, the group is {group}"
                ));
            }
        }
    }

    let changelog = std::fs::read_to_string("CHANGELOG.md")
        .map_err(|error| format!("reading CHANGELOG.md: {error}"))?;
    let newest = changelog
        .lines()
        .find_map(|line| line.strip_prefix("## ["))
        .and_then(|rest| rest.split(']').next())
        .ok_or_else(|| "CHANGELOG.md has no `## [version]` heading".to_owned())?;
    if newest != group {
        problems.push(format!(
            "CHANGELOG.md's newest section is {newest}, the group is {group}"
        ));
    }

    if !problems.is_empty() {
        return Err(format!(
            "the group version is {group}, but:\n  {}",
            problems.join("\n  ")
        ));
    }
    println!(
        "versions: {group} across {}, package.json, CHANGELOG.md and the path-dependency pins",
        SHIPPED.join(", ")
    );
    Ok(())
}

fn gate(full: bool) -> Result<(), String> {
    println!(
        "gate: {} steps{}",
        GATE_STEPS.len(),
        if full { ", then --full" } else { "" }
    );
    for name in GATE_STEPS {
        step(name)?;
    }
    if full {
        no_std()?;
        wasm()?;
        demo()?;
        bench()?;
    }
    println!("\ngate: all steps passed");
    Ok(())
}

fn step(name: &str) -> Result<(), String> {
    match name {
        "format" => run("cargo", &["fmt", "--all", "--check"]),
        "clippy" => run(
            "cargo",
            &[
                "clippy",
                "--workspace",
                "--all-targets",
                "--",
                "-D",
                "warnings",
            ],
        ),
        "test" => run("cargo", &["test", "--workspace"]),
        "features" => run("cargo", &["test", "-p", "pdf2", "--all-features"]),
        "docs" => run_env(
            "cargo",
            &["doc", "--workspace", "--no-deps", "--lib"],
            &[("RUSTDOCFLAGS", "-D warnings")],
        ),
        "lines" => lines::check(),
        "ledger" => ledger(),
        "versions" => versions(),
        other => Err(format!("unknown gate step `{other}`")),
    }
}

fn no_std() -> Result<(), String> {
    for target in ["x86_64-unknown-linux-gnu", "thumbv7em-none-eabihf"] {
        run(
            "cargo",
            &[
                "build",
                "-p",
                "pdf2",
                "--no-default-features",
                "--features",
                "alloc",
                "--target",
                target,
            ],
        )?;
    }
    run(
        "cargo",
        &[
            "clippy",
            "-p",
            "pdf2",
            "--no-default-features",
            "--features",
            "alloc",
            "--",
            "-D",
            "warnings",
        ],
    )
}

fn wasm() -> Result<(), String> {
    run(
        "cargo",
        &[
            "build",
            "-p",
            "pdf2-wasm-smoke",
            "--release",
            "--target",
            "wasm32-unknown-unknown",
            "--lib",
        ],
    )?;
    run(
        "cargo",
        &[
            "build",
            "-p",
            "pdf2-wasm-smoke",
            "--release",
            "--target",
            "wasm32-wasip1",
            "--bin",
            "pdf2-wasi-smoke",
        ],
    )?;
    run(
        "node",
        &["--no-warnings", "crates/pdf2-wasm-smoke/smoke.mjs"],
    )?;
    wasm_package()
}

/// Build what npm publishes: the bindgen web output at the package root, with
/// the manifest, README and licences beside it, and no demo directory. The demo
/// site gets its own copy of the two files it needs to load.
fn wasm_package() -> Result<(), String> {
    const WASM: &str = "target/wasm32-unknown-unknown/release/pdf2_wasm.wasm";
    run(
        "cargo",
        &[
            "build",
            "-p",
            "pdf2-wasm",
            "--release",
            "--target",
            "wasm32-unknown-unknown",
        ],
    )?;
    // Node glue, for the API smoke test only; not part of the package.
    run(
        "wasm-bindgen",
        &[
            "--target",
            "nodejs",
            "--out-dir",
            "crates/pdf2-wasm/pkg-node",
            WASM,
        ],
    )?;
    // The published package: TypeScript declarations included.
    run(
        "wasm-bindgen",
        &["--target", "web", "--out-dir", "crates/pdf2-wasm/pkg", WASM],
    )?;
    for (from, to) in [
        (
            "crates/pdf2-wasm/package.json",
            "crates/pdf2-wasm/pkg/package.json",
        ),
        (
            "crates/pdf2-wasm/README.md",
            "crates/pdf2-wasm/pkg/README.md",
        ),
        ("LICENSE-MIT", "crates/pdf2-wasm/pkg/LICENSE-MIT"),
        (
            "LICENSE-UNLICENSE",
            "crates/pdf2-wasm/pkg/LICENSE-UNLICENSE",
        ),
    ] {
        copy(from, to)?;
    }
    // The demo's artefact is **not** the npm one: the decoders are non-default
    // features (ADR 0007), so the site is built with them on while the package
    // stays lean. Two builds, two budgets — otherwise a demo that claims a codec
    // silently shows a blank page.
    run(
        "cargo",
        &[
            "build",
            "-p",
            "pdf2-wasm",
            "--release",
            "--target",
            "wasm32-unknown-unknown",
            "--features",
            "jpx,jbig2",
        ],
    )?;
    run(
        "wasm-bindgen",
        &[
            "--target",
            "web",
            "--no-typescript",
            "--out-dir",
            "crates/pdf2-wasm/demo/pkg",
            WASM,
        ],
    )?;
    // `wasm-bindgen` emits the module with its own local optimisations only;
    // `wasm-opt -O` is the extra pass a browser download deserves. Measured on
    // 2026-12-14 it took the npm module from 2.71 MB to 2.22 MB (−18 %) with no
    // change in output. Both published artefacts are optimised in place, and the
    // smoke crate's artefacts are deliberately not: their budgets in
    // `crates/pdf2-wasm-smoke/smoke.mjs` measure what cargo emits, so optimising
    // them would hide a code-size regression behind the optimiser.
    for wasm in [
        "crates/pdf2-wasm/pkg/pdf2_wasm_bg.wasm",
        "crates/pdf2-wasm/demo/pkg/pdf2_wasm_bg.wasm",
    ] {
        run("wasm-opt", &["-O", wasm, "-o", wasm])?;
    }
    // GitHub Pages serves fixed file names with a cache lifetime, so a browser
    // can pair a new page with last week's wasm and render nothing where the
    // newer build would draw. The demo imports the module with this stamp.
    let version = std::fs::read_to_string("crates/pdf2-wasm/package.json")
        .ok()
        .and_then(|text| {
            text.split("\"version\": \"")
                .nth(1)
                .and_then(|rest| rest.split('"').next().map(str::to_owned))
        })
        .unwrap_or_else(|| "0.0.0".to_owned());
    let build = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| since.as_secs());
    // The revision says *which* build this is; the stamp says *when*, and only
    // the stamp can bust a cache — rebuilding the same commit yields the same
    // revision, so the two are not interchangeable.
    let rev = revision();
    std::fs::write(
        "crates/pdf2-wasm/demo/build.json",
        format!("{{\"version\":\"{version}\",\"build\":\"{build}\",\"rev\":\"{rev}\"}}\n"),
    )
    .map_err(|error| format!("writing build.json: {error}"))?;
    // The demo's samples are the crate's own fixtures, copied rather than kept:
    // a committed copy went stale the moment the fixture grew pages, and the
    // page numbers in the feature list began to point past the end of it.
    for (from, to) in [
        (
            "tests/fixtures/text.pdf",
            "crates/pdf2-wasm/demo/samples/text.pdf",
        ),
        (
            "tests/fixtures/paths.pdf",
            "crates/pdf2-wasm/demo/samples/paths.pdf",
        ),
        (
            "tests/fixtures/images.pdf",
            "crates/pdf2-wasm/demo/samples/images.pdf",
        ),
        (
            "tests/fixtures/calibration.pdf",
            "crates/pdf2-wasm/demo/samples/calibration.pdf",
        ),
        (
            "tests/fixtures/book.pdf",
            "crates/pdf2-wasm/demo/samples/book.pdf",
        ),
        (
            "tests/fixtures/encrypted-r6.pdf",
            "crates/pdf2-wasm/demo/samples/encrypted.pdf",
        ),
        // The 1.2 samples: what the release added, visible rather than claimed.
        (
            "tests/fixtures/encrypted-r4-aes.pdf",
            "crates/pdf2-wasm/demo/samples/encrypted-legacy.pdf",
        ),
        (
            "tests/fixtures/cropbox.pdf",
            "crates/pdf2-wasm/demo/samples/cropbox.pdf",
        ),
        (
            "corpus/tier-a/cid_cff.pdf",
            "crates/pdf2-wasm/demo/samples/cff.pdf",
        ),
        (
            "corpus/tier-a/90ms_rksj_h_sample.pdf",
            "crates/pdf2-wasm/demo/samples/cjk.pdf",
        ),
        // The 1.3 samples: the painting family, which 1.3 is about. Each is one
        // page a reader can look at and see the feature rather than read about it.
        (
            "tests/fixtures/shading.pdf",
            "crates/pdf2-wasm/demo/samples/shading.pdf",
        ),
        (
            "tests/fixtures/blend-modes.pdf",
            "crates/pdf2-wasm/demo/samples/blend-modes.pdf",
        ),
        (
            "tests/fixtures/type1.pdf",
            "crates/pdf2-wasm/demo/samples/type1.pdf",
        ),
        // The 1.4 samples: the three painting features, one page each, plus the
        // Type 3 page that shows what happens when a clip has no outline to take.
        // The tiling showcase is the corpus page, not the crate's own fixture:
        // `tiling.pdf` paints a 15x20 pt lattice to keep its pixel assertions
        // exact, which is a nearly blank page in a 200 pt viewer, while
        // `colorkeymask.pdf` fills a 200x267 rectangle with one cell.
        (
            "corpus/tier-a/colorkeymask.pdf",
            "crates/pdf2-wasm/demo/samples/colorkeymask.pdf",
        ),
        // The decoder samples: the demo build carries the codecs (ADR 0007), so
        // the site can show a JPEG 2000 image and a JBIG2 scan rather than claim
        // them. Both are pdf.js corpus files, like the ones above.
        (
            "corpus/tier-a/bug_jpx.pdf",
            "crates/pdf2-wasm/demo/samples/jpx.pdf",
        ),
        (
            "corpus/tier-a/bitmap-composite-and-xnor.pdf",
            "crates/pdf2-wasm/demo/samples/jbig2-scan.pdf",
        ),
        (
            "tests/fixtures/colour-key.pdf",
            "crates/pdf2-wasm/demo/samples/colour-key.pdf",
        ),
        (
            "tests/fixtures/tr-clip.pdf",
            "crates/pdf2-wasm/demo/samples/tr-clip.pdf",
        ),
        (
            "tests/fixtures/tr-clip-type3.pdf",
            "crates/pdf2-wasm/demo/samples/tr-clip-type3.pdf",
        ),
        // The inspector samples: annotations, form choices, tagged structure,
        // metadata/links and an embedded attachment.
        (
            "tests/fixtures/annotations.pdf",
            "crates/pdf2-wasm/demo/samples/annotations.pdf",
        ),
        (
            "tests/fixtures/forms-fill.pdf",
            "crates/pdf2-wasm/demo/samples/forms.pdf",
        ),
        (
            "tests/fixtures/tagged.pdf",
            "crates/pdf2-wasm/demo/samples/tagged.pdf",
        ),
        (
            "corpus/tier-a/alphatrans.pdf",
            "crates/pdf2-wasm/demo/samples/alphatrans.pdf",
        ),
        (
            "corpus/tier-a/encrypted-attachment.pdf",
            "crates/pdf2-wasm/demo/samples/attachment.pdf",
        ),
    ] {
        copy(from, to)?;
    }
    // Seven samples come from pdf.js's corpus (Apache-2.0), so the page ships the
    // attribution beside them rather than only in the repository.
    std::fs::write(
        "crates/pdf2-wasm/demo/samples/NOTICE.md",
        "`cff.pdf`, `cjk.pdf`, `colorkeymask.pdf`, `jpx.pdf`, `jbig2-scan.pdf`,\n\
         `alphatrans.pdf` and `attachment.pdf` are from\n\
         the pdf.js test corpus,\n\
         commit d60bc7426aa0968d5b95ff8ca3a76dbc6ce23a3a, used under the\n\
         Apache License 2.0 (`corpus/LICENSES/Apache-2.0.txt`).\n\
         They are copied by `cargo xtask wasm-package`, not edited.\n",
    )
    .map_err(|error| format!("writing samples/NOTICE.md: {error}"))?;
    run("node", &["--no-warnings", "crates/pdf2-wasm/check.mjs"])
}

/// The ledger's contract with the plan: every roadmap item has a row that names
/// it, every item number a row names exists, and every *shipped* row carries
/// evidence. See `docs/FEATURES.md`.
fn ledger() -> Result<(), String> {
    let ledger = std::fs::read_to_string("docs/FEATURES.md")
        .map_err(|error| format!("docs/FEATURES.md: {error}"))?;
    let roadmap = std::fs::read_to_string("docs/ROADMAP-NEXT.md")
        .map_err(|error| format!("docs/ROADMAP-NEXT.md: {error}"))?;
    let objectives = std::fs::read_to_string("docs/OBJECTIVES.md")
        .map_err(|error| format!("docs/OBJECTIVES.md: {error}"))?;
    let items = ledger::roadmap_items(&roadmap);
    let rows = ledger::rows(&ledger);
    let citations = citations::parse(&objectives);
    let report = objective_report()?;
    let mut problems = ledger::problems(&rows, &items, |path| std::path::Path::new(path).exists());
    problems.extend(citations::problems(&citations, |path| {
        std::fs::read_to_string(path).map_err(|error| error.to_string())
    }));
    problems.extend(counts_problems(&objectives, &report));
    if problems.is_empty() {
        println!(
            "ledger: {} rows, {} roadmap items, {} citations, every item owned, every shipped row \
             evidenced, every citation resolvable and every count matching",
            rows.len(),
            items.len(),
            citations.len()
        );
        return Ok(());
    }
    for problem in &problems {
        eprintln!("ledger: {problem}");
    }
    Err(format!("{} ledger problem(s)", problems.len()))
}

/// Parsing and checks for the feature ledger, kept apart so they can be tested.
mod ledger {
    /// One rank of the roadmap: its number and whether the roadmap marks it ✓.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Item {
        pub rank: String,
        pub shipped: bool,
    }

    /// One table row: its first cell, its status, and the rest of the row.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Row {
        pub name: String,
        pub status: String,
        pub evidence: String,
        pub line: usize,
    }

    /// The roadmap's ranks, in the order the table lists them.
    pub fn roadmap_items(roadmap: &str) -> Vec<Item> {
        roadmap
            .lines()
            .filter_map(|line| {
                let rest = line.strip_prefix("| ")?;
                let rank = rest.split(' ').next()?;
                let numeric = rank.trim_end_matches(|c: char| c.is_ascii_alphabetic());
                if numeric.is_empty() || !numeric.bytes().all(|b| b.is_ascii_digit()) {
                    return None;
                }
                // `| 4 ✓ |` is a shipped rank; `| 5 (half) |` and `| 13 |` are open.
                let shipped = rest
                    .split('|')
                    .next()
                    .is_some_and(|cell| cell.contains('✓'));
                Some(Item {
                    rank: rank.to_owned(),
                    shipped,
                })
            })
            .collect()
    }

    /// Data rows of every table, with the header and separator rows dropped.
    pub fn rows(ledger: &str) -> Vec<Row> {
        let mut rows = Vec::new();
        for (index, line) in ledger.lines().enumerate() {
            let Some(rest) = line.strip_prefix("| ") else {
                continue;
            };
            if rest.starts_with("---") {
                continue;
            }
            let cells: Vec<&str> = rest.split('|').map(str::trim).collect();
            if cells.len() < 2 {
                continue;
            }
            // Header rows are the ones whose first cell is a word like "Feature",
            // "Clause" or "Fact"; they never carry a status.
            let name = cells[0].to_owned();
            let status = cells[1].to_owned();
            if !is_status(&status) {
                continue;
            }
            let evidence = cells
                .get(..cells.len().saturating_sub(1))
                .map(|cells| cells[2..].join(" | "))
                .unwrap_or_default();
            rows.push(Row {
                name,
                status,
                evidence,
                line: index + 1,
            });
        }
        rows
    }

    fn is_status(cell: &str) -> bool {
        cell.starts_with("shipped")
            || cell.starts_with("scheduled")
            || cell.starts_with("unplanned")
            || cell.starts_with("refused")
            || cell.starts_with("not applicable")
    }

    /// The item numbers a row names, from `scheduled N` or `Owner: item N`.
    fn named_items(row: &Row) -> Vec<String> {
        let mut items = Vec::new();
        if let Some(rest) = row.status.strip_prefix("scheduled ") {
            items.push(rest.split_whitespace().next().unwrap_or("").to_owned());
        }
        let mut rest = row.evidence.as_str();
        while let Some(at) = rest.find("item ") {
            let after = &rest[at + 5..];
            let token = after.split_whitespace().next().unwrap_or("");
            let numeric =
                token.trim_end_matches(|c: char| !c.is_ascii_digit() && !c.is_ascii_alphabetic());
            if !numeric.is_empty()
                && numeric.bytes().next().is_some_and(|b| b.is_ascii_digit())
                && numeric.len() <= 3
            {
                items.push(numeric.to_owned());
            }
            rest = &rest[at + 5..];
            if rest.len() < 2 {
                break;
            }
        }
        items.retain(|item| !item.is_empty());
        items
    }

    /// Everything wrong with the ledger against the plan.
    /// The roots a backticked span can name and still be a repository path.
    const PATH_ROOTS: [&str; 9] = [
        "docs/",
        "src/",
        "crates/",
        "tests/",
        "corpus/",
        "vendor/",
        "examples/",
        "fuzz/",
        "scripts/",
    ];

    /// The repository paths a row's evidence cites.
    ///
    /// A span counts when it starts at one of the roots and is not a command: a
    /// `:373` or `:373-378` suffix and a `#snippet` anchor are stripped first, and
    /// `MutableDocument::save_incremental` is not a path at all.
    pub fn cited_paths(row: &Row) -> Vec<String> {
        let mut paths = Vec::new();
        let mut rest = row.evidence.as_str();
        while let Some(open) = rest.find('`') {
            let after = &rest[open + 1..];
            let Some(close) = after.find('`') else {
                break;
            };
            let span = &after[..close];
            let path = span.split('#').next().unwrap_or(span);
            let path = path
                .rsplit_once(':')
                .filter(|(_, suffix)| {
                    !suffix.is_empty()
                        && suffix
                            .bytes()
                            .all(|b| b.is_ascii_digit() || b == b'-' || b == b',')
                })
                .map(|(path, _)| path)
                .unwrap_or(path);
            if PATH_ROOTS.iter().any(|root| path.starts_with(root)) {
                paths.push(path.to_owned());
            }
            rest = &after[close + 1..];
        }
        paths
    }

    pub fn problems(rows: &[Row], items: &[Item], exists: impl Fn(&str) -> bool) -> Vec<String> {
        let mut problems = Vec::new();
        for row in rows {
            for path in cited_paths(row) {
                if !exists(&path) {
                    problems.push(format!(
                        "line {}: `{}` cites `{path}`, which does not exist",
                        row.line, row.name
                    ));
                }
            }
            if row.status.starts_with("shipped") && row.evidence.trim().is_empty() {
                problems.push(format!(
                    "line {}: `{}` is shipped but has no evidence cell",
                    row.line, row.name
                ));
            }
            for item in named_items(row) {
                if !items.iter().any(|known| known.rank == item) {
                    problems.push(format!(
                        "line {}: `{}` names roadmap item {item}, which does not exist",
                        row.line, row.name
                    ));
                }
            }
            // The roadmap says whether a rank is finished; a row scheduling work
            // under a finished rank is the contradiction PR #160 fixed by hand
            // (rows 71 and 150 were `scheduled 8` and `scheduled 10d`).
            if let Some(range) = row.status.strip_prefix("scheduled ") {
                let rank = range.split_whitespace().next().unwrap_or("");
                if items.iter().any(|item| item.rank == rank && item.shipped) {
                    problems.push(format!(
                        "line {}: `{}` is scheduled under roadmap item {rank}, which the roadmap marks \
                         shipped",
                        row.line, row.name
                    ));
                }
            }
        }
        for item in items {
            let owned = rows.iter().any(|row| named_items(row).contains(&item.rank));
            if !owned {
                problems.push(format!(
                    "roadmap item {} has no row in the ledger",
                    item.rank
                ));
            }
        }
        problems
    }

    #[cfg(test)]
    mod tests {
        use super::{Row, cited_paths, problems, roadmap_items, rows};

        const ROADMAP: &str = "\
| Rank | Item |
| --- | --- |
| 1 | oracle |
| 2b | quality |
| 3 ✓ | shipped rank |
";

        const GOOD: &str = "\
| Feature | Status | Evidence / owner |
| --- | --- | --- |
| Oracle | shipped | `crates/pdf2-oracle`, owner: item 1 |
| Quality | scheduled 2b | `src/content.rs` |
| Shipped rank | shipped | `src/x.rs`, owner: item 3 |
";

        #[test]
        fn the_roadmap_ranks_are_read_in_order_and_know_which_shipped() {
            let items = roadmap_items(ROADMAP);
            let ranks: Vec<&str> = items.iter().map(|item| item.rank.as_str()).collect();
            assert_eq!(ranks, vec!["1", "2b", "3"]);
            assert_eq!(
                items.iter().map(|item| item.shipped).collect::<Vec<_>>(),
                vec![false, false, true]
            );
        }

        #[test]
        fn a_cited_path_is_taken_apart_but_a_symbol_is_not_one() {
            let row = Row {
                name: "Shadings".to_owned(),
                status: "shipped".to_owned(),
                evidence: "`crates/pdf2-render/tests/shading.rs:1-9`, `src/edit.rs#b\"ID\"`, \
                           `MutableDocument::save_incremental`, `cargo gate`"
                    .to_owned(),
                line: 7,
            };
            assert_eq!(
                cited_paths(&row),
                vec![
                    "crates/pdf2-render/tests/shading.rs".to_owned(),
                    "src/edit.rs".to_owned()
                ]
            );
        }

        #[test]
        fn a_cited_path_that_does_not_exist_is_reported() {
            let wrong = "\
| Feature | Status | Evidence / owner |
| --- | --- | --- |
| Oracle | shipped | `crates/pdf2-oracle`, owner: item 1 |
| Quality | scheduled 2b | `tests/shading.rs` |
| Shipped rank | shipped | `src/x.rs`, owner: item 3 |
";
            let problems = problems(&rows(wrong), &roadmap_items(ROADMAP), |path| {
                path != "tests/shading.rs"
            });
            assert!(
                problems.iter().any(|problem| problem
                    .contains("line 4: `Quality` cites `tests/shading.rs`, which does not exist")),
                "{problems:?}"
            );
        }

        #[test]
        fn a_scheduled_row_under_a_shipped_rank_is_a_contradiction() {
            let drifted = "\
| Feature | Status | Evidence / owner |
| --- | --- | --- |
| Oracle | shipped | `crates/pdf2-oracle`, owner: item 1 |
| Quality | scheduled 2b | `src/content.rs` |
| Ghost | scheduled 3 | `src/ghost.rs` |
";
            let problems = problems(&rows(drifted), &roadmap_items(ROADMAP), |_| true);
            assert!(
                problems.iter().any(|problem| problem.contains(
                    "`Ghost` is scheduled under roadmap item 3, which the roadmap marks shipped"
                )),
                "{problems:?}"
            );
        }

        #[test]
        fn a_scheduled_row_under_an_open_rank_is_fine() {
            let planned = "\
| Feature | Status | Evidence / owner |
| --- | --- | --- |
| Oracle | shipped | `crates/pdf2-oracle`, owner: item 1 |
| Quality | scheduled 2b | `src/content.rs` |
| Only | scheduled 3 | `src/x.rs` |
";
            let problems = problems(&rows(planned), &roadmap_items(ROADMAP), |_| true);
            // `3` is shipped, so this row *is* a contradiction; 2b is open and is not.
            assert_eq!(
                problems
                    .iter()
                    .filter(|problem| problem.contains("roadmap marks shipped"))
                    .count(),
                1,
                "{problems:?}"
            );
        }

        #[test]
        fn a_consistent_ledger_has_no_problems() {
            let rows = rows(GOOD);
            assert_eq!(rows.len(), 3, "{rows:?}");
            assert!(problems(&rows, &roadmap_items(ROADMAP), |_| true).is_empty());
        }

        #[test]
        fn a_dangling_item_number_is_reported() {
            let drifted = "\
| Feature | Status | Evidence / owner |
| --- | --- | --- |
| Oracle | shipped | `crates/pdf2-oracle`, owner: item 1 |
| Quality | scheduled 2b | `src/content.rs` |
| Ghost | scheduled 99 | nothing |
";
            let problems = problems(&rows(drifted), &roadmap_items(ROADMAP), |_| true);
            assert!(
                problems.iter().any(|problem| problem.contains("item 99")),
                "{problems:?}"
            );
        }

        #[test]
        fn an_unowned_roadmap_item_is_reported() {
            let missing = "\
| Feature | Status | Evidence / owner |
| --- | --- | --- |
| Oracle | shipped | `crates/pdf2-oracle`, owner: item 1 |
";
            let problems = problems(&rows(missing), &roadmap_items(ROADMAP), |_| true);
            assert!(
                problems.iter().any(|problem| problem.contains("item 2b")),
                "{problems:?}"
            );
        }

        #[test]
        fn a_shipped_row_without_evidence_is_reported() {
            let bare = "\
| Feature | Status | Evidence / owner |
| --- | --- | --- |
| Oracle | shipped |  |
| Quality | scheduled 2b | `src/content.rs` |
";
            let problems = problems(&rows(bare), &roadmap_items(ROADMAP), |_| true);
            assert!(
                problems
                    .iter()
                    .any(|problem| problem.contains("no evidence")),
                "{problems:?}"
            );
        }
    }
}

/// The counts `docs/OBJECTIVES.md` quotes, recomputed from the documents.
///
/// The document states a status histogram, an open-row count, open ranks, deferred
/// items and the number of plans; before this chore those numbers were typed once and
/// trusted, which is the class of drift the whole objective is about. Print-only and
/// read-only: the *comparison* with the prose is the next step, so the two can be
/// proven apart.
fn objective() -> Result<(), String> {
    print!("{}", objective_report()?);
    Ok(())
}

/// The report the objective document quotes, recomputed from the documents.
fn objective_report() -> Result<String, String> {
    let features = std::fs::read_to_string("docs/FEATURES.md")
        .map_err(|error| format!("docs/FEATURES.md: {error}"))?;
    let roadmap = std::fs::read_to_string("docs/ROADMAP-NEXT.md")
        .map_err(|error| format!("docs/ROADMAP-NEXT.md: {error}"))?;
    let deferred = std::fs::read_to_string("docs/DEFERRED.md")
        .map_err(|error| format!("docs/DEFERRED.md: {error}"))?;
    let plans = std::fs::read_dir("docs/plans")
        .map_err(|error| format!("docs/plans: {error}"))?
        .filter_map(|entry| entry.ok())
        .filter(|entry| {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            name.ends_with(".md") && name != "README.md"
        })
        .count();
    Ok(objective_counts(&features, &roadmap, &deferred, plans).report())
}

/// The `text` block the document quotes the counts in: the one after its
/// "## Counts" heading that starts with `status rows:`, since that section also
/// quotes the ledger's own one-line summary.
fn counts_block(document: &str) -> Option<&str> {
    let after = document.split("## Counts").nth(1)?;
    let mut rest = after;
    while let Some(open) = rest.find("```text") {
        let body = &rest[open + "```text".len()..];
        let start = body.find('\n')? + 1;
        let end = body[start..].find("```")? + start;
        let block = &body[start..end];
        if block.starts_with("status rows:") {
            return Some(block);
        }
        rest = &body[end..];
    }
    None
}

/// Everything wrong with the numbers the document quotes.
///
/// The block is compared line for line, so a number that drifts says which line and
/// what both sides believe.
fn counts_problems(document: &str, report: &str) -> Vec<String> {
    let Some(block) = counts_block(document) else {
        return vec!["docs/OBJECTIVES.md has no ```text block under ## Counts".to_owned()];
    };
    let mut problems = Vec::new();
    let quoted: Vec<&str> = block.lines().collect();
    let counted: Vec<&str> = report.lines().collect();
    for (index, counted) in counted.iter().enumerate() {
        match quoted.get(index) {
            Some(quoted) if quoted == counted => {}
            Some(quoted) => problems.push(format!(
                "counts line {}: the document says `{quoted}`, the recount says `{counted}`",
                index + 1
            )),
            None => problems.push(format!(
                "counts line {}: the document stops early, the recount says `{counted}`",
                index + 1
            )),
        }
    }
    for (index, quoted) in quoted.iter().enumerate().skip(counted.len()) {
        problems.push(format!(
            "counts line {}: the document has `{quoted}`, which the recount does not",
            index + 1
        ));
    }
    problems
}

/// One count per line of the report, so a diff reads as a diff.
#[derive(Debug, PartialEq)]
struct ObjectiveCounts {
    /// `(status, rows)` in a fixed order, so the output is stable.
    statuses: Vec<(String, usize)>,
    /// Rows whose status is `scheduled` or `unplanned`.
    open: usize,
    /// Ranks the roadmap lists.
    ranks: usize,
    /// Ranks the roadmap does not mark ✓.
    open_ranks: usize,
    /// Deferred items still open.
    deferred: usize,
    /// Refusals with an ADR line.
    refusals: usize,
    /// Plan files, the README excluded.
    plans: usize,
}

impl ObjectiveCounts {
    fn rows(&self) -> usize {
        self.statuses.iter().map(|(_, count)| count).sum()
    }

    fn report(&self) -> String {
        let mut out = format!("status rows: {}\n", self.rows());
        for (status, count) in &self.statuses {
            out.push_str(&format!("  {status:<20} {count}\n"));
        }
        out.push_str(&format!(
            "open rows: {} ({} scheduled, {} unplanned)\n",
            self.open,
            self.statuses
                .iter()
                .find(|(status, _)| status == "scheduled")
                .map(|(_, count)| *count)
                .unwrap_or(0),
            self.statuses
                .iter()
                .find(|(status, _)| status == "unplanned")
                .map(|(_, count)| *count)
                .unwrap_or(0),
        ));
        out.push_str(&format!(
            "roadmap ranks: {}, open: {}\n",
            self.ranks, self.open_ranks
        ));
        out.push_str(&format!(
            "deferred open: {}, refusals: {}\n",
            self.deferred, self.refusals
        ));
        out.push_str(&format!("plans: {}\n", self.plans));
        out
    }
}

/// The statuses the histogram knows, in the order it prints them.
const STATUSES: [&str; 8] = [
    "shipped",
    "shipped (partial)",
    "partial",
    "not applicable",
    "deferred",
    "refused",
    "scheduled",
    "unplanned",
];

fn objective_counts(
    features: &str,
    roadmap: &str,
    deferred: &str,
    plans: usize,
) -> ObjectiveCounts {
    let mut histogram: std::collections::BTreeMap<&str, usize> = std::collections::BTreeMap::new();
    for line in features.lines() {
        let Some(rest) = line.strip_prefix("| ") else {
            continue;
        };
        if rest.starts_with("---") {
            continue;
        }
        let cells: Vec<&str> = rest.split('|').map(str::trim).collect();
        if cells.len() < 3 {
            continue;
        }
        let status = cells[1];
        // The longest match wins: `shipped (partial)` before `shipped`.
        let key = STATUSES
            .iter()
            .filter(|known| {
                status == **known
                    || (status.starts_with(**known)
                        && status[known.len()..].starts_with([' ', '(']))
            })
            .max_by_key(|known| known.len());
        if let Some(key) = key {
            *histogram.entry(key).or_default() += 1;
        }
    }
    let statuses: Vec<(String, usize)> = STATUSES
        .iter()
        .map(|status| {
            (
                (*status).to_owned(),
                histogram.get(status).copied().unwrap_or(0),
            )
        })
        .filter(|(_, count)| *count > 0)
        .collect();
    let open: usize = statuses
        .iter()
        .filter(|(status, _)| status == "scheduled" || status == "unplanned")
        .map(|(_, count)| count)
        .sum();

    let mut ranks = 0;
    let mut open_ranks = 0;
    for line in roadmap.lines() {
        let Some(rest) = line.strip_prefix("| ") else {
            continue;
        };
        let rank = rest.split(' ').next().unwrap_or("");
        let numeric = rank.trim_end_matches(|c: char| c.is_ascii_alphabetic());
        if numeric.is_empty() || !numeric.bytes().all(|b| b.is_ascii_digit()) {
            continue;
        }
        ranks += 1;
        if !rest.split('|').next().unwrap_or("").contains('✓') {
            open_ranks += 1;
        }
    }

    // `docs/DEFERRED.md`: a row is still open unless it is struck through (shipped)
    // or names a rank the roadmap marks ✓ (the "reinstated" table names one).
    // Section 2 is the refusals, one row each.
    let shipped: std::collections::BTreeSet<&str> = roadmap
        .lines()
        .filter_map(|line| {
            let rest = line.strip_prefix("| ")?;
            let rank = rest.split(' ').next()?;
            let numeric = rank.trim_end_matches(|c: char| c.is_ascii_alphabetic());
            if numeric.is_empty() || !numeric.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            rest.split('|').next().filter(|cell| cell.contains('✓'))?;
            Some(rank)
        })
        .collect();
    let mut deferred_open = 0;
    let mut refusals = 0;
    let mut section = 0;
    for line in deferred.lines() {
        if line.starts_with("## 1.") {
            section = 1;
            continue;
        }
        if line.starts_with("## 2.") {
            section = 2;
            continue;
        }
        if line.starts_with("## 3.") {
            section = 3;
            continue;
        }
        if !line.starts_with("| ") || line.starts_with("| ---") || line.starts_with("| Item") {
            continue;
        }
        let cells: Vec<&str> = line
            .trim_start_matches("| ")
            .split('|')
            .map(str::trim)
            .collect();
        let first = cells.first().copied().unwrap_or("");
        match section {
            2 if !first.is_empty() => refusals += 1,
            1 | 0 if !first.starts_with("~~") => {
                // A row that names a shipped rank has shipped, whatever the table.
                let shipped_row = cells.iter().any(|cell| {
                    shipped.contains(cell.trim_matches(|c: char| !c.is_ascii_alphanumeric()))
                });
                if !shipped_row {
                    deferred_open += 1;
                }
            }
            _ => {}
        }
    }

    ObjectiveCounts {
        statuses,
        open,
        ranks,
        open_ranks,
        deferred: deferred_open,
        refusals,
        plans,
    }
}

#[cfg(test)]
mod counts_tests {
    use super::{counts_block, counts_problems};

    const DOC: &str = "\
## Counts

`ledger` prints:

```text
ledger: 114 rows
```

and the recount is:

```text
status rows: 2
  shipped              2
```
";

    #[test]
    fn the_block_is_the_one_that_starts_with_the_histogram() {
        let block = counts_block(DOC).expect("a block");
        assert!(block.starts_with("status rows: 2"), "{block:?}");
    }

    #[test]
    fn a_matching_recount_has_no_problems() {
        let report = "status rows: 2\n  shipped              2\n";
        assert!(counts_problems(DOC, report).is_empty());
    }

    #[test]
    fn a_drifted_number_names_the_line_and_both_sides() {
        let report = "status rows: 3\n  shipped              2\n";
        let problems = counts_problems(DOC, report);
        assert_eq!(problems.len(), 1, "{problems:?}");
        assert!(
            problems[0].contains("the document says `status rows: 2`"),
            "{problems:?}"
        );
        assert!(
            problems[0].contains("the recount says `status rows: 3`"),
            "{problems:?}"
        );
    }

    #[test]
    fn a_block_that_stops_early_and_one_that_runs_long_are_both_reported() {
        // The recount shorter than the block: the document claims a line that is gone.
        let short_report = "status rows: 2\n";
        let problems = counts_problems(DOC, short_report);
        assert!(
            problems[0].contains("which the recount does not"),
            "{problems:?}"
        );
        // The recount longer than the block: the document stops early.
        let long_report = "status rows: 2\n  shipped              2\nplans: 9\n";
        let problems = counts_problems(DOC, long_report);
        assert!(
            problems[0].contains("the document stops early"),
            "{problems:?}"
        );
    }

    #[test]
    fn a_document_without_the_block_is_reported() {
        let problems = counts_problems("no counts here", "status rows: 1\n");
        assert_eq!(problems.len(), 1, "{problems:?}");
        assert!(
            problems[0].contains("no ```text block under ## Counts"),
            "{problems:?}"
        );
    }
}

#[cfg(test)]
mod objective_tests {
    use super::objective_counts;

    const FEATURES: &str = "\
| Feature | Status | Evidence |
| --- | --- | --- |
| a | shipped | `src/a.rs` |
| b | shipped (partial) | `src/b.rs` |
| c | scheduled 10 | `src/c.rs` |
| d | unplanned | |
| e | refused | ADR 1 |
";

    const ROADMAP: &str = "\
| Rank | Item |
| --- | --- |
| 10 | open one |
| 11 ✓ | shipped one |
";

    const DEFERRED: &str = "\
## Reinstated

| Item | Rank | Plan |
| --- | --- | --- |
| Editing | 11 | [plan](plans/editing.md) |
| Forms | 12 | [plan](plans/forms.md) |

## 1. Out of scope

| Item | Why |
| --- | --- |
| ~~Shipped~~ | done |
| ICC | a decision |

## 2. Refused by design

| Item | ADR |
| --- | --- |
| Racing | ADR 0001 |
";

    #[test]
    fn the_histogram_counts_every_status_in_a_fixed_order() {
        let counts = objective_counts(FEATURES, ROADMAP, DEFERRED, 3);
        assert_eq!(counts.rows(), 5, "{counts:?}");
        assert_eq!(counts.open, 2, "{counts:?}");
        assert_eq!(
            counts.statuses,
            vec![
                ("shipped".to_owned(), 1),
                ("shipped (partial)".to_owned(), 1),
                ("refused".to_owned(), 1),
                ("scheduled".to_owned(), 1),
                ("unplanned".to_owned(), 1),
            ]
        );
    }

    #[test]
    fn ranks_are_counted_with_the_ones_the_roadmap_marks_shipped() {
        let counts = objective_counts(FEATURES, ROADMAP, DEFERRED, 0);
        assert_eq!((counts.ranks, counts.open_ranks), (2, 1), "{counts:?}");
    }

    #[test]
    fn a_deferred_row_ships_when_struck_through_or_naming_a_shipped_rank() {
        let counts = objective_counts(FEATURES, ROADMAP, DEFERRED, 0);
        // `Editing` names rank 11 (✓) and `~~Shipped~~` is struck; `Forms` (12) and
        // `ICC` (no rank cell) are open.
        assert_eq!(counts.deferred, 2, "{counts:?}");
        assert_eq!(counts.refusals, 1, "{counts:?}");
    }

    #[test]
    fn the_report_prints_one_line_per_number() {
        let report = objective_counts(FEATURES, ROADMAP, DEFERRED, 3).report();
        assert!(report.starts_with("status rows: 5\n"), "{report}");
        assert!(
            report.contains("open rows: 2 (1 scheduled, 1 unplanned)"),
            "{report}"
        );
        assert!(report.contains("roadmap ranks: 2, open: 1"), "{report}");
        assert!(report.contains("deferred open: 2, refusals: 1"), "{report}");
        assert!(report.contains("plans: 3"), "{report}");
    }
}

/// The citation contract with `docs/OBJECTIVES.md`: every `` `path:line` `` that
/// document cites must land inside a file that exists.
///
/// This is the half the ledger cannot do for itself — `ledger::problems` reads
/// statuses and ranks, not prose — and it is deliberately narrow: existence, not
/// meaning. A citation that lands on the wrong line is only catchable once the
/// document cites an anchor instead of a number (the objective's next step), so
/// this check is the floor that stops a citation rotting into a missing file or a
/// line past the end.
mod citations {
    /// One `` `path:line` `` found in a document.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Citation {
        /// The line of the document the citation appears on, 1-based.
        pub at: usize,
        /// The repository-relative path it names.
        pub path: String,
        /// The snippet the citation is about, when it cites an anchor rather than
        /// a line: `path#snippet`. Absent for the `path:line` form.
        pub anchor: Option<String>,
        /// The first line it names, 1-based; `0` for the anchor form.
        pub start: usize,
        /// The last line it names, 1-based; `0` for the anchor form.
        pub end: usize,
    }

    /// The prefixes a citation may name. A backticked `https://…` or a crate name
    /// is not a citation, and neither is `` `src/data/` `` without a line.
    const ROOTS: [&str; 5] = ["docs/", "src/", "crates/", "tests/", "corpus/"];

    /// Every citation in `text`, in document order.
    pub fn parse(text: &str) -> Vec<Citation> {
        let mut found = Vec::new();
        for (index, line) in text.lines().enumerate() {
            let mut rest = line;
            while let Some(open) = rest.find('`') {
                let after = &rest[open + 1..];
                let Some(close) = after.find('`') else {
                    break;
                };
                found.extend(one(&after[..close], index + 1));
                rest = &after[close + 1..];
            }
        }
        found
    }

    /// The citations in one backticked span — empty when it is not a citation.
    ///
    /// A span may list several lines: the document writes `docs/DEFERRED.md:38,39,40`
    /// for three rows in one table and `crates/pdf2-bench/src/corpus.rs:91,195` for
    /// two functions, so a comma list is as many citations as it has elements.
    fn one(inner: &str, at: usize) -> Vec<Citation> {
        // The anchor form: `path#snippet`, where the snippet is what the file is
        // expected to contain. It survives an edit above it, which a line number
        // does not — the reason `fn cmaps` moved from 1092 to 1154 to 1344 while
        // this document cited it.
        if let Some((path, anchor)) = inner.split_once('#') {
            let anchor = anchor.trim();
            if !ROOTS.iter().any(|root| path.starts_with(root)) || anchor.is_empty() {
                return Vec::new();
            }
            return vec![Citation {
                at,
                path: path.to_owned(),
                anchor: Some(anchor.to_owned()),
                start: 0,
                end: 0,
            }];
        }
        let Some((path, spec)) = inner.rsplit_once(':') else {
            return Vec::new();
        };
        if !ROOTS.iter().any(|root| path.starts_with(root)) {
            return Vec::new();
        }
        let mut found = Vec::new();
        for element in spec.split(',') {
            let (start, end) = match element.split_once('-') {
                Some((start, end)) => (start, end),
                None => (element, element),
            };
            let (Ok(start), Ok(end)) = (start.parse::<usize>(), end.parse::<usize>()) else {
                return Vec::new();
            };
            // `0` is not a line, and a backwards range names nothing.
            if start == 0 || end < start {
                return Vec::new();
            }
            found.push(Citation {
                at,
                path: path.to_owned(),
                anchor: None,
                start,
                end,
            });
        }
        found
    }

    /// Everything wrong with the citations, given a way to read a path.
    ///
    /// The reader is a parameter so the check is testable without a working
    /// directory or a fixture tree: production passes `std::fs::read_to_string`.
    pub fn problems(
        citations: &[Citation],
        read: impl Fn(&str) -> Result<String, String>,
    ) -> Vec<String> {
        let mut problems = Vec::new();
        for citation in citations {
            let text = match read(&citation.path) {
                Ok(text) => text,
                Err(error) => {
                    problems.push(format!(
                        "line {}: `{}` cannot be read ({error})",
                        citation.at, citation.path
                    ));
                    continue;
                }
            };
            if let Some(anchor) = &citation.anchor {
                if !text.contains(anchor.as_str()) {
                    problems.push(format!(
                        "line {}: `{}` no longer contains `{anchor}`",
                        citation.at, citation.path
                    ));
                }
                continue;
            }
            let lines = text.lines().count();
            if citation.end > lines {
                problems.push(format!(
                    "line {}: `{}:{}` is past the end of a file with {lines} line(s)",
                    citation.at, citation.path, citation.end
                ));
            }
        }
        problems
    }

    #[cfg(test)]
    mod tests {
        use super::{Citation, parse, problems};

        const DOC: &str = "\
The gate runs (`cargo gate`); the parser lives at `crates/xtask/src/main.rs:17`,
the range form at `docs/FEATURES.md:71-79`, and a URL at `https://example.com:8080/x`.
";

        #[test]
        fn a_backticked_path_and_line_is_a_citation() {
            let found = parse(DOC);
            assert_eq!(found.len(), 2, "{found:?}");
            assert_eq!(found[0].path, "crates/xtask/src/main.rs");
            assert_eq!((found[0].at, found[0].start, found[0].end), (1, 17, 17));
            assert_eq!((found[1].at, found[1].start, found[1].end), (2, 71, 79));
        }

        #[test]
        fn a_url_or_a_bare_command_is_not_a_citation() {
            // The URL is skipped by its prefix; `cargo gate` has no line at all.
            assert!(parse("see `https://example.com:8080/x`").is_empty());
            assert!(parse("run `cargo gate`").is_empty());
        }

        #[test]
        fn a_citation_inside_its_file_has_no_problems() {
            let found = parse("`docs/FEATURES.md:2`");
            let reported = problems(&found, |_| Ok("one\ntwo\n".to_owned()));
            assert!(reported.is_empty(), "{reported:?}");
        }

        #[test]
        fn a_missing_file_is_reported_with_the_document_line() {
            let found = parse("text\n`docs/GONE.md:1`");
            let reported = problems(&found, |_| Err("no such file".to_owned()));
            assert_eq!(reported.len(), 1, "{reported:?}");
            assert!(
                reported[0].starts_with("line 2: `docs/GONE.md`"),
                "{reported:?}"
            );
        }

        #[test]
        fn a_line_past_the_end_is_reported() {
            let found = parse("`src/edit.rs:373`");
            let reported = problems(&found, |_| Ok("one\ntwo\n".to_owned()));
            assert_eq!(reported.len(), 1, "{reported:?}");
            assert!(
                reported[0].contains("past the end of a file with 2 line(s)"),
                "{reported:?}"
            );
        }

        #[test]
        fn an_anchor_survives_the_file_growing_above_it() {
            let found = parse("`crates/xtask/src/main.rs#fn cmaps`");
            assert_eq!(found.len(), 1, "{found:?}");
            assert_eq!(found[0].anchor.as_deref(), Some("fn cmaps"));
            assert_eq!((found[0].start, found[0].end), (0, 0));
            // Two different files, the snippet found in the one cited.
            let reported = problems(&found, |_| {
                Ok("// moved 200 lines down\nfn cmaps() {}\n".to_owned())
            });
            assert!(reported.is_empty(), "{reported:?}");
        }

        #[test]
        fn an_anchor_the_file_lost_is_reported() {
            let found = parse("word `docs/FEATURES.md#a row that was renamed`");
            let reported = problems(&found, |_| Ok("| a row | shipped |\n".to_owned()));
            assert_eq!(reported.len(), 1, "{reported:?}");
            assert!(
                reported[0].contains("no longer contains `a row that was renamed`"),
                "{reported:?}"
            );
        }

        #[test]
        fn both_forms_coexist_and_are_told_apart() {
            let found = parse("`src/edit.rs#Object::Array` then `src/edit.rs:373`");
            assert_eq!(found.len(), 2, "{found:?}");
            assert!(found[0].anchor.is_some());
            assert_eq!(found[1].anchor, None);
            assert_eq!((found[1].start, found[1].end), (373, 373));
        }

        #[test]
        fn an_empty_anchor_is_not_a_citation() {
            assert!(parse("`docs/FEATURES.md#`").is_empty());
            assert!(parse("`docs/FEATURES.md#   `").is_empty());
        }

        #[test]
        fn a_comma_list_is_one_citation_per_element() {
            let found = parse("`docs/DEFERRED.md:38,39,40`");
            assert_eq!(found.len(), 3, "{found:?}");
            assert_eq!(
                found.iter().map(|c| c.start).collect::<Vec<_>>(),
                vec![38, 39, 40]
            );
            assert!(
                found
                    .iter()
                    .all(|c| c.at == 1 && c.path == "docs/DEFERRED.md")
            );
        }

        #[test]
        fn a_range_is_checked_at_its_end() {
            let found = parse("`docs/FEATURES.md:1-3`");
            assert!(problems(&found, |_| Ok("one\ntwo\nthree\n".to_owned())).is_empty());
            let reported = problems(&found, |_| Ok("one\ntwo\n".to_owned()));
            assert!(reported[0].contains(":3`"), "{reported:?}");
        }

        #[test]
        fn the_parsed_citation_carries_its_document_line() {
            let found: Vec<Citation> = parse("`src/edit.rs:1`\n\n`src/edit.rs:2`");
            assert_eq!(found.iter().map(|c| c.at).collect::<Vec<_>>(), vec![1, 3]);
        }
    }
}

/// Measure a Tier B tree: every PDF under the given directories, one `check`
/// per file, and a histogram of what failed and why.
///
/// This is a measurement, not a gate: the point is a published distribution over
/// hundreds of real files, so the numbers have somewhere to come from that is not
/// this repository's own fixtures. Classes are normalised — offsets and paths
/// stripped — so that "malformed cross-reference generation" is one bar rather
/// than one bar per byte position.
fn tier_b(roots: &[String]) -> Result<(), String> {
    if roots.is_empty() {
        return Err("usage: cargo xtask tier-b <dir>... [--limit N]".to_owned());
    }
    let mut limit = usize::MAX;
    let mut directories: Vec<&String> = Vec::new();
    let mut index = 0;
    while index < roots.len() {
        if roots[index] == "--limit" {
            limit = roots
                .get(index + 1)
                .and_then(|value| value.parse().ok())
                .ok_or_else(|| "--limit needs a number".to_owned())?;
            index += 2;
            continue;
        }
        directories.push(&roots[index]);
        index += 1;
    }

    let mut files: Vec<std::path::PathBuf> = Vec::new();
    for root in &directories {
        collect_pdfs(std::path::Path::new(root), &mut files)?;
    }
    files.sort();
    files.truncate(limit);
    if files.is_empty() {
        return Err("no PDFs found under the given directories".to_owned());
    }
    run("cargo", &["build", "-q", "-p", "pdf2-cli"])?;

    let mut classes: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
    let mut examples: std::collections::BTreeMap<String, String> =
        std::collections::BTreeMap::new();
    let mut readable = 0;
    for path in &files {
        let output = std::process::Command::new("target/debug/pdf2")
            .arg("check")
            .arg(path)
            .output()
            .map_err(|error| format!("pdf2 check: {error}"))?;
        let success = output.status.success();
        // The per-page cause is on stdout and the summary on stderr, so both are
        // read: the histogram wants the cause.
        let text = format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        let class = if success {
            readable += 1;
            "readable".to_owned()
        } else {
            normalise_failure(&text)
        };
        examples
            .entry(class.clone())
            .or_insert_with(|| path.to_string_lossy().into_owned());
        *classes.entry(class).or_insert(0) += 1;
    }

    let mut ranked: Vec<(String, usize)> = classes.into_iter().collect();
    ranked.sort_by(|left, right| right.1.cmp(&left.1).then(left.0.cmp(&right.0)));
    let total = files.len();
    let mut report = String::new();
    report.push_str("# Tier B corpus report\n\n");
    report.push_str(&format!(
        "{} files, {} readable ({:.1}%), {} failing.\n\n",
        total,
        readable,
        100.0 * readable as f64 / total as f64,
        total - readable
    ));
    report.push_str("| Files | Share | Class | Example |\n| --- | --- | --- | --- |\n");
    for (class, count) in &ranked {
        report.push_str(&format!(
            "| {count} | {:.1}% | {} | {} |\n",
            100.0 * *count as f64 / total as f64,
            class,
            examples.get(class).map_or("", String::as_str)
        ));
    }
    std::fs::write("tier-b-report.md", &report).map_err(|error| error.to_string())?;
    println!("{report}");
    println!("wrote tier-b-report.md");
    Ok(())
}

/// Gate the PDF/A-2b clauses against the veraPDF corpus: both this validator and
/// veraPDF verdict each file, and the verdicts must agree case by case (rank
/// 13's exit). `dir` is a veraPDF-corpus directory such as
/// `PDF_A-2b/6.1 File structure/6.1.3 File trailer`.
///
/// veraPDF is the Java reference (ISO 19005-2); `VERAPDF_JAR` names its CLI jar
/// or `VERAPDF_CMD` a command that validates one file and prints
/// `isCompliant="true|false"`. A file this validator cannot open is a parse
/// failure, reported as such and not counted as a conformance disagreement —
/// veraPDF's verdict on an unparseable file is not a clause this build claims.
fn verapdf_agreement(args: &[String]) -> Result<(), String> {
    let mut profile = "pdfa-2b".to_owned();
    let mut dir: Option<&str> = None;
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--profile" => {
                let value = args
                    .get(index + 1)
                    .ok_or_else(|| "--profile needs a name".to_owned())?;
                profile = value.to_ascii_lowercase();
                index += 2;
            }
            other => {
                if dir.is_some() {
                    return Err("only one veraPDF corpus directory may be given".to_owned());
                }
                dir = Some(other);
                index += 1;
            }
        }
    }
    let flavour = match profile.as_str() {
        "pdfa-1b" => "1b",
        "pdfa-2b" => "2b",
        "pdfa-3b" => "3b",
        "pdfa-4" => "4",
        other => {
            return Err(format!(
                "unknown profile `{other}`; this build knows pdfa-1b, pdfa-2b, pdfa-3b and pdfa-4"
            ));
        }
    };
    let dir = dir.ok_or_else(|| {
        "usage: cargo xtask verapdf-agreement [--profile <name>] <verapdf-corpus-dir>".to_owned()
    })?;
    let root = std::path::Path::new(dir);
    if !root.is_dir() {
        return Err(format!("{}: no such directory", root.display()));
    }
    let mut files: Vec<std::path::PathBuf> = Vec::new();
    collect_pdfs(root, &mut files)?;
    files.sort();
    if files.is_empty() {
        return Err(format!("{}: no PDFs found", root.display()));
    }

    // The veraPDF command: VERAPDF_CMD if set (its last argument is the file
    // path, or it carries a `{file}` placeholder), else `java -jar $VERAPDF_JAR`.
    let verapdf: Vec<String> = match std::env::var("VERAPDF_CMD") {
        Ok(command) => {
            let mut parts: Vec<String> = command.split_whitespace().map(str::to_owned).collect();
            // Append the file placeholder only when the command does not carry one.
            if !parts.iter().any(|part| part == "{file}") {
                parts.push("{file}".to_owned());
            }
            parts
        }
        Err(_) => {
            let jar = std::env::var("VERAPDF_JAR")
                .map_err(|_| "set VERAPDF_JAR (veraPDF CLI jar) or VERAPDF_CMD".to_owned())?;
            vec![
                "java".to_owned(),
                "-jar".to_owned(),
                jar,
                "--flavour".to_owned(),
                flavour.to_owned(),
                "{file}".to_owned(),
            ]
        }
    };

    run("cargo", &["build", "-q", "-p", "pdf2-cli"])?;

    let mut agree = 0;
    let mut disagree = 0;
    let mut unparseable = 0;
    let mut report = String::new();
    report.push_str("# veraPDF agreement\n\n");
    report.push_str("| File | veraPDF | pdf2 | verdict |\n| --- | --- | --- | --- |\n");
    for path in &files {
        // Replace the {file} placeholder with the path.
        let args: Vec<String> = verapdf[1..]
            .iter()
            .map(|arg| {
                if arg == "{file}" {
                    path.to_string_lossy().into_owned()
                } else if arg == "{flavour}" {
                    flavour.to_owned()
                } else {
                    arg.clone()
                }
            })
            .collect();
        let mut command = Command::new(&verapdf[0]);
        command.args(&args);
        let vp_output = command
            .output()
            .map_err(|error| format!("veraPDF {path:?}: {error}"))?;
        let vp_text = String::from_utf8_lossy(&vp_output.stdout).into_owned();
        let vp_compliant = if vp_text.contains("isCompliant=\"true\"") {
            Some(true)
        } else if vp_text.contains("isCompliant=\"false\"") {
            Some(false)
        } else {
            None
        };

        // Our validator: any pdfa- finding is non-compliant.
        let our_output = Command::new("target/debug/pdf2")
            .arg("check")
            .arg(path)
            .arg("--profile")
            .arg(&profile)
            .output()
            .map_err(|error| format!("pdf2 check {path:?}: {error}"))?;
        let our_text = format!(
            "{}{}",
            String::from_utf8_lossy(&our_output.stdout),
            String::from_utf8_lossy(&our_output.stderr)
        );
        // A file that fails to open is a parse failure, not a conformance verdict.
        let opened = !our_text.contains("malformed") && !our_text.contains("does not open");
        let our_compliant = !our_text.contains("pdfa-") && !our_text.contains("pdfa4-");

        let verdict = match (vp_compliant, opened) {
            (Some(vp), true) if vp == our_compliant => {
                agree += 1;
                "agree"
            }
            (Some(_), true) => {
                disagree += 1;
                "DISAGREE"
            }
            _ => {
                unparseable += 1;
                "unparseable"
            }
        };
        report.push_str(&format!(
            "| {} | {} | {} | {verdict} |\n",
            path.file_name()
                .map(|n| n.to_string_lossy())
                .unwrap_or_default(),
            vp_compliant.map_or("?".to_owned(), |c| if c {
                "compliant"
            } else {
                "non-compliant"
            }
            .to_owned()),
            if opened {
                if our_compliant {
                    "compliant"
                } else {
                    "non-compliant"
                }
            } else {
                "unparseable"
            }
        ));
    }
    report.push_str(&format!(
        "\n{agree} agree, {disagree} disagree, {unparseable} unparseable.\n"
    ));
    println!("{report}");
    if disagree > 0 {
        return Err(format!("{disagree} case(s) disagree with veraPDF"));
    }
    Ok(())
}

/// Every `.pdf` below `root`, skipping anything that is not a directory entry.
fn collect_pdfs(root: &std::path::Path, out: &mut Vec<std::path::PathBuf>) -> Result<(), String> {
    if !root.exists() {
        return Err(format!("{}: no such directory", root.display()));
    }
    let mut stack = vec![root.to_path_buf()];
    while let Some(directory) = stack.pop() {
        let entries = std::fs::read_dir(&directory)
            .map_err(|error| format!("{}: {error}", directory.display()))?;
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else if path
                .extension()
                .is_some_and(|extension| extension.eq_ignore_ascii_case("pdf"))
            {
                out.push(path);
            }
        }
    }
    Ok(())
}

/// A failure message with its coordinates removed, so equal causes rank together.
fn normalise_failure(message: &str) -> String {
    // `check` prints one `page N: text: …` line per unreadable page and a summary
    // `error:` line at the end; the page line carries the cause.
    let line = message
        .lines()
        .find(|line| line.contains(": text: ") || line.contains(": content: "))
        .or_else(|| message.lines().find(|line| line.contains("error:")))
        .or_else(|| message.lines().next())
        .unwrap_or("")
        .trim();
    if let Some(at) = line.find(": text: ").or_else(|| line.find(": content: ")) {
        let marker = if line[at..].starts_with(": text: ") {
            ": text: "
        } else {
            ": content: "
        };
        return line[at + marker.len()..].trim().to_owned();
    }
    let line = line.strip_prefix("error: ").unwrap_or(line);
    // Drop the file path prefix and any " at offset N" or "at line N".
    let mut text = match line.find(':') {
        Some(at) if !line[..at].contains(' ') => line[at + 1..].trim().to_owned(),
        _ => line.to_owned(),
    };
    while let Some(at) = text.find(" at offset ") {
        let rest = &text[at + " at offset ".len()..];
        let end = rest
            .find(|character: char| !character.is_ascii_digit())
            .unwrap_or(rest.len());
        text.replace_range(at..at + " at offset ".len() + end, "");
    }
    text
}

/// Measure what the library does with the committed corpus: one line per file,
/// the classes of failure, and a reminder that this is evidence, not a gate.
fn corpus() -> Result<(), String> {
    let directory = std::path::Path::new("corpus/tier-a");
    if !directory.is_dir() {
        return Err("corpus/tier-a is missing; see docs/PROOF.md".to_owned());
    }
    let mut files: Vec<_> = std::fs::read_dir(directory)
        .map_err(|error| format!("{}: {error}", directory.display()))?
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| path.extension().is_some_and(|extension| extension == "pdf"))
        .collect();
    files.sort();

    run(
        "cargo",
        &["build", "-q", "-p", "pdf2-cli", "-p", "pdf2-render"],
    )?;
    let mut readable = 0;
    let mut rendered = 0;
    let mut classes: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
    for path in &files {
        let name = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        let check = std::process::Command::new("target/debug/pdf2")
            .args(["check"])
            .arg(path)
            .output()
            .map_err(|error| format!("pdf2 check: {error}"))?;
        let text = std::process::Command::new("target/debug/pdf2")
            .args(["text"])
            .arg(path)
            .output()
            .map_err(|error| format!("pdf2 text: {error}"))?;
        let render = std::process::Command::new("target/debug/pdf2-render-golden")
            .args(["--fixture"])
            .arg(path)
            .args([
                "--page",
                "1",
                "--scale",
                "1",
                "--bless",
                "--out",
                "/tmp/pdf2-corpus.png",
            ])
            .output()
            .map_err(|error| format!("pdf2-render-golden: {error}"))?;

        let mut reasons = Vec::new();
        if !text.status.success() {
            let message = format!(
                "{}{}",
                String::from_utf8_lossy(&text.stderr),
                String::from_utf8_lossy(&text.stdout)
            );
            let reason = message
                .lines()
                .find(|line| !line.trim().is_empty())
                .map(|line| {
                    // `error: <path>: <reason>` -> `<reason>`
                    line.rsplit(": ").next().unwrap_or(line).trim().to_owned()
                })
                .unwrap_or_else(|| "text extraction failed".to_owned());
            if !reasons.contains(&reason) {
                *classes.entry(reason.clone()).or_insert(0) += 1;
            }
            reasons.push(reason);
        }
        if !check.status.success() && text.status.success() {
            *classes.entry("check failed".to_owned()).or_insert(0) += 1;
            reasons.push("check failed".to_owned());
        }
        if render.status.success() {
            rendered += 1;
        } else {
            let message = String::from_utf8_lossy(&render.stderr);
            let reason = message
                .lines()
                .find(|line| !line.trim().is_empty())
                .map(|line| line.rsplit(": ").next().unwrap_or(line).trim().to_owned())
                .unwrap_or_else(|| "render failed".to_owned());
            if !reasons.contains(&reason) {
                *classes.entry(reason.clone()).or_insert(0) += 1;
            }
            reasons.push(reason);
        }
        if check.status.success() && text.status.success() {
            readable += 1;
        }
        println!(
            "{name:44} readable={:<5} rendered={:<5} {}",
            check.status.success(),
            render.status.success(),
            reasons.join("; ")
        );
    }
    println!(
        "\n{} files: {readable} fully readable, {rendered} rendered",
        files.len()
    );
    for (reason, count) in &classes {
        println!("  {count:>2} x {reason}");
    }
    Ok(())
}

/// The demo is a page, so it is tested the way a person uses it: in a browser.
fn demo() -> Result<(), String> {
    wasm_package()?;
    run("node", &["--no-warnings", "crates/pdf2-wasm/demo-test.mjs"])
}

/// The commit this build came from: `GITHUB_SHA` when CI sets it, else git's
/// short revision, else `unknown`. A modified working tree appends `-dirty`,
/// because a build that included uncommitted changes is not the commit it names.
fn revision() -> String {
    const LENGTH: usize = 12;
    let short = |text: &str| {
        let trimmed = text.trim();
        let hex: String = trimmed
            .chars()
            .take(LENGTH)
            .filter(char::is_ascii_hexdigit)
            .collect();
        (hex.len() == LENGTH).then_some(hex)
    };
    let base = std::env::var("GITHUB_SHA")
        .ok()
        .and_then(|sha| short(&sha))
        .or_else(|| {
            let output = Command::new("git")
                .args(["rev-parse", &format!("--short={LENGTH}"), "HEAD"])
                .output()
                .ok()?;
            output
                .status
                .success()
                .then(|| String::from_utf8_lossy(&output.stdout).to_string())
                .and_then(|text| short(&text))
        })
        .unwrap_or_else(|| "unknown".to_owned());
    if base != "unknown" && is_dirty() {
        return format!("{base}-dirty");
    }
    base
}

/// Whether the working tree has changes, so a build can say so.
fn is_dirty() -> bool {
    Command::new("git")
        .args(["status", "--porcelain"])
        .output()
        .is_ok_and(|output| output.status.success() && !output.stdout.is_empty())
}

fn copy(from: &str, to: &str) -> Result<(), String> {
    if let Some(parent) = std::path::Path::new(to).parent() {
        std::fs::create_dir_all(parent)
            .map_err(|error| format!("{}: {error}", parent.display()))?;
    }
    std::fs::copy(from, to)
        .map(|_| ())
        .map_err(|error| format!("copying {from} to {to}: {error}"))
}

fn bench() -> Result<(), String> {
    run(
        "cargo",
        &["run", "--release", "-p", "pdf2-bench", "--", "--check"],
    )
}

fn fixtures() -> Result<(), String> {
    run("python3", &["tests/fixtures/make_fixtures.py"])
}

/// Rebuild the generated CMap data the library ships.
///
/// The inputs are Adobe's CMap resources (BSD-3-Clause, notice in
/// `vendor/adobe-cmaps/LICENSE.md`). Each pair of files composes a code → text
/// table: an encoding CMap maps bytes to CIDs, a Unicode CMap maps code units to
/// the same CIDs, and composing the second backwards gives each code its text.
///
/// Shipped pairs:
/// - `90ms-RKSJ-H` + `UniJIS-UCS2-H` → Adobe-Japan1 (Shift-JIS)
/// - `GBK-EUC-H` + `UniGB-UCS2-H` → Adobe-GB1 (GBK/Chinese)
fn cmaps() -> Result<(), String> {
    let directory = std::path::Path::new("vendor/adobe-cmaps");

    // --- Adobe-Japan1: 90ms-RKSJ-H + UniJIS-UCS2-H ---
    let encoding = std::fs::read(directory.join("90ms-RKSJ-H"))
        .map_err(|error| format!("{}: {error}", directory.display()))?;
    let unicode = std::fs::read(directory.join("UniJIS-UCS2-H"))
        .map_err(|error| format!("{}: {error}", directory.display()))?;

    let codes = parse_cid_cmap(&encoding);
    let back = parse_cid_cmap(&unicode);
    if codes.is_empty() || back.is_empty() {
        return Err("a CMap parsed to no ranges".to_owned());
    }

    let cid_to_unicode = build_cid_to_unicode(&back);
    let pairs = compose_pairs(&codes, &cid_to_unicode, 0x20, 0x7D);

    let out = build_p2cv_table(&pairs, &[1, 2])?;
    let path = std::path::Path::new("src/data/japan1_90ms_rksj.bin");
    std::fs::create_dir_all("src/data").map_err(|error| error.to_string())?;
    std::fs::write(path, &out).map_err(|error| format!("{}: {error}", path.display()))?;
    println!(
        "{}: {} mappings, {} bytes",
        path.display(),
        pairs.len(),
        out.len()
    );

    // UniJIS-UCS2-H coverage table (P2VR: code == text for covered codes)
    let ids = build_p2vr_table(&back, &[2])?;
    let ids_path = std::path::Path::new("src/data/japan1_unijis_ucs2.bin");
    std::fs::write(ids_path, &ids).map_err(|error| error.to_string())?;
    println!("{}: {} bytes", ids_path.display(), ids.len());

    // --- Adobe-GB1: GBK-EUC-H + UniGB-UCS2-H ---
    let gbk_encoding = std::fs::read(directory.join("GBK-EUC-H"))
        .map_err(|error| format!("{}: {error}", directory.display()))?;
    let gbk_unicode = std::fs::read(directory.join("UniGB-UCS2-H"))
        .map_err(|error| format!("{}: {error}", directory.display()))?;

    let gbk_codes = parse_cid_cmap(&gbk_encoding);
    let gbk_back = parse_cid_cmap(&gbk_unicode);
    if gbk_codes.is_empty() || gbk_back.is_empty() {
        return Err("GBK CMap parsed to no ranges".to_owned());
    }

    let gbk_cid_to_unicode = build_cid_to_unicode(&gbk_back);
    // GBK-EUC-H has 1-byte codes (0x00-0x80) and 2-byte codes (0x8140-0xFEFE).
    // The ASCII half (0x20-0x7E) maps to proportional Latin CIDs that
    // UniGB-UCS2-H does not cover, same as the Japan1 case.
    let gbk_pairs = compose_pairs(&gbk_codes, &gbk_cid_to_unicode, 0x20, 0x7E);

    let gbk_out = build_p2cv_table(&gbk_pairs, &[1, 2])?;
    let gbk_path = std::path::Path::new("src/data/gb1_gbk_euc_h.bin");
    std::fs::write(gbk_path, &gbk_out)
        .map_err(|error| format!("{}: {error}", gbk_path.display()))?;
    println!(
        "{}: {} mappings, {} bytes",
        gbk_path.display(),
        gbk_pairs.len(),
        gbk_out.len()
    );

    // --- Adobe-CNS1: B5pc-H + UniCNS-UCS2-H (Big5, Traditional Chinese) ---
    compose_encoding(
        directory,
        "B5pc-H",
        "UniCNS-UCS2-H",
        "src/data/cns1_b5pc_h.bin",
    )?;

    // --- Adobe-Korea1: KSCms-UHC-H + UniKS-UCS2-H (CP949, Korean) ---
    compose_encoding(
        directory,
        "KSCms-UHC-H",
        "UniKS-UCS2-H",
        "src/data/korea1_kscms_uhc_h.bin",
    )?;

    // --- Additional encoding variants, each pairing with the collection's
    // Unicode CMap. These widen the set of `/Encoding` names a CJK page can
    // resolve without adding a new Unicode CMap or feature. ---
    // Adobe-Japan1 EUC-H (EUC-JP) + UniJIS-UCS2-H.
    compose_encoding(
        directory,
        "EUC-H",
        "UniJIS-UCS2-H",
        "src/data/japan1_euc_h.bin",
    )?;
    // Adobe-GB1 GBpc-EUC-H (GB peripheral EUC) + UniGB-UCS2-H.
    compose_encoding(
        directory,
        "GBpc-EUC-H",
        "UniGB-UCS2-H",
        "src/data/gb1_gbpc_euc_h.bin",
    )?;
    // Adobe-CNS1 CNS-EUC-H (CNS EUC) + UniCNS-UCS2-H.
    compose_encoding(
        directory,
        "CNS-EUC-H",
        "UniCNS-UCS2-H",
        "src/data/cns1_cns_euc_h.bin",
    )?;
    // Adobe-Korea1 KSCpc-EUC-H (Korean PC EUC) + UniKS-UCS2-H.
    compose_encoding(
        directory,
        "KSCpc-EUC-H",
        "UniKS-UCS2-H",
        "src/data/korea1_kscpc_euc_h.bin",
    )?;

    // --- Second batch of encoding variants, same pairing rule. ---
    // Adobe-Japan1 RKSJ-H (base Shift-JIS) + UniJIS-UCS2-H.
    compose_encoding(
        directory,
        "RKSJ-H",
        "UniJIS-UCS2-H",
        "src/data/japan1_rksj_h.bin",
    )?;
    // Adobe-Japan1 78-RKSJ-H (older Shift-JIS) + UniJIS-UCS2-H.
    compose_encoding(
        directory,
        "78-RKSJ-H",
        "UniJIS-UCS2-H",
        "src/data/japan1_78_rksj_h.bin",
    )?;
    // Adobe-GB1 GB-EUC-H (GB EUC) + UniGB-UCS2-H.
    compose_encoding(
        directory,
        "GB-EUC-H",
        "UniGB-UCS2-H",
        "src/data/gb1_gb_euc_h.bin",
    )?;
    // Adobe-CNS1 CNS-EUC-V (CNS EUC vertical) + UniCNS-UCS2-H.
    compose_encoding(
        directory,
        "CNS-EUC-V",
        "UniCNS-UCS2-H",
        "src/data/cns1_cns_euc_v.bin",
    )?;
    // Adobe-Korea1 KSC-EUC-H (Korean EUC) + UniKS-UCS2-H.
    compose_encoding(
        directory,
        "KSC-EUC-H",
        "UniKS-UCS2-H",
        "src/data/korea1_ksc_euc_h.bin",
    )?;

    // --- Third batch of encoding variants, same pairing rule. ---
    // Adobe-Japan1 78-EUC-H (older EUC-JP) + UniJIS-UCS2-H.
    compose_encoding(
        directory,
        "78-EUC-H",
        "UniJIS-UCS2-H",
        "src/data/japan1_78_euc_h.bin",
    )?;

    // Adobe-CNS1 ETen-B5-H (ETen Big5) + UniCNS-UCS2-H.
    compose_encoding(
        directory,
        "ETen-B5-H",
        "UniCNS-UCS2-H",
        "src/data/cns1_eten_b5_h.bin",
    )?;

    // --- Fourth batch of encoding variants, same pairing rule. ---
    // Adobe-Japan1 83pv-RKSJ-H (Shift-JIS '83pv' variant) + UniJIS-UCS2-H.
    compose_encoding(
        directory,
        "83pv-RKSJ-H",
        "UniJIS-UCS2-H",
        "src/data/japan1_83pv_rksj_h.bin",
    )?;
    // Adobe-Japan1 90pv-RKSJ-H (Shift-JIS '90pv' variant) + UniJIS-UCS2-H.
    compose_encoding(
        directory,
        "90pv-RKSJ-H",
        "UniJIS-UCS2-H",
        "src/data/japan1_90pv_rksj_h.bin",
    )?;

    // --- Fifth batch of encoding variants, same pairing rule. ---
    // Adobe-Japan1 78-H (older EUC) + UniJIS-UCS2-H.
    compose_encoding(
        directory,
        "78-H",
        "UniJIS-UCS2-H",
        "src/data/japan1_78_h.bin",
    )?;
    // Adobe-Japan1 Ext-H (extension) + UniJIS-UCS2-H.
    compose_encoding(
        directory,
        "Ext-H",
        "UniJIS-UCS2-H",
        "src/data/japan1_ext_h.bin",
    )?;
    // Adobe-CNS1 CNS1-H (CNS 1) + UniCNS-UCS2-H.
    compose_encoding(
        directory,
        "CNS1-H",
        "UniCNS-UCS2-H",
        "src/data/cns1_cns1_h.bin",
    )?;

    // --- Sixth batch of encoding variants, same pairing rule. ---
    // Adobe-Korea1 KSC-H (Korean) + UniKS-UCS2-H.
    compose_encoding(
        directory,
        "KSC-H",
        "UniKS-UCS2-H",
        "src/data/korea1_ksc_h.bin",
    )?;
    // Adobe-Korea1 KSC-Johab-H (Korean Johab) + UniKS-UCS2-H.
    compose_encoding(
        directory,
        "KSC-Johab-H",
        "UniKS-UCS2-H",
        "src/data/korea1_ksc_johab_h.bin",
    )?;
    // Adobe-CNS1 B5-H (Big5) + UniCNS-UCS2-H.
    compose_encoding(directory, "B5-H", "UniCNS-UCS2-H", "src/data/cns1_b5_h.bin")?;
    // Adobe-CNS1 CNS2-H (CNS 2) + UniCNS-UCS2-H.
    compose_encoding(
        directory,
        "CNS2-H",
        "UniCNS-UCS2-H",
        "src/data/cns1_cns2_h.bin",
    )?;
    // Adobe-CNS1 ETHK-B5-H (ETHK Big5) + UniCNS-UCS2-H.
    compose_encoding(
        directory,
        "ETHK-B5-H",
        "UniCNS-UCS2-H",
        "src/data/cns1_ethk_b5_h.bin",
    )?;
    // Adobe-GB1 GBK2K-H (GBK2K) + UniGB-UCS2-H.
    compose_encoding(
        directory,
        "GBK2K-H",
        "UniGB-UCS2-H",
        "src/data/gb1_gbk2k_h.bin",
    )?;
    // Adobe-GB1 GBT-EUC-H (GB/T EUC) + UniGB-UCS2-H.
    compose_encoding(
        directory,
        "GBT-EUC-H",
        "UniGB-UCS2-H",
        "src/data/gb1_gbt_euc_h.bin",
    )?;

    // --- Seventh batch of encoding variants, same pairing rule. ---
    // Adobe-CNS1 HKdla-B5-H (HK default look-alike) + UniCNS-UCS2-H.
    compose_encoding(
        directory,
        "HKdla-B5-H",
        "UniCNS-UCS2-H",
        "src/data/cns1_hkdla_b5_h.bin",
    )?;
    // Adobe-CNS1 HKdlb-B5-H (HK default look-alike B) + UniCNS-UCS2-H.
    compose_encoding(
        directory,
        "HKdlb-B5-H",
        "UniCNS-UCS2-H",
        "src/data/cns1_hkdlb_b5_h.bin",
    )?;
    // Adobe-CNS1 HKgccs-B5-H (HK government) + UniCNS-UCS2-H.
    compose_encoding(
        directory,
        "HKgccs-B5-H",
        "UniCNS-UCS2-H",
        "src/data/cns1_hkgccs_b5_h.bin",
    )?;
    // Adobe-GB1 GBKp-EUC-H (GBK peripheral) + UniGB-UCS2-H.
    compose_encoding(
        directory,
        "GBKp-EUC-H",
        "UniGB-UCS2-H",
        "src/data/gb1_gbkp_euc_h.bin",
    )?;
    // Adobe-GB1 GBTpc-EUC-H (GB/T peripheral) + UniGB-UCS2-H.
    compose_encoding(
        directory,
        "GBTpc-EUC-H",
        "UniGB-UCS2-H",
        "src/data/gb1_gbt_pc_euc_h.bin",
    )?;
    // Adobe-Korea1 KSCms-UHC-HW-H (Korean HW) + UniKS-UCS2-H.
    compose_encoding(
        directory,
        "KSCms-UHC-HW-H",
        "UniKS-UCS2-H",
        "src/data/korea1_kscms_uhc_hw_h.bin",
    )?;

    // --- Eighth batch of encoding variants, same pairing rule. ---
    // Adobe-CNS1 HKm314-B5-H (HK m314) + UniCNS-UCS2-H.
    compose_encoding(
        directory,
        "HKm314-B5-H",
        "UniCNS-UCS2-H",
        "src/data/cns1_hkm314_b5_h.bin",
    )?;
    // Adobe-CNS1 HKm471-B5-H (HK m471) + UniCNS-UCS2-H.
    compose_encoding(
        directory,
        "HKm471-B5-H",
        "UniCNS-UCS2-H",
        "src/data/cns1_hkm471_b5_h.bin",
    )?;
    // Adobe-CNS1 HKscs-B5-H (HK scs) + UniCNS-UCS2-H.
    compose_encoding(
        directory,
        "HKscs-B5-H",
        "UniCNS-UCS2-H",
        "src/data/cns1_hkscs_b5_h.bin",
    )?;

    // --- Ninth batch of encoding variants, same pairing rule. ---
    // Adobe-Japan1 78ms-RKSJ-H (Shift-JIS '78ms') + UniJIS-UCS2-H.
    compose_encoding(
        directory,
        "78ms-RKSJ-H",
        "UniJIS-UCS2-H",
        "src/data/japan1_78ms_rksj_h.bin",
    )?;
    // Adobe-Japan1 90msp-RKSJ-H (Shift-JIS '90msp') + UniJIS-UCS2-H.
    compose_encoding(
        directory,
        "90msp-RKSJ-H",
        "UniJIS-UCS2-H",
        "src/data/japan1_90msp_rksj_h.bin",
    )?;
    // Adobe-Japan1 Add-RKSJ-H (addition) + UniJIS-UCS2-H.
    compose_encoding(
        directory,
        "Add-RKSJ-H",
        "UniJIS-UCS2-H",
        "src/data/japan1_add_rksj_h.bin",
    )?;
    // Adobe-Japan1 Ext-RKSJ-H (extension) + UniJIS-UCS2-H.
    compose_encoding(
        directory,
        "Ext-RKSJ-H",
        "UniJIS-UCS2-H",
        "src/data/japan1_ext_rksj_h.bin",
    )?;
    // Adobe-GB1 GBT-H (GB/T) + UniGB-UCS2-H.
    compose_encoding(directory, "GBT-H", "UniGB-UCS2-H", "src/data/gb1_gbt_h.bin")?;

    // --- Tenth batch of encoding variants, same pairing rule. ---
    // Adobe-Japan1 Add-H (addition) + UniJIS-UCS2-H.
    compose_encoding(
        directory,
        "Add-H",
        "UniJIS-UCS2-H",
        "src/data/japan1_add_h.bin",
    )?;
    // Adobe-Japan1 NWP-H (NWP) + UniJIS-UCS2-H.
    compose_encoding(
        directory,
        "NWP-H",
        "UniJIS-UCS2-H",
        "src/data/japan1_nwp_h.bin",
    )?;

    Ok(())
}

/// Compose one code → text table from an encoding CMap and its Unicode CMap, the
/// same pairing the Japan1 and GB1 tables above use: the encoding maps bytes to
/// CIDs, the Unicode maps code units to the same CIDs, and composing the second
/// backwards gives each code its text. The ASCII half (0x20-0x7E) maps to
/// proportional Latin CIDs the Unicode CMap does not cover, as in the Japan1 case.
fn compose_encoding(
    directory: &std::path::Path,
    encoding_name: &str,
    unicode_name: &str,
    out_path: &str,
) -> Result<(), String> {
    let encoding = std::fs::read(directory.join(encoding_name))
        .map_err(|error| format!("{}: {error}", directory.display()))?;
    let unicode = std::fs::read(directory.join(unicode_name))
        .map_err(|error| format!("{}: {error}", directory.display()))?;
    let codes = parse_cid_cmap(&encoding);
    let back = parse_cid_cmap(&unicode);
    if codes.is_empty() || back.is_empty() {
        return Err(format!("{encoding_name} CMap parsed to no ranges"));
    }
    let cid_to_unicode = build_cid_to_unicode(&back);
    let pairs = compose_pairs(&codes, &cid_to_unicode, 0x20, 0x7E);
    let out = build_p2cv_table(&pairs, &[1, 2])?;
    let path = std::path::Path::new(out_path);
    std::fs::write(path, &out).map_err(|error| format!("{}: {error}", path.display()))?;
    println!(
        "{}: {} mappings, {} bytes",
        path.display(),
        pairs.len(),
        out.len()
    );
    Ok(())
}

/// Build a CID → Unicode map from a Unicode CMap, ranking compatibility/radical
/// codes below ordinary ones so 日 wins over ⽇.
fn build_cid_to_unicode(back: &[(u32, u32)]) -> std::collections::BTreeMap<u32, u32> {
    fn rank(code: u32) -> u8 {
        match code {
            0x2E80..=0x2FDF | 0xF900..=0xFAFF | 0xFE30..=0xFE4F => 1,
            _ => 0,
        }
    }
    let mut cid_to_unicode: std::collections::BTreeMap<u32, u32> =
        std::collections::BTreeMap::new();
    for (code, cid) in back {
        match cid_to_unicode.get(cid) {
            Some(existing) if rank(*existing) < rank(*code) => {}
            Some(existing) if rank(*existing) == rank(*code) && *existing <= *code => {}
            _ => {
                cid_to_unicode.insert(*cid, *code);
            }
        }
    }
    cid_to_unicode
}

/// Compose code → CID with CID → Unicode into code → Unicode pairs.
/// `ascii_low..=ascii_high` are filled in as identity when the Unicode CMap
/// does not cover them (the proportional Latin set).
fn compose_pairs(
    codes: &[(u32, u32)],
    cid_to_unicode: &std::collections::BTreeMap<u32, u32>,
    ascii_low: u16,
    ascii_high: u16,
) -> Vec<(u16, u16)> {
    let mut pairs: Vec<(u16, u16)> = Vec::new();
    for (code, cid) in codes {
        if *code > u32::from(u16::MAX) {
            continue;
        }
        let Some(unicode) = cid_to_unicode.get(cid) else {
            continue;
        };
        let Ok(unicode) = u16::try_from(*unicode) else {
            continue;
        };
        pairs.push((u16::try_from(*code).unwrap_or(u16::MAX), unicode));
    }
    let mapped: std::collections::BTreeSet<u16> = pairs.iter().map(|pair| pair.0).collect();
    for code in ascii_low..=ascii_high {
        if !mapped.contains(&code) {
            pairs.push((code, code));
        }
    }
    pairs.sort_unstable();
    pairs.dedup_by_key(|pair| pair.0);
    pairs
}

/// Build a P2CV (code → text varint) table.
fn build_p2cv_table(pairs: &[(u16, u16)], widths: &[u8]) -> Result<Vec<u8>, String> {
    let mut out = Vec::with_capacity(8 + pairs.len() * 2);
    out.extend_from_slice(b"P2CV");
    for width in widths {
        out.push(*width);
    }
    out.extend_from_slice(
        &u16::try_from(pairs.len())
            .map_err(|error| error.to_string())?
            .to_be_bytes(),
    );
    let (mut previous_code, mut previous_unicode) = (0_u32, 0_u32);
    for (code, unicode) in pairs {
        let code = u32::from(*code);
        let unicode = u32::from(*unicode);
        push_varint(&mut out, code - previous_code);
        let delta = i64::from(unicode) - i64::from(previous_unicode);
        let zigzag = ((delta << 1) ^ (delta >> 63)) as u64;
        push_varint(
            &mut out,
            u32::try_from(zigzag).map_err(|error| error.to_string())?,
        );
        previous_code = code;
        previous_unicode = unicode;
    }
    Ok(out)
}

/// Build a P2VR (code ranges, text == code) table from a Unicode CMap's coverage.
fn build_p2vr_table(back: &[(u32, u32)], widths: &[u8]) -> Result<Vec<u8>, String> {
    let mut covered: Vec<u32> = back.iter().map(|(code, _)| *code).collect();
    covered.sort_unstable();
    covered.dedup();
    let mut runs: Vec<(u32, u32)> = Vec::new();
    for code in &covered {
        match runs.last_mut() {
            Some((start, length)) if *start + *length == *code => *length += 1,
            _ => runs.push((*code, 1)),
        }
    }
    let mut ids = Vec::with_capacity(8 + runs.len() * 4);
    ids.extend_from_slice(b"P2VR");
    for width in widths {
        ids.push(*width);
    }
    ids.extend_from_slice(
        &u16::try_from(runs.len())
            .map_err(|error| error.to_string())?
            .to_be_bytes(),
    );
    let mut previous = 0_u32;
    for (start, length) in &runs {
        push_varint(&mut ids, *start - previous);
        push_varint(&mut ids, *length);
        previous = *start;
    }
    Ok(ids)
}

/// A little-endian base-128 varint.
fn push_varint(out: &mut Vec<u8>, mut value: u32) {
    loop {
        let mut byte = (value & 0x7F) as u8;
        value >>= 7;
        if value != 0 {
            byte |= 0x80;
        }
        out.push(byte);
        if value == 0 {
            break;
        }
    }
}

/// The `(code, cid)` pairs of a CID CMap: `begincidrange` and `begincidchar`.
fn parse_cid_cmap(data: &[u8]) -> Vec<(u32, u32)> {
    let mut pairs = Vec::new();
    let mut tokens: Vec<Token> = Vec::new();
    let mut index = 0;
    while index < data.len() {
        match data[index] {
            b'%' => {
                while index < data.len() && data[index] != b'\n' {
                    index += 1;
                }
            }
            b'<' if data.get(index + 1) != Some(&b'<') => {
                index += 1;
                let mut value = 0_u32;
                let mut digits = 0;
                while index < data.len() && data[index] != b'>' {
                    let byte = data[index];
                    index += 1;
                    let digit = match byte {
                        b'0'..=b'9' => u32::from(byte - b'0'),
                        b'a'..=b'f' => u32::from(byte - b'a') + 10,
                        b'A'..=b'F' => u32::from(byte - b'A') + 10,
                        _ => continue,
                    };
                    value = (value << 4) | digit;
                    digits += 1;
                }
                index += 1;
                if digits > 0 {
                    tokens.push(Token::Hex(value));
                }
            }
            b'0'..=b'9' => {
                let start = index;
                while index < data.len() && data[index].is_ascii_digit() {
                    index += 1;
                }
                let text = std::str::from_utf8(&data[start..index]).unwrap_or("0");
                tokens.push(Token::Number(text.parse().unwrap_or(0)));
            }
            byte if byte.is_ascii_alphabetic() || byte == b'-' => {
                let start = index;
                while index < data.len()
                    && (data[index].is_ascii_alphanumeric() || data[index] == b'-')
                {
                    index += 1;
                }
                tokens.push(Token::Keyword(
                    std::str::from_utf8(&data[start..index])
                        .unwrap_or("")
                        .to_owned(),
                ));
            }
            _ => index += 1,
        }
    }

    let mut position = 0;
    while position < tokens.len() {
        match &tokens[position] {
            Token::Keyword(keyword) if keyword == "begincidrange" => {
                position += 1;
                while let (
                    Some(Token::Hex(low)),
                    Some(Token::Hex(high)),
                    Some(Token::Number(cid)),
                ) = (
                    tokens.get(position),
                    tokens.get(position + 1),
                    tokens.get(position + 2),
                ) {
                    for code in *low..=*high {
                        pairs.push((code, *cid + (code - *low)));
                    }
                    position += 3;
                }
            }
            Token::Keyword(keyword) if keyword == "begincidchar" => {
                position += 1;
                while let (Some(Token::Hex(code)), Some(Token::Number(cid))) =
                    (tokens.get(position), tokens.get(position + 1))
                {
                    pairs.push((*code, *cid));
                    position += 2;
                }
            }
            _ => position += 1,
        }
    }
    pairs
}

enum Token {
    Hex(u32),
    Number(u32),
    Keyword(String),
}

fn bless() -> Result<(), String> {
    let fixtures = Command::new("python3")
        .arg("tests/fixtures/make_fixtures.py")
        .status()
        .map_err(|error| format!("python3: {error}"))?;
    if !fixtures.success() {
        return Err("generating fixtures failed".to_owned());
    }
    let tests = Command::new("cargo")
        .args(["test", "-p", "pdf2-render"])
        .env("BLESS", "1")
        .status()
        .map_err(|error| format!("cargo: {error}"))?;
    if !tests.success() {
        return Err("blessing the goldens failed".to_owned());
    }
    for (fixture, golden) in [("paths", "paths.png"), ("images", "images.png")] {
        let fixture = format!("tests/fixtures/{fixture}.pdf");
        let golden = format!("tests/fixtures/golden/{golden}");
        run(
            "cargo",
            &[
                "run",
                "--quiet",
                "-p",
                "pdf2-render",
                "--bin",
                "pdf2-render-golden",
                "--",
                "--fixture",
                &fixture,
                "--out",
                &golden,
                "--bless",
            ],
        )?;
    }
    println!("re-render the diff before committing: `git diff --stat tests/fixtures/golden`");
    Ok(())
}

fn run(program: &str, args: &[&str]) -> Result<(), String> {
    run_env(program, args, &[])
}

fn run_env(program: &str, args: &[&str], env: &[(&str, &str)]) -> Result<(), String> {
    println!("\n$ {program} {}", args.join(" "));
    let mut command = Command::new(program);
    command.args(args);
    for (name, value) in env {
        command.env(name, value);
    }
    let status = command
        .status()
        .map_err(|error| format!("running `{program}`: {error}"))?;
    if status.success() {
        return Ok(());
    }
    Err(format!("`{program} {}` failed", args.join(" ")))
}
