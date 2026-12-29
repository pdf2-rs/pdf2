//! Execution for the `watermark-annotations` command.

use std::io::Write as _;

use crate::args::Failure;
use crate::args_watermark::WatermarkAnnotations;
use crate::commands::{at, display, open};
use crate::json;

fn object_text(id: pdf2::ObjectId) -> String {
    format!("{} {}", id.number, id.generation)
}

/// `watermark-annotations`: list a page's `/Watermark` annotations.
pub fn watermark_annotations(spec: &WatermarkAnnotations) -> Result<(), Failure> {
    let document = open(&spec.run)?;
    let items = document
        .watermark_annotations(spec.page - 1)
        .map_err(|error| at(&spec.run, error))?;
    if spec.run.json {
        let mut out = json::buffer_stdout();
        let _ = write!(
            out,
            "{{\"file\":{},\"page\":{},\"watermarks\":[",
            json::string(&display(&spec.run)),
            spec.page
        );
        for (index, item) in items.iter().enumerate() {
            if index > 0 {
                let _ = out.write_all(b",");
            }
            let _ = write!(out, "{{\"object\":");
            if let Some(id) = item.id {
                json::write_string(&mut out, &object_text(id));
            } else {
                let _ = out.write_all(b"null");
            }
            let _ = write!(out, ",\"rect\":[");
            for (position, value) in [item.rect.x0, item.rect.y0, item.rect.x1, item.rect.y1]
                .iter()
                .enumerate()
            {
                if position > 0 {
                    let _ = out.write_all(b", ");
                }
                json::write_number(&mut out, Some(*value));
            }
            let _ = write!(out, "],\"matrix\":[");
            for (position, value) in item.matrix.iter().enumerate() {
                if position > 0 {
                    let _ = out.write_all(b", ");
                }
                json::write_number(&mut out, Some(*value));
            }
            let _ = write!(out, "],\"horizontal\":");
            json::write_number(&mut out, Some(item.horizontal));
            let _ = write!(out, ",\"vertical\":");
            json::write_number(&mut out, Some(item.vertical));
            let _ = write!(out, ",\"hasAppearance\":{}}}", item.has_appearance);
        }
        let _ = writeln!(out, "]}}");
    } else if items.is_empty() {
        println!("page {}: no Watermark annotations", spec.page);
    } else {
        for item in &items {
            let object = item.id.map_or_else(|| "-".to_owned(), object_text);
            println!(
                "page {}: Watermark {object} rect [{}, {}, {}, {}] matrix [{}, {}, {}, {}, {}, {}] H {} V {} appearance {}",
                spec.page,
                item.rect.x0,
                item.rect.y0,
                item.rect.x1,
                item.rect.y1,
                item.matrix[0],
                item.matrix[1],
                item.matrix[2],
                item.matrix[3],
                item.matrix[4],
                item.matrix[5],
                item.horizontal,
                item.vertical,
                if item.has_appearance { "yes" } else { "no" },
            );
        }
    }
    Ok(())
}
