//! Grouped read-only inspection commands: `images` and `fonts`.

use pdf2::{Dictionary, Document, Object, ObjectId};

use crate::args::{Command, Failure, Run, Selection, options};
use crate::commands::at;
use crate::{inspect_fonts, inspect_images};

/// Largest `/XObject` or `/Font` resource dictionary this command walks.
pub(crate) const MAX_RESOURCE_ENTRIES: usize = 4096;
/// Longest indirect-reference chain followed for one resource or attribute.
const MAX_INDIRECT_DEPTH: usize = 16;

/// A parsed grouped inspection command.
#[derive(Debug, Clone, PartialEq)]
pub enum InspectCommand {
    /// `images`: image XObjects and inline images used by selected pages.
    Images {
        /// Shared run options.
        run: Run,
        /// Selected page or every page.
        selection: Selection,
    },
    /// `fonts`: font resources used by selected pages.
    Fonts {
        /// Shared run options.
        run: Run,
        /// Selected page or every page.
        selection: Selection,
    },
}

/// Whether `name` is one of the grouped inspection commands.
pub fn is_command(name: &str) -> bool {
    matches!(name, "images" | "fonts")
}

/// Parse a grouped inspection command line.
pub fn parse(name: &str, args: &[String]) -> Result<Command, Failure> {
    let (run, selection) = options(args, true, false)?;
    let selection = selection.unwrap_or(Selection::Page(1));
    match name {
        "images" => Ok(Command::Inspect(InspectCommand::Images { run, selection })),
        "fonts" => Ok(Command::Inspect(InspectCommand::Fonts { run, selection })),
        _ => Err(Failure::usage(format!("unknown command `{name}`"))),
    }
}

/// Run a parsed inspection command.
pub fn run(command: &InspectCommand) -> Result<(), Failure> {
    match command {
        InspectCommand::Images { run, selection } => inspect_images::run(run, *selection),
        InspectCommand::Fonts { run, selection } => inspect_fonts::run(run, *selection),
    }
}

/// The selected pages, numbered from 1, refusing a page past the last one.
pub(crate) fn selected_pages(
    document: &Document,
    run: &Run,
    selection: Selection,
) -> Result<Vec<usize>, Failure> {
    let count = document.page_count().map_err(|error| at(run, error))?;
    match selection {
        Selection::All => Ok((1..=count).collect()),
        Selection::Page(page) => {
            if page > count {
                return Err(Failure::input(format!(
                    "{}: page {page} does not exist (the document has {count})",
                    crate::commands::display(run)
                )));
            }
            Ok(vec![page])
        }
    }
}

/// Follow indirect references to their final value, refusing cycles and deep
/// chains instead of looping or recursing without bound.
pub(crate) fn resolve(
    document: &Document,
    run: &Run,
    value: &Object,
    what: &str,
) -> Result<Object, Failure> {
    let mut current = value.clone();
    let mut seen: Vec<ObjectId> = Vec::new();
    loop {
        let Object::Reference(id) = current else {
            return Ok(current);
        };
        if seen.contains(&id) {
            return Err(Failure::input(format!(
                "{}: cyclic indirect reference in {what}",
                crate::commands::display(run)
            )));
        }
        if seen.len() >= MAX_INDIRECT_DEPTH {
            return Err(Failure::input(format!(
                "{}: indirect reference chain deeper than {MAX_INDIRECT_DEPTH} in {what}",
                crate::commands::display(run)
            )));
        }
        seen.push(id);
        current = document.get_object(id).map_err(|error| at(run, error))?;
    }
}

/// Resolve a `/Resources` sub-dictionary such as `/XObject` or `/Font`.
pub(crate) fn resolve_subdict(
    document: &Document,
    run: &Run,
    resources: Option<&Dictionary>,
    key: &[u8],
    page: usize,
) -> Result<Option<Dictionary>, Failure> {
    let Some(resources) = resources else {
        return Ok(None);
    };
    let Some(value) = resources.get(key) else {
        return Ok(None);
    };
    let what = format!("page {page} /Resources /{}", name_text(key));
    match resolve(document, run, value, &what)? {
        Object::Null => Ok(None),
        Object::Dictionary(dict) => Ok(Some(dict)),
        _ => Err(Failure::input(format!(
            "{}: {what} is not a dictionary",
            crate::commands::display(run)
        ))),
    }
}

/// Refuse a resource dictionary with an unreasonable number of entries.
pub(crate) fn check_entries(
    run: &Run,
    page: usize,
    what: &str,
    count: usize,
) -> Result<(), Failure> {
    if count > MAX_RESOURCE_ENTRIES {
        return Err(Failure::input(format!(
            "{}: page {page} {what} has {count} entries (limit {MAX_RESOURCE_ENTRIES})",
            crate::commands::display(run)
        )));
    }
    Ok(())
}

/// PDF names as text; valid UTF-8 passes through, other bytes are replaced.
pub(crate) fn name_text(name: &[u8]) -> String {
    String::from_utf8_lossy(name).into_owned()
}

/// An object id formatted as `n g`, matching the other CLI commands.
pub(crate) fn object_label(id: ObjectId) -> String {
    format!("{} {}", id.number, id.generation)
}

/// A name entry at `key`, resolved, or `None` when absent/null/not a name.
pub(crate) fn dict_name(
    document: &Document,
    run: &Run,
    dict: &Dictionary,
    key: &[u8],
    what: &str,
) -> Result<Option<String>, Failure> {
    let Some(value) = dict.get(key) else {
        return Ok(None);
    };
    match resolve(document, run, value, what)? {
        Object::Name(name) => Ok(Some(name_text(&name))),
        _ => Ok(None),
    }
}

/// An integer entry at `key`, resolved, or `None` when absent/not an integer.
pub(crate) fn dict_int(
    document: &Document,
    run: &Run,
    dict: &Dictionary,
    key: &[u8],
    what: &str,
) -> Result<Option<i64>, Failure> {
    let Some(value) = dict.get(key) else {
        return Ok(None);
    };
    Ok(match resolve(document, run, value, what)? {
        Object::Integer(value) => Some(value),
        _ => None,
    })
}

/// A boolean entry at `key`, resolved, or `None` when absent/not a boolean.
pub(crate) fn dict_bool(
    document: &Document,
    run: &Run,
    dict: &Dictionary,
    key: &[u8],
    what: &str,
) -> Result<Option<bool>, Failure> {
    let Some(value) = dict.get(key) else {
        return Ok(None);
    };
    Ok(match resolve(document, run, value, what)? {
        Object::Boolean(value) => Some(value),
        _ => None,
    })
}

/// Write an optional integer as a JSON number or `null`.
pub(crate) fn write_int(out: &mut impl std::io::Write, value: Option<i64>) {
    let _ = match value {
        Some(value) => write!(out, "{value}"),
        None => out.write_all(b"null"),
    };
}

/// Write an optional unsigned count as a JSON number or `null`.
pub(crate) fn write_count(out: &mut impl std::io::Write, value: Option<u64>) {
    let _ = match value {
        Some(value) => write!(out, "{value}"),
        None => out.write_all(b"null"),
    };
}

/// Optional integer for human output.
pub(crate) fn int_text(value: Option<i64>) -> String {
    value
        .map(|value| value.to_string())
        .unwrap_or_else(|| "none".to_owned())
}

/// Optional count for human output.
pub(crate) fn count_text(value: Option<u64>) -> String {
    value
        .map(|value| value.to_string())
        .unwrap_or_else(|| "none".to_owned())
}

/// `yes` or `no` for human output.
pub(crate) fn yes_no(value: bool) -> &'static str {
    if value { "yes" } else { "no" }
}
