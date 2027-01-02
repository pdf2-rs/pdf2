//! `fonts`: font resources used by selected pages.

use std::io::Write as _;
use std::path::Path;

use pdf2::PageFont;

use crate::args::{Failure, Run, Selection};
use crate::commands::{at, display, open, path_text};
use crate::inspect::{
    count_text, int_text, object_label, selected_pages, write_count, write_int, yes_no,
};
use crate::json;
use crate::term;

/// Run `fonts` for the selected pages, or extract one font's embedded program.
pub fn run(
    run: &Run,
    selection: Selection,
    extract: Option<&str>,
    out: Option<&Path>,
) -> Result<(), Failure> {
    let document = open(run)?;
    if let Some(name) = extract {
        return extract_program(run, &document, selection, name, out);
    }
    let pages = selected_pages(&document, run, selection)?;
    let mut rows = Vec::with_capacity(pages.len());
    for page_number in pages {
        let fonts = document
            .page_fonts(page_number - 1)
            .map_err(|error| at(run, error))?;
        rows.push((page_number, fonts));
    }
    if run.json {
        write_json(run, &rows);
    } else {
        write_text(&rows);
    }
    Ok(())
}

fn extract_program(
    run: &Run,
    document: &pdf2::Document,
    selection: Selection,
    name: &str,
    out: Option<&Path>,
) -> Result<(), Failure> {
    let Selection::Page(page) = selection else {
        return Err(Failure::usage("`--extract` needs one page"));
    };
    selected_pages(document, run, Selection::Page(page))?;
    let Some(data) = document
        .page_font_program(page - 1, name)
        .map_err(|error| at(run, error))?
    else {
        return Err(Failure::input(format!(
            "{}: no embedded font program for /{name} on page {page}",
            display(run)
        )));
    };
    if let Some(path) = out {
        std::fs::write(path, &data).map_err(|error| {
            Failure::input(format!("{}: {}: {error}", display(run), path_text(path)))
        })?;
        if run.json {
            println!(
                "{{\"file\":{},\"page\":{page},\"name\":{},\"bytes\":{},\"out\":{}}}",
                json::string(&display(run)),
                json::string(name),
                data.len(),
                json::string(&path_text(path)),
            );
        } else {
            println!("wrote {} ({} bytes)", path_text(path), data.len());
        }
        return Ok(());
    }
    if run.json {
        println!(
            "{{\"file\":{},\"page\":{page},\"name\":{},\"bytes\":{},\"data\":{}}}",
            json::string(&display(run)),
            json::string(name),
            data.len(),
            json::string(&String::from_utf8_lossy(&data)),
        );
    } else {
        use std::io::Write;
        std::io::stdout()
            .write_all(&data)
            .map_err(|error| Failure::input(error.to_string()))?;
    }
    Ok(())
}

fn widths_text(widths: Option<u64>, first: Option<i64>, last: Option<i64>) -> String {
    match (widths, first, last) {
        (Some(count), Some(first), Some(last)) => format!("{first}..{last} ({count})"),
        (Some(count), _, _) => count.to_string(),
        (None, _, _) => "none".to_owned(),
    }
}

fn write_json(run: &Run, rows: &[(usize, Vec<PageFont>)]) {
    let mut out = json::buffer_stdout();
    let _ = write!(
        out,
        "{{\"file\":{},\"pages\":[",
        json::string(&display(run))
    );
    for (row_index, (page, fonts)) in rows.iter().enumerate() {
        if row_index > 0 {
            let _ = write!(out, ",");
        }
        let _ = write!(out, "{{\"page\":{page},\"fonts\":[");
        for (index, font) in fonts.iter().enumerate() {
            if index > 0 {
                let _ = write!(out, ",");
            }
            let _ = write!(out, "{{\"name\":");
            json::write_string(&mut out, &font.name);
            let _ = write!(out, ",\"object\":");
            match font.object {
                Some(id) => json::write_string(&mut out, &object_label(id)),
                None => {
                    let _ = write!(out, "null");
                }
            }
            let _ = write!(out, ",\"subtype\":");
            json::write_string_option(&mut out, font.subtype.as_deref());
            let _ = write!(out, ",\"baseFont\":");
            json::write_string_option(&mut out, font.base_font.as_deref());
            let _ = write!(out, ",\"encoding\":");
            json::write_string_option(&mut out, font.encoding.as_deref());
            let _ = write!(out, ",\"embedded\":");
            json::write_string_option(&mut out, font.embedded.as_deref());
            let _ = write!(out, ",\"toUnicode\":{},\"widths\":", font.to_unicode);
            write_count(&mut out, font.widths);
            let _ = write!(out, ",\"defaultWidth\":");
            write_int(&mut out, font.default_width);
            let _ = write!(out, ",\"firstChar\":");
            write_int(&mut out, font.first_char);
            let _ = write!(out, ",\"lastChar\":");
            write_int(&mut out, font.last_char);
            let _ = write!(out, ",\"descendants\":[");
            for (child_index, descendant) in font.descendants.iter().enumerate() {
                if child_index > 0 {
                    let _ = write!(out, ",");
                }
                let _ = write!(out, "{{\"object\":");
                match descendant.object {
                    Some(id) => json::write_string(&mut out, &object_label(id)),
                    None => {
                        let _ = write!(out, "null");
                    }
                }
                let _ = write!(out, ",\"subtype\":");
                json::write_string_option(&mut out, descendant.subtype.as_deref());
                let _ = write!(out, ",\"baseFont\":");
                json::write_string_option(&mut out, descendant.base_font.as_deref());
                let _ = write!(out, ",\"embedded\":");
                json::write_string_option(&mut out, descendant.embedded.as_deref());
                let _ = write!(out, ",\"widths\":");
                write_count(&mut out, descendant.widths);
                let _ = write!(out, ",\"defaultWidth\":");
                write_int(&mut out, descendant.default_width);
                let _ = write!(out, "}}");
            }
            let _ = write!(out, "]}}");
        }
        let _ = write!(out, "]}}");
    }
    let _ = writeln!(out, "]}}");
}

fn write_text(rows: &[(usize, Vec<PageFont>)]) {
    let mut out = json::buffer_stdout();
    for (page, fonts) in rows {
        for font in fonts {
            let object = font.object.map_or_else(|| "-".to_owned(), object_label);
            let subtype = font.subtype.as_deref().unwrap_or("unknown");
            let base = font.base_font.as_deref().unwrap_or("none");
            let encoding = font.encoding.as_deref().unwrap_or("none");
            let embedded = font.embedded.as_deref().unwrap_or("none");
            let widths = widths_text(font.widths, font.first_char, font.last_char);
            let default = int_text(font.default_width);
            let to_unicode = yes_no(font.to_unicode);
            let _ = writeln!(
                out,
                "page {page}: /{} {object} {subtype} base {base} encoding {encoding} embedded {embedded} toUnicode {to_unicode} widths {widths} defaultWidth {default}",
                term::safe(&font.name),
            );
            for descendant in &font.descendants {
                let object = descendant
                    .object
                    .map_or_else(|| "-".to_owned(), object_label);
                let subtype = descendant.subtype.as_deref().unwrap_or("unknown");
                let base = descendant.base_font.as_deref().unwrap_or("none");
                let embedded = descendant.embedded.as_deref().unwrap_or("none");
                let widths = count_text(descendant.widths);
                let default = int_text(descendant.default_width);
                let _ = writeln!(
                    out,
                    "  descendant {object} {} base {} embedded {} widths {} defaultWidth {}",
                    term::safe(subtype),
                    term::safe(base),
                    term::safe(embedded),
                    widths,
                    default,
                );
            }
        }
    }
}
