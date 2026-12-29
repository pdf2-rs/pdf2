//! Command-line parsers for the metadata-writing commands.

use std::path::PathBuf;

use crate::args::{Command, Failure, Run, value};

/// `set-metadata` options: an XMP file and an output path.
pub(crate) fn parse_set_metadata(args: &[String]) -> Result<Command, Failure> {
    let mut run = Run::default();
    let mut file: Option<PathBuf> = None;
    let mut xmp: Option<PathBuf> = None;
    let mut out: Option<PathBuf> = None;
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--password" | "-p" => {
                run.password = value(args, index)?.as_bytes().to_vec();
                index += 2;
            }
            "--out" => {
                out = Some(PathBuf::from(value(args, index)?));
                index += 2;
            }
            option if option.starts_with('-') => {
                return Err(Failure::usage(format!("unknown option `{option}`")));
            }
            value => {
                if file.is_none() {
                    file = Some(PathBuf::from(value));
                } else if xmp.is_none() {
                    xmp = Some(PathBuf::from(value));
                } else {
                    return Err(Failure::usage("only one XMP file may be given"));
                }
                index += 1;
            }
        }
    }
    run.file = file.ok_or_else(|| Failure::usage("missing <file>"))?;
    let xmp = xmp.ok_or_else(|| Failure::usage("missing <xmp-file>"))?;
    let out = out.ok_or_else(|| Failure::usage("`set-metadata` needs `--out <path>`"))?;
    Ok(Command::SetMetadata { run, xmp, out })
}

/// `set-metadata-fields` options: structured XMP fields and an output path.
pub(crate) fn parse_set_metadata_fields(args: &[String]) -> Result<Command, Failure> {
    let mut run = Run::default();
    let mut fields = pdf2::MetadataFields::default();
    let mut extras = pdf2::MetadataExtras::default();
    let mut file: Option<PathBuf> = None;
    let mut out: Option<PathBuf> = None;
    let mut any_field = false;
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--password" | "-p" => {
                run.password = value(args, index)?.as_bytes().to_vec();
                index += 2;
            }
            "--json" => {
                run.json = true;
                index += 1;
            }
            "--out" => {
                out = Some(PathBuf::from(value(args, index)?));
                index += 2;
            }
            "--title" => {
                fields.title = Some(value(args, index)?.to_owned());
                any_field = true;
                index += 2;
            }
            "--creator" => {
                fields.creator = Some(value(args, index)?.to_owned());
                any_field = true;
                index += 2;
            }
            "--description" => {
                fields.description = Some(value(args, index)?.to_owned());
                any_field = true;
                index += 2;
            }
            "--producer" => {
                fields.producer = Some(value(args, index)?.to_owned());
                any_field = true;
                index += 2;
            }
            "--create-date" => {
                fields.creation_date = Some(value(args, index)?.to_owned());
                any_field = true;
                index += 2;
            }
            "--modify-date" => {
                fields.modification_date = Some(value(args, index)?.to_owned());
                any_field = true;
                index += 2;
            }
            "--keyword" => {
                extras.keywords.push(value(args, index)?.to_owned());
                any_field = true;
                index += 2;
            }
            "--language" => {
                extras.language = Some(value(args, index)?.to_owned());
                any_field = true;
                index += 2;
            }
            option if option.starts_with('-') => {
                return Err(Failure::usage(format!("unknown option `{option}`")));
            }
            value => {
                if file.is_some() {
                    return Err(Failure::usage("only one file may be given"));
                }
                file = Some(PathBuf::from(value));
                index += 1;
            }
        }
    }
    run.file = file.ok_or_else(|| Failure::usage("missing <file>"))?;
    if !any_field {
        return Err(Failure::usage(
            "`set-metadata-fields` needs at least one field option",
        ));
    }
    let out = out.ok_or_else(|| Failure::usage("`set-metadata-fields` needs `--out <path>`"))?;
    Ok(Command::SetMetadataFields {
        run,
        fields,
        extras,
        out,
    })
}

/// `set-info` options: trailer `/Info` fields and an output path.
pub(crate) fn parse_set_info(args: &[String]) -> Result<Command, Failure> {
    let mut run = Run::default();
    let mut info = pdf2::DocumentInfo::default();
    let mut trapped = None;
    let mut entries = Vec::new();
    let mut file: Option<PathBuf> = None;
    let mut out: Option<PathBuf> = None;
    let mut any_field = false;
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--password" | "-p" => {
                run.password = value(args, index)?.as_bytes().to_vec();
                index += 2;
            }
            "--out" => {
                out = Some(PathBuf::from(value(args, index)?));
                index += 2;
            }
            "--title" => {
                info.title = Some(value(args, index)?.to_owned());
                any_field = true;
                index += 2;
            }
            "--author" => {
                info.author = Some(value(args, index)?.to_owned());
                any_field = true;
                index += 2;
            }
            "--subject" => {
                info.subject = Some(value(args, index)?.to_owned());
                any_field = true;
                index += 2;
            }
            "--keywords" => {
                info.keywords = Some(value(args, index)?.to_owned());
                any_field = true;
                index += 2;
            }
            "--creator" => {
                info.creator = Some(value(args, index)?.to_owned());
                any_field = true;
                index += 2;
            }
            "--producer" => {
                info.producer = Some(value(args, index)?.to_owned());
                any_field = true;
                index += 2;
            }
            "--creation-date" => {
                info.creation_date = Some(value(args, index)?.to_owned());
                any_field = true;
                index += 2;
            }
            "--mod-date" => {
                info.modification_date = Some(value(args, index)?.to_owned());
                any_field = true;
                index += 2;
            }
            "--trapped" => {
                let text = value(args, index)?;
                trapped =
                    Some(pdf2::InfoTrapped::from_name(text).ok_or_else(|| {
                        Failure::usage("--trapped must be True, False or Unknown")
                    })?);
                any_field = true;
                index += 2;
            }
            "--info-entry" => {
                let text = value(args, index)?;
                let (name, value) = text
                    .split_once('=')
                    .ok_or_else(|| Failure::usage("--info-entry needs <name>=<value>"))?;
                entries.push((name.to_owned(), Some(value.to_owned())));
                any_field = true;
                index += 2;
            }
            "--remove-info-entry" => {
                entries.push((value(args, index)?.to_owned(), None));
                any_field = true;
                index += 2;
            }
            option if option.starts_with('-') => {
                return Err(Failure::usage(format!("unknown option `{option}`")));
            }
            value => {
                if file.is_some() {
                    return Err(Failure::usage("only one file may be given"));
                }
                file = Some(PathBuf::from(value));
                index += 1;
            }
        }
    }
    run.file = file.ok_or_else(|| Failure::usage("missing <file>"))?;
    if !any_field {
        return Err(Failure::usage("`set-info` needs at least one field option"));
    }
    let out = out.ok_or_else(|| Failure::usage("`set-info` needs `--out <path>`"))?;
    Ok(Command::SetInfo {
        run,
        info,
        trapped,
        entries,
        out,
    })
}
