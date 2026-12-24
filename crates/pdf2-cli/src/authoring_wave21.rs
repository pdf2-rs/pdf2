//! Execution for the wave 21 signature field and attachment parameter
//! authoring commands.

use std::path::Path;

use pdf2::MutableDocument;

use crate::args::{Failure, Run};
use crate::args_wave21::Wave21Command;
use crate::authoring_command::AuthoringCommand;
use crate::authoring_edit::{load_json, save_and_write};
use crate::authoring_wave21_json as shapes;
use crate::commands::{at, display, open, path_text};
use crate::json;

/// Run a wave 21 authoring command, or `None` when `command` is another
/// grouped command handled elsewhere.
pub(crate) fn run(command: &AuthoringCommand) -> Option<Result<(), Failure>> {
    let AuthoringCommand::Wave21(command) = command else {
        return None;
    };
    let result = match command {
        Wave21Command::AddSignatureField {
            run,
            page,
            spec,
            out,
        } => add_signature(run, *page, spec, out),
        Wave21Command::SetAttachmentParameters {
            run,
            name,
            spec,
            out,
        } => set_attachment_parameters(run, name, spec, out),
    };
    Some(result)
}

fn written(run: &Run, out: &Path, action: &str) -> Result<(), Failure> {
    if run.json {
        println!(
            "{{\"file\":{},\"out\":{}}}",
            json::string(&display(run)),
            json::string(&path_text(out)),
        );
    } else {
        println!("wrote {}: {action}", path_text(out));
    }
    Ok(())
}

fn add_signature(run: &Run, page: usize, spec_file: &Path, out: &Path) -> Result<(), Failure> {
    let (rect, spec) = load_json(spec_file, shapes::signature_field)?;
    let mut edit = MutableDocument::new(open(run)?);
    edit.add_signature_field(page, rect, &spec)
        .map_err(|error| at(run, error))?;
    save_and_write(&edit, run, out)?;
    written(run, out, "signature field added")
}

fn set_attachment_parameters(
    run: &Run,
    name: &str,
    spec_file: &Path,
    out: &Path,
) -> Result<(), Failure> {
    let parameters = load_json(spec_file, shapes::attachment_parameters)?;
    let mut edit = MutableDocument::new(open(run)?);
    edit.set_attachment_parameters(name, &parameters)
        .map_err(|error| at(run, error))?;
    save_and_write(&edit, run, out)?;
    written(run, out, "attachment parameters set")
}
