//! Execution for the wave 18 authoring commands: path annotations,
//! cross-document page import and catalog version authoring.

use pdf2::{Document, MutableDocument};

use crate::args::{Failure, Run};
use crate::args_wave18::{AddPathAnnotation, ImportPage, PathKind, Wave18Command};
use crate::authoring_edit::save_and_write;
use crate::commands::{at, display, open, path_text};
use crate::json;

/// Run one parsed wave 18 command.
pub fn run(command: &Wave18Command) -> Result<(), Failure> {
    match command {
        Wave18Command::AddPathAnnotation(spec) => add_path_annotation(spec),
        Wave18Command::ImportPage(spec) => import_page(spec),
        Wave18Command::SetCatalogVersion { run, version, out } => {
            set_catalog_version(run, version.as_deref(), out)
        }
    }
}

/// `add-path-annotation`: add an Ink, Polygon or Polyline annotation.
pub fn add_path_annotation(spec: &AddPathAnnotation) -> Result<(), Failure> {
    let page_index = spec.page - 1;
    let mut edit = MutableDocument::new(open(&spec.run)?);
    let id = match spec.kind {
        PathKind::Ink => edit.add_ink_annotation(page_index, &spec.paths, spec.color, spec.width),
        PathKind::Polygon => edit.add_polygon_annotation(
            page_index,
            &spec.paths[0],
            Some(spec.color),
            spec.interior_color,
            spec.width,
        ),
        PathKind::Polyline => {
            edit.add_polyline_annotation(page_index, &spec.paths[0], spec.color, spec.width)
        }
    }
    .map_err(|error| at(&spec.run, error))?;
    save_and_write(&edit, &spec.run, &spec.out)?;
    let subtype = spec.kind.subtype();
    if spec.run.json {
        println!(
            "{{\"file\":{},\"out\":{},\"page\":{},\"object\":{},\"subtype\":{}}}",
            json::string(&display(&spec.run)),
            json::string(&path_text(&spec.out)),
            spec.page,
            json::string(&object_text(id)),
            json::string(subtype),
        );
    } else {
        println!(
            "wrote {}: added {subtype} annotation {} on page {}",
            path_text(&spec.out),
            object_text(id),
            spec.page
        );
    }
    Ok(())
}

/// `import-page`: append a copy of a page from another PDF.
pub fn import_page(spec: &ImportPage) -> Result<(), Failure> {
    let source_bytes = std::fs::read(&spec.source)
        .map_err(|error| Failure::input(format!("{}: {error}", spec.source.display())))?;
    let source = Document::open_with_password(source_bytes, &spec.source_password)
        .map_err(|error| Failure::input(format!("{}: {error}", spec.source.display())))?;
    let mut edit = MutableDocument::new(open(&spec.run)?);
    let id = match spec.position {
        Some(position) => edit
            .import_page_at(position - 1, &source, spec.page - 1)
            .map_err(|error| at(&spec.run, error))?,
        None => edit
            .import_page(&source, spec.page - 1)
            .map_err(|error| at(&spec.run, error))?,
    };
    let pages = edit.page_count().map_err(|error| at(&spec.run, error))?;
    save_and_write(&edit, &spec.run, &spec.out)?;
    if spec.run.json {
        println!(
            "{{\"file\":{},\"from\":{},\"out\":{},\"page\":{},\"object\":{},\"pages\":{}}}",
            json::string(&display(&spec.run)),
            json::string(&spec.source.display().to_string()),
            json::string(&path_text(&spec.out)),
            spec.page,
            json::string(&object_text(id)),
            pages,
        );
    } else {
        println!(
            "wrote {}: imported page {} as object {} ({} pages)",
            path_text(&spec.out),
            spec.page,
            object_text(id),
            pages
        );
    }
    Ok(())
}

/// `set-catalog-version` / `clear-catalog-version`: write or remove `/Version`.
pub fn set_catalog_version(
    run: &Run,
    version: Option<&str>,
    out: &std::path::Path,
) -> Result<(), Failure> {
    let mut edit = MutableDocument::new(open(run)?);
    edit.set_catalog_version(version)
        .map_err(|error| at(run, error))?;
    save_and_write(&edit, run, out)?;
    if run.json {
        println!(
            "{{\"file\":{},\"out\":{},\"version\":{}}}",
            json::string(&display(run)),
            json::string(&path_text(out)),
            version.map_or_else(|| "null".to_owned(), json::string),
        );
    } else if let Some(version) = version {
        println!("wrote {}: catalog version set to {version}", path_text(out));
    } else {
        println!("wrote {}: catalog version cleared", path_text(out));
    }
    Ok(())
}

fn object_text(id: pdf2::ObjectId) -> String {
    format!("{} {}", id.number, id.generation)
}
