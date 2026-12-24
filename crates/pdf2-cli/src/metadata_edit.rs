//! `set-metadata-fields`: merge structured XMP fields and save incrementally.

use std::path::Path;

use crate::args::{Failure, Run};
use crate::commands::{at, display, open, option_json, path_text};
use crate::json;

/// Merge `changes` onto the document's current XMP fields and write an
/// incremental copy to `out`. Omitted fields are preserved; supplied fields
/// replace the existing value, and the packet's PDF/A identification is
/// carried over by the library writer.
pub fn set_metadata_fields(
    run: &Run,
    changes: &pdf2::MetadataFields,
    extra_changes: &pdf2::MetadataExtras,
    out: &Path,
) -> Result<(), Failure> {
    let document = open(run)?;
    let mut fields = document
        .metadata_fields()
        .map_err(|error| at(run, error))?
        .unwrap_or_default();
    let mut extras = document
        .metadata_extras()
        .map_err(|error| at(run, error))?
        .unwrap_or_default();
    if changes.title.is_some() {
        fields.title.clone_from(&changes.title);
    }
    if changes.creator.is_some() {
        fields.creator.clone_from(&changes.creator);
    }
    if changes.description.is_some() {
        fields.description.clone_from(&changes.description);
    }
    if changes.producer.is_some() {
        fields.producer.clone_from(&changes.producer);
    }
    if changes.creation_date.is_some() {
        fields.creation_date.clone_from(&changes.creation_date);
    }
    if changes.modification_date.is_some() {
        fields
            .modification_date
            .clone_from(&changes.modification_date);
    }
    if !extra_changes.keywords.is_empty() {
        extras.keywords.clone_from(&extra_changes.keywords);
    }
    if extra_changes.language.is_some() {
        extras.language.clone_from(&extra_changes.language);
    }
    let mut edit = pdf2::MutableDocument::new(document);
    edit.set_metadata_with_extras(&fields, &extras)
        .map_err(|error| at(run, error))?;
    let saved = edit.save_incremental().map_err(|error| at(run, error))?;
    std::fs::write(out, saved).map_err(|error| {
        Failure::input(format!("{}: {}: {error}", display(run), path_text(out)))
    })?;
    if run.json {
        println!(
            "{{\"file\":{},\"out\":{},\"fields\":{{\"title\":{},\"creator\":{},\"description\":{},\"producer\":{},\"creationDate\":{},\"modificationDate\":{},\"keywords\":[{}],\"language\":{}}}}}",
            json::string(&display(run)),
            json::string(&path_text(out)),
            option_json(fields.title.as_deref()),
            option_json(fields.creator.as_deref()),
            option_json(fields.description.as_deref()),
            option_json(fields.producer.as_deref()),
            option_json(fields.creation_date.as_deref()),
            option_json(fields.modification_date.as_deref()),
            extras
                .keywords
                .iter()
                .map(|keyword| json::string(keyword))
                .collect::<Vec<_>>()
                .join(","),
            option_json(extras.language.as_deref()),
        );
    } else {
        println!("wrote {}: updated XMP metadata", path_text(out));
    }
    Ok(())
}
