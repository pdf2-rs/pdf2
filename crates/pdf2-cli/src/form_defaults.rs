//! `forms --defaults` output for `/AcroForm /DR` default resources.

use std::io::Write as _;

use pdf2::Document;

use crate::args::{Failure, Run};
use crate::commands::{at, display};
use crate::json;
use crate::term;

fn optional_json(out: &mut impl std::io::Write, value: Option<&str>) {
    match value {
        Some(value) => json::write_string(out, value),
        None => {
            let _ = write!(out, "null");
        }
    }
}

pub(crate) fn forms_defaults(run: &Run, document: &Document) -> Result<(), Failure> {
    let resources = document
        .form_default_resources()
        .map_err(|error| at(run, error))?;
    if run.json {
        let mut out = json::buffer_stdout();
        let _ = write!(
            out,
            "{{\"file\":{},\"fonts\":[",
            json::string(&display(run))
        );
        for (index, font) in resources.fonts.iter().enumerate() {
            if index > 0 {
                let _ = write!(out, ",");
            }
            let _ = write!(out, "{{\"alias\":");
            json::write_string(&mut out, &font.alias);
            let _ = write!(out, ",\"objectId\":");
            match font.object_id {
                Some(id) => {
                    json::write_string(&mut out, &format!("{} {}", id.number, id.generation))
                }
                None => {
                    let _ = write!(out, "null");
                }
            }
            let _ = write!(out, ",\"subtype\":");
            optional_json(&mut out, font.subtype.as_deref());
            let _ = write!(out, ",\"baseFont\":");
            optional_json(&mut out, font.base_font.as_deref());
            let _ = write!(out, ",\"encoding\":");
            optional_json(&mut out, font.encoding.as_deref());
            let _ = write!(out, "}}");
        }
        let _ = write!(out, "],\"colorSpaces\":[");
        for (index, name) in resources.color_spaces.iter().enumerate() {
            if index > 0 {
                let _ = write!(out, ",");
            }
            json::write_string(&mut out, name);
        }
        let _ = writeln!(out, "]}}");
    } else {
        let mut out = json::buffer_stdout();
        for font in &resources.fonts {
            let location = match font.object_id {
                Some(id) => format!(" at {} {}", id.number, id.generation),
                None => String::from(" direct"),
            };
            let _ = writeln!(
                out,
                "font: {}{} {} {} {}",
                term::safe(&font.alias),
                location,
                term::safe(font.subtype.as_deref().unwrap_or("-")),
                term::safe(font.base_font.as_deref().unwrap_or("-")),
                term::safe(font.encoding.as_deref().unwrap_or("-")),
            );
        }
        for name in &resources.color_spaces {
            let _ = writeln!(out, "colour space: {}", term::safe(name));
        }
    }
    Ok(())
}
