//! Grouped read-only inspection commands: `images` and `fonts`.

use pdf2::{Document, ObjectId};

use crate::args::{Command, Failure, Run, Selection, options};
use crate::commands::at;
use crate::{inspect_fonts, inspect_images};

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

/// An object id formatted as `n g`, matching the other CLI commands.
pub(crate) fn object_label(id: ObjectId) -> String {
    format!("{} {}", id.number, id.generation)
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
