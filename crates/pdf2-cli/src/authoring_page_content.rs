//! Execution of the page content authoring commands: `replace-page-content`,
//! `append-page-content`, `prepend-page-content` and `clear-page-content`.

use std::path::Path;

use pdf2::MutableDocument;

use crate::args::{Failure, Run};
use crate::args_page_content::{PageContentAction, PageContentCommand};
use crate::authoring_edit::save_and_write;
use crate::commands::{at, display, open, path_text};
use crate::json;

/// Run one parsed page content command.
pub(crate) fn run(command: &PageContentCommand) -> Result<(), Failure> {
    let content = match command.action {
        PageContentAction::Clear => None,
        action => Some(load_content(command, action)?),
    };
    let mut edit = MutableDocument::new(open(&command.run)?);
    let index = command.page - 1;
    let written = match (command.action, content) {
        (PageContentAction::Replace, Some((bytes, len))) => {
            edit.replace_page_content(index, bytes)
                .map_err(|error| at(&command.run, error))?;
            Some(len)
        }
        (PageContentAction::Append, Some((bytes, len))) => {
            edit.append_page_content(index, bytes)
                .map_err(|error| at(&command.run, error))?;
            Some(len)
        }
        (PageContentAction::Prepend, Some((bytes, len))) => {
            edit.prepend_page_content(index, bytes)
                .map_err(|error| at(&command.run, error))?;
            Some(len)
        }
        (PageContentAction::Clear, None) => {
            edit.clear_page_content(index)
                .map_err(|error| at(&command.run, error))?;
            None
        }
        _ => {
            return Err(Failure::usage(format!(
                "`{}` needs `--content-file <path>`",
                command_name(command.action)
            )));
        }
    };
    save_and_write(&edit, &command.run, &command.out)?;
    report(
        &command.run,
        &command.out,
        command.page,
        command.action,
        written,
    )
}

fn load_content(
    command: &PageContentCommand,
    action: PageContentAction,
) -> Result<(Vec<u8>, usize), Failure> {
    let path = command.content_file.as_deref().ok_or_else(|| {
        Failure::usage(format!(
            "`{}` needs `--content-file <path>`",
            command_name(action)
        ))
    })?;
    let bytes = std::fs::read(path)
        .map_err(|error| Failure::input(format!("{}: {error}", path_text(path))))?;
    let len = bytes.len();
    Ok((bytes, len))
}

fn command_name(action: PageContentAction) -> &'static str {
    match action {
        PageContentAction::Replace => "replace-page-content",
        PageContentAction::Append => "append-page-content",
        PageContentAction::Prepend => "prepend-page-content",
        PageContentAction::Clear => "clear-page-content",
    }
}

fn report(
    run: &Run,
    out: &Path,
    page: usize,
    action: PageContentAction,
    bytes: Option<usize>,
) -> Result<(), Failure> {
    if run.json {
        match bytes {
            Some(bytes) => println!(
                "{{\"file\":{},\"out\":{},\"page\":{page},\"bytes\":{bytes}}}",
                json::string(&display(run)),
                json::string(&path_text(out)),
            ),
            None => println!(
                "{{\"file\":{},\"out\":{},\"page\":{page}}}",
                json::string(&display(run)),
                json::string(&path_text(out)),
            ),
        }
    } else {
        let action = match action {
            PageContentAction::Replace => "content replaced",
            PageContentAction::Append => "content appended",
            PageContentAction::Prepend => "content prepended",
            PageContentAction::Clear => "content cleared",
        };
        match bytes {
            Some(bytes) => println!(
                "wrote {}: page {page} {action} ({bytes} bytes)",
                path_text(out)
            ),
            None => println!("wrote {}: page {page} {action}", path_text(out)),
        }
    }
    Ok(())
}
