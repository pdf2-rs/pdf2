//! The 500-line source-file gate.
//!
//! Hand-written source files stay at or below 500 lines. Legacy files already
//! over that limit are frozen at their current line count in
//! `docs/file-lengths.tsv`: they may shrink, must not grow, and their entry is
//! removed once the file reaches 500 lines or fewer.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// Hand-written source files must fit in 500 lines.
pub(crate) const FILE_LINE_LIMIT: usize = 500;

/// Legacy files already over the limit, frozen at their recorded maximum.
const FILE_LINE_BASELINE: &str = "docs/file-lengths.tsv";

/// Extensions counted by the file-length gate.
const SOURCE_EXTENSIONS: &[&str] = &["rs", "py", "js", "mjs", "sh", "css", "html"];

/// Generated, vendored or corpus trees the line gate does not scan.
const SKIPPED_DIRS: &[&str] = &[
    ".git",
    "target",
    "node_modules",
    "pkg",
    "pkg-node",
    "vendor",
    "corpus",
];

pub(crate) fn check() -> Result<(), String> {
    let baseline = read_baseline()?;
    let mut paths = Vec::new();
    collect_source_files(Path::new("."), &mut paths)?;
    paths.sort();
    let mut files = Vec::with_capacity(paths.len());
    for path in &paths {
        let text =
            std::fs::read_to_string(path).map_err(|error| format!("reading {path}: {error}"))?;
        files.push((path.clone(), text.lines().count()));
    }
    let problems = file_length_problems(&files, &baseline);
    if !problems.is_empty() {
        return Err(format!(
            "file-length gate: {} problem(s) against the {FILE_LINE_LIMIT}-line limit\n{}",
            problems.len(),
            problems.join("\n")
        ));
    }
    let legacy = baseline.len();
    println!(
        "lines: {} source file(s) checked against {FILE_LINE_LIMIT} lines ({legacy} legacy file(s) frozen)",
        files.len()
    );
    Ok(())
}

fn read_baseline() -> Result<BTreeMap<String, usize>, String> {
    let text = std::fs::read_to_string(FILE_LINE_BASELINE)
        .map_err(|error| format!("reading {FILE_LINE_BASELINE}: {error}"))?;
    let mut baseline = BTreeMap::new();
    for (number, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (path, limit) = line.split_once('\t').ok_or_else(|| {
            format!(
                "{FILE_LINE_BASELINE}:{}: expected `path<TAB>lines`",
                number + 1
            )
        })?;
        let limit = limit.trim().parse::<usize>().map_err(|_| {
            format!(
                "{FILE_LINE_BASELINE}:{}: `{limit}` is not a line count",
                number + 1
            )
        })?;
        if baseline.insert(path.trim().to_owned(), limit).is_some() {
            return Err(format!(
                "{FILE_LINE_BASELINE}:{}: duplicate entry for {path}",
                number + 1
            ));
        }
    }
    Ok(baseline)
}

fn collect_source_files(dir: &Path, out: &mut Vec<String>) -> Result<(), String> {
    let entries =
        std::fs::read_dir(dir).map_err(|error| format!("reading {}: {error}", dir.display()))?;
    for entry in entries {
        let entry = entry.map_err(|error| format!("reading {}: {error}", dir.display()))?;
        let path = entry.path();
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if path.is_dir() {
            if !SKIPPED_DIRS.contains(&name.as_ref()) {
                collect_source_files(&path, out)?;
            }
            continue;
        }
        let extension = path.extension().and_then(|ext| ext.to_str()).unwrap_or("");
        if SOURCE_EXTENSIONS.contains(&extension) {
            let relative = path
                .strip_prefix(".")
                .unwrap_or(&path)
                .to_string_lossy()
                .replace('\\', "/");
            out.push(relative);
        }
    }
    Ok(())
}

fn file_length_problems(
    files: &[(String, usize)],
    baseline: &BTreeMap<String, usize>,
) -> Vec<String> {
    let mut problems = Vec::new();
    let mut seen = BTreeSet::new();
    for (path, lines) in files {
        seen.insert(path.as_str());
        if *lines > FILE_LINE_LIMIT {
            match baseline.get(path) {
                Some(allowance) if *lines <= *allowance => {}
                Some(allowance) => problems.push(format!(
                    "{path}: {lines} lines, over the legacy allowance of {allowance}; split it or bring it back under the allowance"
                )),
                None => problems.push(format!(
                    "{path}: {lines} lines, over the {FILE_LINE_LIMIT}-line limit"
                )),
            }
        } else if baseline.contains_key(path) {
            problems.push(format!(
                "{path}: baseline entry is stale ({lines} lines is within the {FILE_LINE_LIMIT}-line limit); remove it from {FILE_LINE_BASELINE}"
            ));
        }
    }
    for path in baseline.keys() {
        if !seen.contains(path.as_str()) {
            problems.push(format!(
                "{path}: baseline entry names a missing source file; remove it from {FILE_LINE_BASELINE}"
            ));
        }
    }
    problems
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::{FILE_LINE_LIMIT, file_length_problems};

    fn files(entries: &[(&str, usize)]) -> Vec<(String, usize)> {
        entries
            .iter()
            .map(|(path, lines)| ((*path).to_owned(), *lines))
            .collect()
    }

    fn baseline(entries: &[(&str, usize)]) -> BTreeMap<String, usize> {
        entries
            .iter()
            .map(|(path, lines)| ((*path).to_owned(), *lines))
            .collect()
    }

    #[test]
    fn new_files_over_the_limit_fail_while_frozen_files_pass() {
        let problems = file_length_problems(
            &files(&[
                ("new.rs", FILE_LINE_LIMIT + 1),
                ("legacy.rs", 700),
                ("small.rs", 500),
            ]),
            &baseline(&[("legacy.rs", 700)]),
        );
        assert_eq!(problems.len(), 1);
        assert!(problems[0].contains("new.rs"));
    }

    #[test]
    fn growing_a_legacy_file_or_keeping_a_stale_entry_fails() {
        let problems = file_length_problems(
            &files(&[("legacy.rs", 701), ("shrunk.rs", 500)]),
            &baseline(&[("legacy.rs", 700), ("shrunk.rs", 600)]),
        );
        assert_eq!(problems.len(), 2);
        assert!(problems.iter().any(|problem| problem.contains("legacy.rs")));
        assert!(problems.iter().any(|problem| problem.contains("stale")));
    }

    #[test]
    fn a_baseline_entry_for_a_deleted_file_fails() {
        let problems =
            file_length_problems(&files(&[("small.rs", 10)]), &baseline(&[("gone.rs", 600)]));
        assert_eq!(problems.len(), 1);
        assert!(problems[0].contains("gone.rs"));
    }
}
