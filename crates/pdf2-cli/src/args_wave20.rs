//! Command-line parsers for the wave 20 authoring commands: form reset,
//! document-level `/PieceInfo`, embedded-file renaming and the attachment
//! lifecycle commands.

use std::path::PathBuf;

use crate::args::{Command, Failure, Run, value};

/// A parsed wave 20 command.
#[derive(Debug, Clone, PartialEq)]
pub enum Wave20Command {
    /// Reset one form field to its `/DV` default.
    ResetFormField {
        /// Shared run options.
        run: Run,
        /// Fully-qualified field name.
        field: String,
        /// Where to write the updated document.
        out: PathBuf,
    },
    /// Reset every form field to its `/DV` default.
    ResetForm {
        /// Shared run options.
        run: Run,
        /// Where to write the updated document.
        out: PathBuf,
    },
    /// List the catalog's `/PieceInfo` entries.
    DocumentPieces {
        /// Shared run options.
        run: Run,
    },
    /// Set one catalog `/PieceInfo` application entry.
    SetDocumentPiece {
        /// Shared run options.
        run: Run,
        /// Application name key.
        application: String,
        /// Optional `/LastModified` PDF date string.
        last_modified: Option<String>,
        /// Optional `/Private` string.
        private: Option<String>,
        /// Where to write the updated document.
        out: PathBuf,
    },
    /// Remove one catalog `/PieceInfo` application entry.
    ClearDocumentPiece {
        /// Shared run options.
        run: Run,
        /// Application name key.
        application: String,
        /// Where to write the updated document.
        out: PathBuf,
    },
    /// Rename an embedded file in `/Names /EmbeddedFiles`.
    RenameAttachment {
        /// Shared run options.
        run: Run,
        /// Existing attachment name.
        name: String,
        /// New attachment name.
        new_name: String,
        /// Where to write the updated document.
        out: PathBuf,
    },
    /// Replace an embedded file's bytes and metadata in place.
    UpdateAttachment {
        /// Shared run options.
        run: Run,
        /// Attachment name to update.
        name: String,
        /// File whose bytes replace the payload.
        payload: PathBuf,
        /// Optional `/Desc` text; absent clears it.
        description: Option<String>,
        /// Optional `/AFRelationship` name; absent clears it.
        relationship: Option<String>,
        /// Where to write the updated document.
        out: PathBuf,
    },
    /// Remove an embedded file and its catalog/page `/AF` associations.
    RemoveAttachment {
        /// Shared run options.
        run: Run,
        /// Attachment name to remove.
        name: String,
        /// Where to write the updated document.
        out: PathBuf,
    },
    /// Remove one page's `/AF` association for an embedded file.
    RemovePageAttachment {
        /// Shared run options.
        run: Run,
        /// Page whose `/AF` array is edited, numbered from 1.
        page: usize,
        /// Attachment name to detach from the page.
        name: String,
        /// Where to write the updated document.
        out: PathBuf,
    },
    /// Remove one annotation's `/AF` association for an embedded file.
    RemoveAnnotationAttachment {
        /// Shared run options.
        run: Run,
        /// Page holding the annotation, numbered from 1.
        page: usize,
        /// Annotation whose `/AF` array is edited, numbered from 1.
        annotation: usize,
        /// Attachment name to detach from the annotation.
        name: String,
        /// Where to write the updated document.
        out: PathBuf,
    },
}

const COMMANDS: [&str; 10] = [
    "reset-form-field",
    "reset-form",
    "document-pieces",
    "set-document-piece",
    "clear-document-piece",
    "rename-attachment",
    "update-attachment",
    "remove-attachment",
    "remove-page-attachment",
    "remove-annotation-attachment",
];

/// Whether `name` is a wave 20 command.
pub fn is_command(name: &str) -> bool {
    COMMANDS.contains(&name)
}

/// Parse one wave 20 command.
pub fn parse(name: &str, args: &[String]) -> Result<Command, Failure> {
    let command = match name {
        "reset-form-field" => parse_reset_field(args)?,
        "reset-form" => parse_reset_form(args)?,
        "document-pieces" => parse_document_pieces(args)?,
        "set-document-piece" => parse_set_piece(args)?,
        "clear-document-piece" => parse_clear_piece(args)?,
        "rename-attachment" => parse_rename_attachment(args)?,
        "update-attachment" => parse_update_attachment(args)?,
        "remove-attachment" => parse_remove_attachment(args)?,
        "remove-page-attachment" => parse_remove_page_attachment(args)?,
        "remove-annotation-attachment" => parse_remove_annotation_attachment(args)?,
        _ => return Err(Failure::usage(format!("unknown command `{name}`"))),
    };
    Ok(Command::Wave20(command))
}

type ParsedArgs = (Vec<String>, Vec<(String, String)>);

fn take_positionals(
    args: &[String],
    run: &mut Run,
    allowed: &[&str],
) -> Result<ParsedArgs, Failure> {
    let mut positionals = Vec::new();
    let mut options = Vec::new();
    let mut index = 0;
    while index < args.len() {
        let arg = args[index].as_str();
        match arg {
            "--password" | "-p" => {
                run.password = value(args, index)?.as_bytes().to_vec();
                index += 2;
            }
            "--json" => {
                run.json = true;
                index += 1;
            }
            option if option.starts_with('-') => {
                if !allowed.contains(&option) {
                    return Err(Failure::usage(format!("unknown option `{option}`")));
                }
                let value = value(args, index)?.to_owned();
                options.push((option.to_owned(), value));
                index += 2;
            }
            other => {
                positionals.push(other.to_owned());
                index += 1;
            }
        }
    }
    Ok((positionals, options))
}

fn option<'a>(options: &'a [(String, String)], key: &str) -> Option<&'a str> {
    options
        .iter()
        .find(|(name, _)| name == key)
        .map(|(_, value)| value.as_str())
}

fn require_out(options: &[(String, String)], command: &str) -> Result<PathBuf, Failure> {
    option(options, "--out")
        .map(PathBuf::from)
        .ok_or_else(|| Failure::usage(format!("`{command}` needs `--out <path>`")))
}

fn parse_reset_field(args: &[String]) -> Result<Wave20Command, Failure> {
    let mut run = Run::default();
    let (positionals, options) = take_positionals(args, &mut run, &["--out"])?;
    let [file, field] = positionals.as_slice() else {
        return Err(Failure::usage("`reset-form-field` needs <file> <field>"));
    };
    run.file = PathBuf::from(file);
    Ok(Wave20Command::ResetFormField {
        run,
        field: field.clone(),
        out: require_out(&options, "reset-form-field")?,
    })
}

fn parse_reset_form(args: &[String]) -> Result<Wave20Command, Failure> {
    let mut run = Run::default();
    let (positionals, options) = take_positionals(args, &mut run, &["--out"])?;
    let [file] = positionals.as_slice() else {
        return Err(Failure::usage("`reset-form` needs <file>"));
    };
    run.file = PathBuf::from(file);
    Ok(Wave20Command::ResetForm {
        run,
        out: require_out(&options, "reset-form")?,
    })
}

fn parse_document_pieces(args: &[String]) -> Result<Wave20Command, Failure> {
    let mut run = Run::default();
    let (positionals, _) = take_positionals(args, &mut run, &[])?;
    let [file] = positionals.as_slice() else {
        return Err(Failure::usage("`document-pieces` needs <file>"));
    };
    run.file = PathBuf::from(file);
    Ok(Wave20Command::DocumentPieces { run })
}

fn parse_set_piece(args: &[String]) -> Result<Wave20Command, Failure> {
    let mut run = Run::default();
    let (positionals, options) =
        take_positionals(args, &mut run, &["--out", "--last-modified", "--private"])?;
    let [file, application] = positionals.as_slice() else {
        return Err(Failure::usage(
            "`set-document-piece` needs <file> <application>",
        ));
    };
    run.file = PathBuf::from(file);
    Ok(Wave20Command::SetDocumentPiece {
        run,
        application: application.clone(),
        last_modified: option(&options, "--last-modified").map(str::to_owned),
        private: option(&options, "--private").map(str::to_owned),
        out: require_out(&options, "set-document-piece")?,
    })
}

fn parse_clear_piece(args: &[String]) -> Result<Wave20Command, Failure> {
    let mut run = Run::default();
    let (positionals, options) = take_positionals(args, &mut run, &["--out"])?;
    let [file, application] = positionals.as_slice() else {
        return Err(Failure::usage(
            "`clear-document-piece` needs <file> <application>",
        ));
    };
    run.file = PathBuf::from(file);
    Ok(Wave20Command::ClearDocumentPiece {
        run,
        application: application.clone(),
        out: require_out(&options, "clear-document-piece")?,
    })
}

fn parse_rename_attachment(args: &[String]) -> Result<Wave20Command, Failure> {
    let mut run = Run::default();
    let (positionals, options) = take_positionals(args, &mut run, &["--out"])?;
    let [file, name, new_name] = positionals.as_slice() else {
        return Err(Failure::usage(
            "`rename-attachment` needs <file> <name> <new-name>",
        ));
    };
    run.file = PathBuf::from(file);
    Ok(Wave20Command::RenameAttachment {
        run,
        name: name.clone(),
        new_name: new_name.clone(),
        out: require_out(&options, "rename-attachment")?,
    })
}

fn parse_update_attachment(args: &[String]) -> Result<Wave20Command, Failure> {
    let mut run = Run::default();
    let (positionals, options) = take_positionals(
        args,
        &mut run,
        &["--out", "--description", "--relationship"],
    )?;
    let [file, name, payload] = positionals.as_slice() else {
        return Err(Failure::usage(
            "`update-attachment` needs <file> <name> <payload>",
        ));
    };
    run.file = PathBuf::from(file);
    Ok(Wave20Command::UpdateAttachment {
        run,
        name: name.clone(),
        payload: PathBuf::from(payload),
        description: option(&options, "--description").map(str::to_owned),
        relationship: option(&options, "--relationship").map(str::to_owned),
        out: require_out(&options, "update-attachment")?,
    })
}

fn parse_remove_attachment(args: &[String]) -> Result<Wave20Command, Failure> {
    let mut run = Run::default();
    let (positionals, options) = take_positionals(args, &mut run, &["--out"])?;
    let [file, name] = positionals.as_slice() else {
        return Err(Failure::usage("`remove-attachment` needs <file> <name>"));
    };
    run.file = PathBuf::from(file);
    Ok(Wave20Command::RemoveAttachment {
        run,
        name: name.clone(),
        out: require_out(&options, "remove-attachment")?,
    })
}

fn parse_remove_page_attachment(args: &[String]) -> Result<Wave20Command, Failure> {
    let mut run = Run::default();
    let (positionals, options) = take_positionals(args, &mut run, &["--out", "--page", "--name"])?;
    let [file] = positionals.as_slice() else {
        return Err(Failure::usage("`remove-page-attachment` needs <file>"));
    };
    run.file = PathBuf::from(file);
    let page = option(&options, "--page")
        .ok_or_else(|| Failure::usage("`remove-page-attachment` needs `--page <n>`"))?;
    let page: usize = page
        .parse()
        .map_err(|_| Failure::usage(format!("`--page` needs a page number, got `{page}`")))?;
    if page == 0 {
        return Err(Failure::usage("`--page` counts from 1"));
    }
    let name = option(&options, "--name")
        .ok_or_else(|| Failure::usage("`remove-page-attachment` needs `--name <name>`"))?;
    Ok(Wave20Command::RemovePageAttachment {
        run,
        page,
        name: name.to_owned(),
        out: require_out(&options, "remove-page-attachment")?,
    })
}

fn parse_remove_annotation_attachment(args: &[String]) -> Result<Wave20Command, Failure> {
    let mut run = Run::default();
    let (positionals, options) = take_positionals(
        args,
        &mut run,
        &["--out", "--page", "--annotation", "--name"],
    )?;
    let [file] = positionals.as_slice() else {
        return Err(Failure::usage(
            "`remove-annotation-attachment` needs <file>",
        ));
    };
    run.file = PathBuf::from(file);
    let page = option(&options, "--page")
        .ok_or_else(|| Failure::usage("`remove-annotation-attachment` needs `--page <n>`"))?;
    let page: usize = page
        .parse()
        .map_err(|_| Failure::usage(format!("`--page` needs a page number, got `{page}`")))?;
    if page == 0 {
        return Err(Failure::usage("`--page` counts from 1"));
    }
    let annotation = option(&options, "--annotation")
        .ok_or_else(|| Failure::usage("`remove-annotation-attachment` needs `--annotation <n>`"))?;
    let annotation: usize = annotation.parse().map_err(|_| {
        Failure::usage(format!("`--annotation` needs a number, got `{annotation}`"))
    })?;
    if annotation == 0 {
        return Err(Failure::usage("`--annotation` counts from 1"));
    }
    let name = option(&options, "--name")
        .ok_or_else(|| Failure::usage("`remove-annotation-attachment` needs `--name <name>`"))?;
    Ok(Wave20Command::RemoveAnnotationAttachment {
        run,
        page,
        annotation,
        name: name.to_owned(),
        out: require_out(&options, "remove-annotation-attachment")?,
    })
}
