//! Execution for the wave 19 authoring and page-organisation commands.

use std::path::Path;

use pdf2::{MutableDocument, ObjectId};

use crate::args::{Failure, Run};
use crate::args_wave19::{AddFileAttachment, AddStamp, Wave19Command};
use crate::authoring_edit::save_and_write;
use crate::commands::{at, display, open, path_text};
use crate::json;
use crate::term;

/// Run one parsed wave 19 command.
pub fn run(command: &Wave19Command) -> Result<(), Failure> {
    match command {
        Wave19Command::AddFileAttachment(spec) => add_file_attachment(spec),
        Wave19Command::AttachmentAnnotations { run, page } => attachment_annotations(run, *page),
        Wave19Command::AddStamp(spec) => add_stamp(spec),
        Wave19Command::RenameFormField {
            run,
            field,
            new_name,
            out,
        } => rename_form_field(run, field, new_name, out),
        Wave19Command::SetNamedDestination { run, entry, out } => {
            set_named_destination(run, entry, out)
        }
        Wave19Command::RemoveNamedDestination { run, name, out } => {
            remove_named_destination(run, name, out)
        }
        Wave19Command::InsertPage {
            run,
            page,
            content,
            out,
        } => insert_page(run, *page, content.as_deref(), out),
        Wave19Command::DuplicatePage { run, page, out } => duplicate_page(run, *page, out),
        Wave19Command::MovePage { run, from, to, out } => move_page(run, *from, *to, out),
    }
}

fn object_text(id: ObjectId) -> String {
    format!("{} {}", id.number, id.generation)
}

fn rect_json(rect: pdf2::Rect) -> String {
    format!(
        "[{},{},{},{}]",
        json::number(Some(rect.x0)),
        json::number(Some(rect.y0)),
        json::number(Some(rect.x1)),
        json::number(Some(rect.y1))
    )
}

fn add_file_attachment(spec: &AddFileAttachment) -> Result<(), Failure> {
    let data = std::fs::read(&spec.data)
        .map_err(|error| Failure::input(format!("{}: {error}", spec.data.display())))?;
    let rect = pdf2::Rect::new(spec.rect[0], spec.rect[1], spec.rect[2], spec.rect[3]);
    let mut edit = MutableDocument::new(open(&spec.run)?);
    let id = edit
        .add_file_attachment_annotation(
            spec.page - 1,
            rect,
            &spec.name,
            &data,
            spec.description.as_deref(),
            spec.color,
        )
        .map_err(|error| at(&spec.run, error))?;
    save_and_write(&edit, &spec.run, &spec.out)?;
    if spec.run.json {
        println!(
            "{{\"file\":{},\"out\":{},\"page\":{},\"object\":{},\"name\":{},\"bytes\":{}}}",
            json::string(&display(&spec.run)),
            json::string(&path_text(&spec.out)),
            spec.page,
            json::string(&object_text(id)),
            json::string(&spec.name),
            data.len(),
        );
    } else {
        println!(
            "wrote {}: added FileAttachment annotation {} on page {} ({} bytes)",
            path_text(&spec.out),
            object_text(id),
            spec.page,
            data.len()
        );
    }
    Ok(())
}

fn attachment_annotations(run: &Run, page: usize) -> Result<(), Failure> {
    let document = open(run)?;
    let items = document
        .file_attachment_annotations(page - 1)
        .map_err(|error| at(run, error))?;
    if run.json {
        let mut out = String::from("[");
        for (index, item) in items.iter().enumerate() {
            if index > 0 {
                out.push(',');
            }
            out.push_str(&format!(
                "{{\"annotation\":{},\"icon\":{},\"filename\":{},\"contents\":{},\"rect\":{},\"bytes\":{}}}",
                item.annotation_index,
                item.icon.as_deref().map_or_else(|| "null".to_owned(), json::string),
                item.filename
                    .as_deref()
                    .map_or_else(|| "null".to_owned(), json::string),
                item.contents
                    .as_deref()
                    .map_or_else(|| "null".to_owned(), json::string),
                rect_json(item.rect),
                item.data.len(),
            ));
        }
        out.push(']');
        println!(
            "{{\"file\":{},\"page\":{},\"annotations\":{out}}}",
            json::string(&display(run)),
            page
        );
    } else if items.is_empty() {
        println!("page {page}: no FileAttachment annotations");
    } else {
        for item in &items {
            println!(
                "annotation {}: {} ({} bytes) style {}",
                item.annotation_index,
                term::safe(item.filename.as_deref().unwrap_or("<unnamed>")),
                item.data.len(),
                term::safe(item.icon.as_deref().unwrap_or("-")),
            );
        }
    }
    Ok(())
}

fn add_stamp(spec: &AddStamp) -> Result<(), Failure> {
    let rect = pdf2::Rect::new(spec.rect[0], spec.rect[1], spec.rect[2], spec.rect[3]);
    let mut edit = MutableDocument::new(open(&spec.run)?);
    let id = edit
        .add_stamp_annotation(
            spec.page - 1,
            rect,
            &spec.name,
            spec.contents.as_deref(),
            spec.color,
        )
        .map_err(|error| at(&spec.run, error))?;
    save_and_write(&edit, &spec.run, &spec.out)?;
    if spec.run.json {
        println!(
            "{{\"file\":{},\"out\":{},\"page\":{},\"object\":{},\"name\":{}}}",
            json::string(&display(&spec.run)),
            json::string(&path_text(&spec.out)),
            spec.page,
            json::string(&object_text(id)),
            json::string(&spec.name),
        );
    } else {
        println!(
            "wrote {}: added Stamp annotation {} on page {}",
            path_text(&spec.out),
            object_text(id),
            spec.page
        );
    }
    Ok(())
}

fn rename_form_field(run: &Run, field: &str, new_name: &str, out: &Path) -> Result<(), Failure> {
    let mut edit = MutableDocument::new(open(run)?);
    let qualified = edit
        .rename_form_field(field, new_name)
        .map_err(|error| at(run, error))?;
    save_and_write(&edit, run, out)?;
    if run.json {
        println!(
            "{{\"file\":{},\"out\":{},\"field\":{}}}",
            json::string(&display(run)),
            json::string(&path_text(out)),
            json::string(&qualified),
        );
    } else {
        println!(
            "wrote {}: renamed `{field}` to `{qualified}`",
            path_text(out)
        );
    }
    Ok(())
}

fn set_named_destination(
    run: &Run,
    entry: &pdf2::NamedDestinationEntry,
    out: &Path,
) -> Result<(), Failure> {
    let mut edit = MutableDocument::new(open(run)?);
    edit.set_named_destination(entry)
        .map_err(|error| at(run, error))?;
    save_and_write(&edit, run, out)?;
    if run.json {
        println!(
            "{{\"file\":{},\"out\":{},\"name\":{},\"page\":{}}}",
            json::string(&display(run)),
            json::string(&path_text(out)),
            json::string(&entry.name),
            entry.destination.page + 1,
        );
    } else {
        println!(
            "wrote {}: named destination `{}` on page {}",
            path_text(out),
            entry.name,
            entry.destination.page + 1
        );
    }
    Ok(())
}

fn remove_named_destination(run: &Run, name: &str, out: &Path) -> Result<(), Failure> {
    let mut edit = MutableDocument::new(open(run)?);
    edit.remove_named_destination(name)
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
        println!(
            "wrote {}: removed named destination `{name}`",
            path_text(out)
        );
    }
    Ok(())
}

fn insert_page(run: &Run, page: usize, content: Option<&str>, out: &Path) -> Result<(), Failure> {
    let content = content.unwrap_or("");
    let mut edit = MutableDocument::new(open(run)?);
    let id = edit
        .insert_page(page - 1, content.as_bytes().to_vec())
        .map_err(|error| at(run, error))?;
    let pages = edit.page_count().map_err(|error| at(run, error))?;
    save_and_write(&edit, run, out)?;
    if run.json {
        println!(
            "{{\"file\":{},\"out\":{},\"page\":{},\"object\":{},\"pages\":{}}}",
            json::string(&display(run)),
            json::string(&path_text(out)),
            page,
            json::string(&object_text(id)),
            pages,
        );
    } else {
        println!(
            "wrote {}: inserted page at {} as object {} ({} pages)",
            path_text(out),
            page,
            object_text(id),
            pages
        );
    }
    Ok(())
}

fn duplicate_page(run: &Run, page: usize, out: &Path) -> Result<(), Failure> {
    let mut edit = MutableDocument::new(open(run)?);
    let id = edit
        .duplicate_page(page - 1)
        .map_err(|error| at(run, error))?;
    let pages = edit.page_count().map_err(|error| at(run, error))?;
    save_and_write(&edit, run, out)?;
    if run.json {
        println!(
            "{{\"file\":{},\"out\":{},\"page\":{},\"object\":{},\"pages\":{}}}",
            json::string(&display(run)),
            json::string(&path_text(out)),
            page,
            json::string(&object_text(id)),
            pages,
        );
    } else {
        println!(
            "wrote {}: duplicated page {} as object {} ({} pages)",
            path_text(out),
            page,
            object_text(id),
            pages
        );
    }
    Ok(())
}

fn move_page(run: &Run, from: usize, to: usize, out: &Path) -> Result<(), Failure> {
    let mut edit = MutableDocument::new(open(run)?);
    edit.move_page(from - 1, to - 1)
        .map_err(|error| at(run, error))?;
    let pages = edit.page_count().map_err(|error| at(run, error))?;
    save_and_write(&edit, run, out)?;
    if run.json {
        println!(
            "{{\"file\":{},\"out\":{},\"from\":{},\"to\":{},\"pages\":{}}}",
            json::string(&display(run)),
            json::string(&path_text(out)),
            from,
            to,
            pages,
        );
    } else {
        println!(
            "wrote {}: moved page {} to position {} ({} pages)",
            path_text(out),
            from,
            to,
            pages
        );
    }
    Ok(())
}
