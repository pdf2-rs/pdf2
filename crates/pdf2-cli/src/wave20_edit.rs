//! Execution for the wave 20 authoring commands.

use std::path::Path;

use pdf2::{MutableDocument, Object, PdfDate};

use crate::args::{Failure, Run};
use crate::args_wave20::Wave20Command;
use crate::authoring_edit::save_and_write;
use crate::commands::{at, display, open, option_json, path_text};
use crate::json;
use crate::term;

/// Run one parsed wave 20 command.
pub fn run(command: &Wave20Command) -> Result<(), Failure> {
    match command {
        Wave20Command::ResetFormField { run, field, out } => reset_form_field(run, field, out),
        Wave20Command::ResetForm { run, out } => reset_form(run, out),
        Wave20Command::DocumentPieces { run } => document_pieces(run),
        Wave20Command::SetDocumentPiece {
            run,
            application,
            last_modified,
            private,
            out,
        } => set_document_piece(
            run,
            application,
            last_modified.as_deref(),
            private.as_deref(),
            out,
        ),
        Wave20Command::ClearDocumentPiece {
            run,
            application,
            out,
        } => clear_document_piece(run, application, out),
        Wave20Command::RenameAttachment {
            run,
            name,
            new_name,
            out,
        } => rename_attachment(run, name, new_name, out),
        Wave20Command::UpdateAttachment {
            run,
            name,
            payload,
            description,
            relationship,
            out,
        } => update_attachment(
            run,
            name,
            payload,
            description.as_deref(),
            relationship.as_deref(),
            out,
        ),
        Wave20Command::RemoveAttachment { run, name, out } => remove_attachment(run, name, out),
        Wave20Command::RemovePageAttachment {
            run,
            page,
            name,
            out,
        } => remove_page_attachment(run, *page, name, out),
        Wave20Command::RemoveAnnotationAttachment {
            run,
            page,
            annotation,
            name,
            out,
        } => remove_annotation_attachment(run, *page, *annotation, name, out),
    }
}

fn reset_form_field(run: &Run, field: &str, out: &Path) -> Result<(), Failure> {
    let mut edit = MutableDocument::new(open(run)?);
    edit.reset_form_field(field)
        .map_err(|error| at(run, error))?;
    save_and_write(&edit, run, out)?;
    if run.json {
        println!(
            "{{\"file\":{},\"out\":{},\"field\":{}}}",
            json::string(&display(run)),
            json::string(&path_text(out)),
            json::string(field),
        );
    } else {
        println!("wrote {}: reset field `{field}`", path_text(out));
    }
    Ok(())
}

fn reset_form(run: &Run, out: &Path) -> Result<(), Failure> {
    let mut edit = MutableDocument::new(open(run)?);
    edit.reset_form().map_err(|error| at(run, error))?;
    save_and_write(&edit, run, out)?;
    if run.json {
        println!(
            "{{\"file\":{},\"out\":{},\"fields\":{}}}",
            json::string(&display(run)),
            json::string(&path_text(out)),
            edit.base()
                .form_field_count()
                .map_err(|error| at(run, error))?,
        );
    } else {
        println!("wrote {}: reset form fields", path_text(out));
    }
    Ok(())
}

fn document_pieces(run: &Run) -> Result<(), Failure> {
    let document = open(run)?;
    let pieces = document
        .document_piece_info()
        .map_err(|error| at(run, error))?;
    if run.json {
        let items: Vec<String> = pieces
            .iter()
            .map(|piece| {
                format!(
                    "{{\"application\":{},\"lastModified\":{},\"privateType\":{}}}",
                    json::string(&piece.application),
                    option_json(piece.last_modified.as_ref().map(PdfDate::format).as_deref()),
                    option_json(piece.private_type.as_deref()),
                )
            })
            .collect();
        println!(
            "{{\"file\":{},\"pieces\":[{}]}}",
            json::string(&display(run)),
            items.join(",")
        );
    } else if pieces.is_empty() {
        println!("none");
    } else {
        for piece in pieces {
            println!(
                "{}: last modified {}, private {}",
                term::safe(&piece.application),
                piece
                    .last_modified
                    .as_ref()
                    .map_or_else(|| "none".to_owned(), PdfDate::format),
                term::safe(piece.private_type.as_deref().unwrap_or("none")),
            );
        }
    }
    Ok(())
}

fn set_document_piece(
    run: &Run,
    application: &str,
    last_modified: Option<&str>,
    private: Option<&str>,
    out: &Path,
) -> Result<(), Failure> {
    let date = match last_modified {
        Some(text) => Some(PdfDate::parse(text).map_err(|error| at(run, error))?),
        None => None,
    };
    let private = private.map(|text| {
        let mut string = pdf2::PdfString::literal(Vec::new());
        string.set_text_value(text);
        Object::String(string)
    });
    let mut edit = MutableDocument::new(open(run)?);
    edit.set_document_piece(application, date.as_ref(), private)
        .map_err(|error| at(run, error))?;
    save_and_write(&edit, run, out)?;
    if run.json {
        println!(
            "{{\"file\":{},\"out\":{},\"application\":{}}}",
            json::string(&display(run)),
            json::string(&path_text(out)),
            json::string(application),
        );
    } else {
        println!(
            "wrote {}: set document piece `{application}`",
            path_text(out)
        );
    }
    Ok(())
}

fn clear_document_piece(run: &Run, application: &str, out: &Path) -> Result<(), Failure> {
    let mut edit = MutableDocument::new(open(run)?);
    edit.clear_document_piece(application)
        .map_err(|error| at(run, error))?;
    save_and_write(&edit, run, out)?;
    if run.json {
        println!(
            "{{\"file\":{},\"out\":{},\"application\":{}}}",
            json::string(&display(run)),
            json::string(&path_text(out)),
            json::string(application),
        );
    } else {
        println!(
            "wrote {}: cleared document piece `{application}`",
            path_text(out)
        );
    }
    Ok(())
}

fn rename_attachment(run: &Run, name: &str, new_name: &str, out: &Path) -> Result<(), Failure> {
    let mut edit = MutableDocument::new(open(run)?);
    edit.rename_attachment(name, new_name)
        .map_err(|error| at(run, error))?;
    save_and_write(&edit, run, out)?;
    if run.json {
        println!(
            "{{\"file\":{},\"out\":{},\"name\":{},\"newName\":{}}}",
            json::string(&display(run)),
            json::string(&path_text(out)),
            json::string(name),
            json::string(new_name),
        );
    } else {
        println!(
            "wrote {}: renamed attachment `{name}` to `{new_name}`",
            path_text(out)
        );
    }
    Ok(())
}

fn update_attachment(
    run: &Run,
    name: &str,
    payload: &Path,
    description: Option<&str>,
    relationship: Option<&str>,
    out: &Path,
) -> Result<(), Failure> {
    let data = std::fs::read(payload)
        .map_err(|error| Failure::input(format!("{}: {error}", path_text(payload))))?;
    let mut edit = MutableDocument::new(open(run)?);
    edit.update_attachment(name, &data, description, relationship)
        .map_err(|error| at(run, error))?;
    save_and_write(&edit, run, out)?;
    if run.json {
        println!(
            "{{\"file\":{},\"out\":{},\"name\":{},\"description\":{},\"relationship\":{},\"bytes\":{}}}",
            json::string(&display(run)),
            json::string(&path_text(out)),
            json::string(name),
            option_json(description),
            option_json(relationship),
            data.len(),
        );
    } else {
        println!(
            "wrote {}: updated attachment `{name}` ({} bytes)",
            path_text(out),
            data.len()
        );
    }
    Ok(())
}

fn remove_attachment(run: &Run, name: &str, out: &Path) -> Result<(), Failure> {
    let mut edit = MutableDocument::new(open(run)?);
    edit.remove_attachment(name)
        .map_err(|error| at(run, error))?;
    save_and_write(&edit, run, out)?;
    if run.json {
        println!(
            "{{\"file\":{},\"out\":{},\"name\":{}}}",
            json::string(&display(run)),
            json::string(&path_text(out)),
            json::string(name),
        );
    } else {
        println!("wrote {}: removed attachment `{name}`", path_text(out));
    }
    Ok(())
}

fn remove_page_attachment(run: &Run, page: usize, name: &str, out: &Path) -> Result<(), Failure> {
    let mut edit = MutableDocument::new(open(run)?);
    edit.remove_page_attachment(page - 1, name)
        .map_err(|error| at(run, error))?;
    save_and_write(&edit, run, out)?;
    if run.json {
        println!(
            "{{\"file\":{},\"out\":{},\"page\":{},\"name\":{}}}",
            json::string(&display(run)),
            json::string(&path_text(out)),
            page,
            json::string(name),
        );
    } else {
        println!(
            "wrote {}: removed page {page} attachment `{name}`",
            path_text(out)
        );
    }
    Ok(())
}

fn remove_annotation_attachment(
    run: &Run,
    page: usize,
    annotation: usize,
    name: &str,
    out: &Path,
) -> Result<(), Failure> {
    let mut edit = MutableDocument::new(open(run)?);
    edit.remove_annotation_attachment(page - 1, annotation - 1, name)
        .map_err(|error| at(run, error))?;
    save_and_write(&edit, run, out)?;
    if run.json {
        println!(
            "{{\"file\":{},\"out\":{},\"page\":{},\"annotation\":{},\"name\":{}}}",
            json::string(&display(run)),
            json::string(&path_text(out)),
            page,
            annotation,
            json::string(name),
        );
    } else {
        println!(
            "wrote {}: removed page {page} annotation {annotation} attachment `{name}`",
            path_text(out)
        );
    }
    Ok(())
}
