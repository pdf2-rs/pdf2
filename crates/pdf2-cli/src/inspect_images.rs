//! `images`: image XObjects and inline images used by selected pages.

use std::io::Write as _;
use std::path::Path;

use pdf2::{ImageData, PageImage};

use crate::args::{Failure, Run, Selection};
use crate::commands::{at, display, open, path_text};
use crate::inspect::{int_text, object_label, selected_pages, write_int};
use crate::json;
use crate::term;

/// Run `images` for the selected pages, or extract one image with `--extract`.
pub fn run(
    run: &Run,
    selection: Selection,
    extract: Option<usize>,
    out: Option<&Path>,
) -> Result<(), Failure> {
    let document = open(run)?;
    let pages = selected_pages(&document, run, selection)?;
    if let Some(index) = extract {
        let page_number = pages[0];
        let images = document
            .page_images(page_number - 1)
            .map_err(|error| at(run, error))?;
        let Some(image) = images.get(index) else {
            return Err(Failure::input(format!(
                "{}: page {page_number} has no image {index} (the page has {})",
                display(run),
                images.len()
            )));
        };
        let data = document
            .page_image_data(page_number - 1, index)
            .map_err(|error| at(run, error))?;
        let path = out.expect("parser requires --out with --extract");
        std::fs::write(path, &data.bytes).map_err(|error| {
            Failure::input(format!("{}: {}: {error}", display(run), path_text(path)))
        })?;
        write_extracted(run, page_number, index, image, &data, path);
        return Ok(());
    }
    let mut rows = Vec::with_capacity(pages.len());
    for page_number in pages {
        let images = document
            .page_images(page_number - 1)
            .map_err(|error| at(run, error))?;
        rows.push((page_number, images));
    }
    if run.json {
        write_json(run, &rows);
    } else {
        write_text(&rows);
    }
    Ok(())
}

fn write_extracted(
    run: &Run,
    page: usize,
    index: usize,
    image: &PageImage,
    data: &ImageData,
    path: &Path,
) {
    let codec = data.codec.as_deref();
    if run.json {
        let mut out = json::buffer_stdout();
        let _ = write!(
            out,
            "{{\"file\":{},\"page\":{page},\"index\":{index},\"name\":",
            json::string(&display(run))
        );
        json::write_string_option(&mut out, image.name.as_deref());
        let _ = write!(
            out,
            ",\"inline\":{},\"bytes\":{},\"encoded\":{},\"codec\":",
            image.inline,
            data.bytes.len(),
            data.is_encoded()
        );
        json::write_string_option(&mut out, codec);
        let _ = writeln!(out, ",\"out\":{}}}", json::string(&path_text(path)));
    } else {
        let form = match codec {
            Some(codec) => format!("{codec} encoded"),
            None => "decoded".to_owned(),
        };
        println!(
            "wrote {} ({} bytes, {form})",
            path_text(path),
            data.bytes.len()
        );
    }
}

fn write_json(run: &Run, rows: &[(usize, Vec<PageImage>)]) {
    let mut out = json::buffer_stdout();
    let _ = write!(
        out,
        "{{\"file\":{},\"pages\":[",
        json::string(&display(run))
    );
    for (row_index, (page, images)) in rows.iter().enumerate() {
        if row_index > 0 {
            let _ = write!(out, ",");
        }
        let _ = write!(out, "{{\"page\":{page},\"images\":[");
        for (index, image) in images.iter().enumerate() {
            if index > 0 {
                let _ = write!(out, ",");
            }
            let _ = write!(out, "{{\"name\":");
            json::write_string_option(&mut out, image.name.as_deref());
            let _ = write!(out, ",\"object\":");
            match image.object {
                Some(id) => json::write_string(&mut out, &object_label(id)),
                None => {
                    let _ = write!(out, "null");
                }
            }
            let _ = write!(out, ",\"inline\":{},\"width\":", image.inline);
            write_int(&mut out, image.width);
            let _ = write!(out, ",\"height\":");
            write_int(&mut out, image.height);
            let _ = write!(out, ",\"bitsPerComponent\":");
            write_int(&mut out, image.bits_per_component);
            let _ = write!(out, ",\"colorSpace\":");
            json::write_string_option(&mut out, image.color_space.as_deref());
            let _ = write!(out, ",\"filters\":[");
            for (filter_index, filter) in image.filters.iter().enumerate() {
                if filter_index > 0 {
                    let _ = write!(out, ",");
                }
                json::write_string(&mut out, filter);
            }
            let _ = write!(out, "],\"mask\":");
            json::write_string_option(&mut out, image.mask.as_deref());
            let _ = write!(out, ",\"predictor\":");
            write_int(&mut out, image.predictor);
            let _ = write!(out, ",\"interpolate\":{}}}", image.interpolate);
        }
        let _ = write!(out, "]}}");
    }
    let _ = writeln!(out, "]}}");
}

fn write_text(rows: &[(usize, Vec<PageImage>)]) {
    let mut out = json::buffer_stdout();
    for (page, images) in rows {
        for image in images {
            let _ = write!(out, "page {page}: ");
            if image.inline {
                let _ = write!(out, "inline ");
            } else {
                if let Some(name) = &image.name {
                    let _ = write!(out, "/{} ", term::safe(name));
                }
                match image.object {
                    Some(id) => {
                        let _ = write!(out, "{} ", object_label(id));
                    }
                    None => {
                        let _ = write!(out, "- ");
                    }
                }
            }
            let filters = if image.filters.is_empty() {
                "none".to_owned()
            } else {
                image.filters.join(",")
            };
            let _ = writeln!(
                out,
                "{}x{} bpc {} color {} filters {} mask {} predictor {} interpolate {}",
                int_text(image.width),
                int_text(image.height),
                int_text(image.bits_per_component),
                term::safe(image.color_space.as_deref().unwrap_or("none")),
                term::safe(&filters),
                term::safe(image.mask.as_deref().unwrap_or("none")),
                int_text(image.predictor),
                crate::inspect::yes_no(image.interpolate),
            );
        }
    }
}
