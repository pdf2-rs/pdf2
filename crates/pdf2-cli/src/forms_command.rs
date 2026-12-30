//! `forms`: AcroForm fields with values, flags, print settings and defaults.

use std::io::Write as _;

use crate::args::{Failure, Run};
use crate::commands::{at, display, open};
use crate::json;

/// `forms`: AcroForm fields with their current values and flags, the
/// document's `/AcroForm /DR` default resources with `--defaults`, or its
/// `/NeedAppearances` and `/SigFlags` settings with `--settings`.
pub fn forms(run: &Run, settings: bool, defaults: bool) -> Result<(), Failure> {
    let document = open(run)?;
    if defaults {
        return crate::form_defaults::forms_defaults(run, &document);
    }
    if settings {
        let need_appearances = document
            .form_need_appearances()
            .map_err(|error| at(run, error))?;
        let signature_flags = document
            .form_signature_flags()
            .map_err(|error| at(run, error))?;
        if run.json {
            println!(
                "{{\"file\":{},\"needAppearances\":{need_appearances},\"signatureFlags\":{signature_flags}}}",
                json::string(&display(run))
            );
        } else {
            println!("need appearances: {need_appearances}");
            println!("signature flags: {signature_flags}");
        }
        return Ok(());
    }
    let fields = pdf2::fields(&document).map_err(|error| at(run, error))?;
    if run.json {
        let top_indexes = document
            .form_choice_top_indexes()
            .map_err(|error| at(run, error))?;
        let mut out = json::buffer_stdout();
        let _ = write!(
            out,
            "{{\"file\":{},\"fields\":[",
            json::string(&display(run))
        );
        for (index, field) in fields.iter().enumerate() {
            if index > 0 {
                let _ = write!(out, ",");
            }
            let _ = write!(out, "{{\"name\":");
            json::write_string(&mut out, &field.name);
            let _ = write!(out, ",\"kind\":");
            json::write_string(&mut out, field.kind.as_name());
            let _ = write!(out, ",\"value\":");
            if let Some(value) = field.value.as_ref() {
                json::write_string(&mut out, value.as_text());
            } else {
                let _ = write!(out, "null");
            }
            let _ = write!(out, ",\"default\":");
            if let Some(value) = field.default.as_ref() {
                json::write_string(&mut out, value.as_text());
            } else {
                let _ = write!(out, "null");
            }
            let _ = write!(out, ",\"flags\":{},\"topIndex\":", field.flags);
            let _ = match top_indexes[index] {
                Some(top_index) => write!(out, "{top_index}"),
                None => write!(out, "null"),
            };
            let _ = write!(out, "}}");
        }
        let _ = writeln!(out, "]}}");
    } else {
        let mut out = json::buffer_stdout();
        for field in &fields {
            let value = field
                .value
                .as_ref()
                .map(|value| value.as_text())
                .unwrap_or("-");
            let _ = writeln!(
                out,
                "{}: {} value {} flags {}",
                field.name,
                field.kind.as_name(),
                value,
                field.flags
            );
        }
    }
    Ok(())
}
