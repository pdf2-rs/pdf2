//! Command-line parsers for the wave 19 authoring and page-organisation
//! commands: file-attachment annotations, stamps, form-field rename, single
//! named destinations and page insertion/duplication/reordering.

use std::path::PathBuf;

use pdf2::NamedDestinationEntry;

use crate::args::{Command, Failure, Run, value};

/// A parsed wave 19 command.
#[derive(Debug, Clone, PartialEq)]
pub enum Wave19Command {
    /// Add a `/FileAttachment` annotation with an embedded file.
    AddFileAttachment(AddFileAttachment),
    /// List a page's `/FileAttachment` annotations.
    AttachmentAnnotations {
        /// Shared run options.
        run: Run,
        /// Page to inspect, numbered from 1.
        page: usize,
    },
    /// Add a `/Stamp` annotation.
    AddStamp(AddStamp),
    /// Rename one form field's own name segment.
    RenameFormField {
        /// Shared run options.
        run: Run,
        /// Current fully-qualified field name.
        field: String,
        /// New terminal name segment.
        new_name: String,
        /// Where to write the updated document.
        out: PathBuf,
    },
    /// Add or replace one named destination.
    SetNamedDestination {
        /// Shared run options.
        run: Run,
        /// Destination to write.
        entry: NamedDestinationEntry,
        /// Where to write the updated document.
        out: PathBuf,
    },
    /// Remove one named destination.
    RemoveNamedDestination {
        /// Shared run options.
        run: Run,
        /// Name to remove.
        name: String,
        /// Where to write the updated document.
        out: PathBuf,
    },
    /// Insert a page at a position.
    InsertPage {
        /// Shared run options.
        run: Run,
        /// Insertion position, numbered from 1.
        page: usize,
        /// Optional content stream text.
        content: Option<String>,
        /// Where to write the updated document.
        out: PathBuf,
    },
    /// Duplicate one page.
    DuplicatePage {
        /// Shared run options.
        run: Run,
        /// Page to duplicate, numbered from 1.
        page: usize,
        /// Where to write the updated document.
        out: PathBuf,
    },
    /// Move one page to another position.
    MovePage {
        /// Shared run options.
        run: Run,
        /// Source page, numbered from 1.
        from: usize,
        /// Destination position, numbered from 1.
        to: usize,
        /// Where to write the updated document.
        out: PathBuf,
    },
}

/// A parsed `add-file-attachment` command.
#[derive(Debug, Clone, PartialEq)]
pub struct AddFileAttachment {
    /// Shared run options.
    pub run: Run,
    /// Page to annotate, numbered from 1.
    pub page: usize,
    /// Annotation rectangle `x0 y0 x1 y1`.
    pub rect: [f64; 4],
    /// Embedded file name.
    pub name: String,
    /// File holding the payload bytes.
    pub data: PathBuf,
    /// Optional `/Contents` description.
    pub description: Option<String>,
    /// Icon colour components in `0..=1`.
    pub color: [f64; 3],
    /// Where to write the updated document.
    pub out: PathBuf,
}

/// A parsed `add-stamp` command.
#[derive(Debug, Clone, PartialEq)]
pub struct AddStamp {
    /// Shared run options.
    pub run: Run,
    /// Page to annotate, numbered from 1.
    pub page: usize,
    /// Annotation rectangle `x0 y0 x1 y1`.
    pub rect: [f64; 4],
    /// Stamp `/Name` value.
    pub name: String,
    /// Optional `/Contents` text.
    pub contents: Option<String>,
    /// Stamp colour components in `0..=1`.
    pub color: [f64; 3],
    /// Where to write the updated document.
    pub out: PathBuf,
}

const NAMES: &[&str] = &[
    "add-file-attachment",
    "attachment-annotations",
    "add-stamp",
    "rename-form-field",
    "set-named-destination",
    "remove-named-destination",
    "insert-page",
    "duplicate-page",
    "move-page",
];

/// Whether `name` is one of the wave 19 commands.
pub(crate) fn is_command(name: &str) -> bool {
    NAMES.contains(&name)
}

/// Parse the arguments following one of the wave 19 commands.
pub(crate) fn parse(name: &str, args: &[String]) -> Result<Command, Failure> {
    let command = match name {
        "add-file-attachment" => Wave19Command::AddFileAttachment(parse_add_file_attachment(args)?),
        "attachment-annotations" => parse_attachment_annotations(args)?,
        "add-stamp" => Wave19Command::AddStamp(parse_add_stamp(args)?),
        "rename-form-field" => parse_rename_form_field(args)?,
        "set-named-destination" => crate::args_wave19_pages::parse_set_named_destination(args)?,
        "remove-named-destination" => {
            crate::args_wave19_pages::parse_remove_named_destination(args)?
        }
        "insert-page" => crate::args_wave19_pages::parse_insert_page(args)?,
        "duplicate-page" => crate::args_wave19_pages::parse_duplicate_page(args)?,
        "move-page" => crate::args_wave19_pages::parse_move_page(args)?,
        _ => return Err(Failure::usage(format!("unknown command `{name}`"))),
    };
    Ok(Command::Wave19(command))
}

fn array4(texts: [&str; 4], option: &str) -> Result<[f64; 4], Failure> {
    let mut out = [0.0_f64; 4];
    for (slot, text) in out.iter_mut().zip(texts) {
        *slot = text
            .parse()
            .map_err(|_| Failure::usage(format!("`{option}` needs four finite numbers")))?;
        if !(*slot).is_finite() {
            return Err(Failure::usage(format!("`{option}` needs finite numbers")));
        }
    }
    Ok(out)
}

fn color(args: &[String], at: usize, option: &str) -> Result<[f64; 3], Failure> {
    let mut out = [0.0; 3];
    for (offset, slot) in out.iter_mut().enumerate() {
        let text = args
            .get(at + 1 + offset)
            .ok_or_else(|| Failure::usage(format!("`{option}` needs three numbers in 0..=1")))?;
        let number: f64 = text.parse().map_err(|_| {
            Failure::usage(format!("`{option}` needs numbers in 0..=1, got `{text}`"))
        })?;
        if !number.is_finite() || !(0.0..=1.0).contains(&number) {
            return Err(Failure::usage(format!(
                "`{option}` components must be in 0..=1"
            )));
        }
        *slot = number;
    }
    Ok(out)
}

pub(super) fn positive(text: &str, option: &str) -> Result<usize, Failure> {
    let value: usize = text
        .parse()
        .map_err(|_| Failure::usage(format!("`{option}` needs a positive page number")))?;
    if value == 0 {
        return Err(Failure::usage(format!(
            "`{option}` needs a positive page number"
        )));
    }
    Ok(value)
}

pub(super) fn require_out(out: Option<PathBuf>, command: &str) -> Result<PathBuf, Failure> {
    out.ok_or_else(|| Failure::usage(format!("`{command}` needs `--out <path>`")))
}

fn parse_add_file_attachment(args: &[String]) -> Result<AddFileAttachment, Failure> {
    let mut run = Run::default();
    let mut file = None;
    let mut page = None;
    let mut rect = None;
    let mut name = None;
    let mut data = None;
    let mut description = None;
    let mut color_value = [0.0, 0.0, 0.0];
    let mut out = None;
    let mut at = 0;
    while at < args.len() {
        match args[at].as_str() {
            "--page" => {
                page = Some(positive(value(args, at)?, "--page")?);
                at += 2;
            }
            "--rect" => {
                if at + 4 >= args.len() {
                    return Err(Failure::usage("`--rect` needs four numbers"));
                }
                rect = Some(array4(
                    [&args[at + 1], &args[at + 2], &args[at + 3], &args[at + 4]],
                    "--rect",
                )?);
                at += 5;
            }
            "--name" => {
                name = Some(value(args, at)?.to_owned());
                at += 2;
            }
            "--data" => {
                data = Some(PathBuf::from(value(args, at)?));
                at += 2;
            }
            "--description" => {
                description = Some(value(args, at)?.to_owned());
                at += 2;
            }
            "--color" => {
                color_value = color(args, at, "--color")?;
                at += 4;
            }
            "--out" => {
                out = Some(PathBuf::from(value(args, at)?));
                at += 2;
            }
            "--password" | "-p" => {
                run.password = value(args, at)?.as_bytes().to_vec();
                at += 2;
            }
            "--json" => {
                run.json = true;
                at += 1;
            }
            option if option.starts_with('-') => {
                return Err(Failure::usage(format!("unknown option `{option}`")));
            }
            other => {
                if file.is_some() {
                    return Err(Failure::usage("only one file may be given"));
                }
                file = Some(PathBuf::from(other));
                at += 1;
            }
        }
    }
    Ok(AddFileAttachment {
        run: Run {
            file: file.ok_or_else(|| Failure::usage("missing <file>"))?,
            ..run
        },
        page: page.ok_or_else(|| Failure::usage("`add-file-attachment` needs `--page <n>`"))?,
        rect: rect.ok_or_else(|| Failure::usage("`add-file-attachment` needs `--rect`"))?,
        name: name.ok_or_else(|| Failure::usage("`add-file-attachment` needs `--name`"))?,
        data: data.ok_or_else(|| Failure::usage("`add-file-attachment` needs `--data <path>`"))?,
        description,
        color: color_value,
        out: require_out(out, "add-file-attachment")?,
    })
}

fn parse_attachment_annotations(args: &[String]) -> Result<Wave19Command, Failure> {
    let mut run = Run::default();
    let mut file = None;
    let mut page = None;
    let mut at = 0;
    while at < args.len() {
        match args[at].as_str() {
            "--page" => {
                page = Some(positive(value(args, at)?, "--page")?);
                at += 2;
            }
            "--password" | "-p" => {
                run.password = value(args, at)?.as_bytes().to_vec();
                at += 2;
            }
            "--json" => {
                run.json = true;
                at += 1;
            }
            option if option.starts_with('-') => {
                return Err(Failure::usage(format!("unknown option `{option}`")));
            }
            other => {
                if file.is_some() {
                    return Err(Failure::usage("only one file may be given"));
                }
                file = Some(PathBuf::from(other));
                at += 1;
            }
        }
    }
    Ok(Wave19Command::AttachmentAnnotations {
        run: Run {
            file: file.ok_or_else(|| Failure::usage("missing <file>"))?,
            ..run
        },
        page: page.ok_or_else(|| Failure::usage("`attachment-annotations` needs `--page <n>`"))?,
    })
}

fn parse_add_stamp(args: &[String]) -> Result<AddStamp, Failure> {
    let mut run = Run::default();
    let mut file = None;
    let mut page = None;
    let mut rect = None;
    let mut name = None;
    let mut contents = None;
    let mut color_value = [0.8, 0.0, 0.0];
    let mut out = None;
    let mut at = 0;
    while at < args.len() {
        match args[at].as_str() {
            "--page" => {
                page = Some(positive(value(args, at)?, "--page")?);
                at += 2;
            }
            "--rect" => {
                if at + 4 >= args.len() {
                    return Err(Failure::usage("`--rect` needs four numbers"));
                }
                rect = Some(array4(
                    [&args[at + 1], &args[at + 2], &args[at + 3], &args[at + 4]],
                    "--rect",
                )?);
                at += 5;
            }
            "--name" => {
                name = Some(value(args, at)?.to_owned());
                at += 2;
            }
            "--contents" => {
                contents = Some(value(args, at)?.to_owned());
                at += 2;
            }
            "--color" => {
                color_value = color(args, at, "--color")?;
                at += 4;
            }
            "--out" => {
                out = Some(PathBuf::from(value(args, at)?));
                at += 2;
            }
            "--password" | "-p" => {
                run.password = value(args, at)?.as_bytes().to_vec();
                at += 2;
            }
            "--json" => {
                run.json = true;
                at += 1;
            }
            option if option.starts_with('-') => {
                return Err(Failure::usage(format!("unknown option `{option}`")));
            }
            other => {
                if file.is_some() {
                    return Err(Failure::usage("only one file may be given"));
                }
                file = Some(PathBuf::from(other));
                at += 1;
            }
        }
    }
    Ok(AddStamp {
        run: Run {
            file: file.ok_or_else(|| Failure::usage("missing <file>"))?,
            ..run
        },
        page: page.ok_or_else(|| Failure::usage("`add-stamp` needs `--page <n>`"))?,
        rect: rect.ok_or_else(|| Failure::usage("`add-stamp` needs `--rect`"))?,
        name: name.ok_or_else(|| Failure::usage("`add-stamp` needs `--name`"))?,
        contents,
        color: color_value,
        out: require_out(out, "add-stamp")?,
    })
}

fn parse_rename_form_field(args: &[String]) -> Result<Wave19Command, Failure> {
    let mut run = Run::default();
    let mut positional = Vec::new();
    let mut out = None;
    let mut at = 0;
    while at < args.len() {
        match args[at].as_str() {
            "--out" => {
                out = Some(PathBuf::from(value(args, at)?));
                at += 2;
            }
            "--password" | "-p" => {
                run.password = value(args, at)?.as_bytes().to_vec();
                at += 2;
            }
            "--json" => {
                run.json = true;
                at += 1;
            }
            option if option.starts_with('-') => {
                return Err(Failure::usage(format!("unknown option `{option}`")));
            }
            other => {
                positional.push(other.to_owned());
                at += 1;
            }
        }
    }
    if positional.len() != 3 {
        return Err(Failure::usage(
            "`rename-form-field` needs `<file> <field> <new-name>`",
        ));
    }
    Ok(Wave19Command::RenameFormField {
        run: Run {
            file: PathBuf::from(&positional[0]),
            ..run
        },
        field: positional[1].clone(),
        new_name: positional[2].clone(),
        out: require_out(out, "rename-form-field")?,
    })
}
