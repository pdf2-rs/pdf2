//! Execution for the wave 25 document-assembly commands: importing selected
//! pages or a whole document, merging inputs and extracting selected pages.

use std::path::Path;

use pdf2::{Document, DocumentBuilder, MutableDocument};

use crate::args::{Failure, Run};
use crate::args_wave25::{ImportPages, Wave25Command};
use crate::authoring_edit::save_and_write;
use crate::commands::{at, display, open, path_text};
use crate::json;

/// Run one parsed wave 25 command.
pub(crate) fn run(command: &Wave25Command) -> Result<(), Failure> {
    match command {
        Wave25Command::ImportPages(spec) => import_pages(spec),
        Wave25Command::ImportDocument {
            run,
            source,
            source_password,
            out,
        } => import_document(run, source, source_password, out),
        Wave25Command::Merge {
            out,
            sources,
            password,
            json,
        } => merge(out, sources, password, *json),
        Wave25Command::ExtractPages { run, pages, out } => extract_pages(run, pages, out),
    }
}

fn load_source(path: &Path, password: &[u8]) -> Result<Document, Failure> {
    let bytes = std::fs::read(path)
        .map_err(|error| Failure::input(format!("{}: {error}", path.display())))?;
    Document::open_with_password(bytes, password)
        .map_err(|error| Failure::input(format!("{}: {error}", path.display())))
}

fn write_new(path: &Path, bytes: &[u8]) -> Result<(), Failure> {
    std::fs::write(path, bytes)
        .map_err(|error| Failure::input(format!("{}: {error}", path_text(path))))
}

fn indices(pages: &[usize]) -> Vec<usize> {
    pages.iter().map(|page| page - 1).collect()
}

fn ids_json(ids: &[pdf2::ObjectId]) -> String {
    let entries: Vec<String> = ids
        .iter()
        .map(|id| json::string(&format!("{} {}", id.number, id.generation)))
        .collect();
    format!("[{}]", entries.join(","))
}

fn pages_json(pages: &[usize]) -> String {
    let entries: Vec<String> = pages.iter().map(usize::to_string).collect();
    format!("[{}]", entries.join(","))
}

fn import_pages(spec: &ImportPages) -> Result<(), Failure> {
    let source = load_source(&spec.source, &spec.source_password)?;
    let mut edit = MutableDocument::new(open(&spec.run)?);
    let ids = edit
        .import_pages(&source, &indices(&spec.pages))
        .map_err(|error| at(&spec.run, error))?;
    let page_count = edit.page_count().map_err(|error| at(&spec.run, error))?;
    save_and_write(&edit, &spec.run, &spec.out)?;
    if spec.run.json {
        println!(
            "{{\"file\":{},\"from\":{},\"out\":{},\"pages\":{},\"imported\":{},\"pageCount\":{}}}",
            json::string(&display(&spec.run)),
            json::string(&spec.source.display().to_string()),
            json::string(&path_text(&spec.out)),
            pages_json(&spec.pages),
            ids_json(&ids),
            page_count,
        );
    } else {
        println!(
            "wrote {}: imported {} page(s) from {} ({} pages)",
            path_text(&spec.out),
            ids.len(),
            spec.source.display(),
            page_count
        );
    }
    Ok(())
}

fn import_document(
    run: &Run,
    source: &Path,
    source_password: &[u8],
    out: &Path,
) -> Result<(), Failure> {
    let document = load_source(source, source_password)?;
    let mut edit = MutableDocument::new(open(run)?);
    let ids = edit
        .merge_document(&document)
        .map_err(|error| at(run, error))?;
    let page_count = edit.page_count().map_err(|error| at(run, error))?;
    save_and_write(&edit, run, out)?;
    if run.json {
        println!(
            "{{\"file\":{},\"from\":{},\"out\":{},\"imported\":{},\"pageCount\":{}}}",
            json::string(&display(run)),
            json::string(&source.display().to_string()),
            json::string(&path_text(out)),
            ids_json(&ids),
            page_count,
        );
    } else {
        println!(
            "wrote {}: appended {} page(s) from {} ({} pages)",
            path_text(out),
            ids.len(),
            source.display(),
            page_count
        );
    }
    Ok(())
}

fn merge(
    out: &Path,
    sources: &[std::path::PathBuf],
    password: &[u8],
    machine: bool,
) -> Result<(), Failure> {
    let mut documents = Vec::with_capacity(sources.len());
    for source in sources {
        documents.push(load_source(source, password)?);
    }
    let refs: Vec<&Document> = documents.iter().collect();
    let builder = DocumentBuilder::merge_documents(&refs)
        .map_err(|error| Failure::input(format!("{}: {error}", path_text(out))))?;
    let page_count = builder.page_count();
    let bytes = builder
        .save()
        .map_err(|error| Failure::input(format!("{}: {error}", path_text(out))))?;
    write_new(out, &bytes)?;
    if machine {
        let files: Vec<String> = sources
            .iter()
            .map(|source| json::string(&source.display().to_string()))
            .collect();
        println!(
            "{{\"out\":{},\"files\":[{}],\"pageCount\":{}}}",
            json::string(&path_text(out)),
            files.join(","),
            page_count,
        );
    } else {
        println!(
            "wrote {}: merged {} page(s) from {} file(s)",
            path_text(out),
            page_count,
            sources.len()
        );
    }
    Ok(())
}

fn extract_pages(run: &Run, pages: &[usize], out: &Path) -> Result<(), Failure> {
    let document = open(run)?;
    let builder = DocumentBuilder::extract_pages(&document, &indices(pages))
        .map_err(|error| at(run, error))?;
    let page_count = builder.page_count();
    let bytes = builder.save().map_err(|error| at(run, error))?;
    write_new(out, &bytes)?;
    if run.json {
        println!(
            "{{\"file\":{},\"out\":{},\"pages\":{},\"pageCount\":{}}}",
            json::string(&display(run)),
            json::string(&path_text(out)),
            pages_json(pages),
            page_count,
        );
    } else {
        println!(
            "wrote {}: extracted {} page(s) from {}",
            path_text(out),
            page_count,
            display(run)
        );
    }
    Ok(())
}
