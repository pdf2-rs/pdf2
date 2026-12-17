//! Command-line parsing for the `pdf2` command.
//!
//! Parsing is hand-written so that the CLI pulls in no third-party crates, and
//! every rejection carries the exit code it stands for: a bad command line is
//! a usage error (1), anything about the file is an input error (2).

use std::path::PathBuf;

/// Why a command could not run, together with its exit code.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Failure {
    /// The command line itself is wrong: exit code 1.
    Usage(String),
    /// The file could not be read, decrypted, parsed or interpreted: exit code 2.
    Input(String),
    /// `check --strict` found structural violations: exit code 1.
    Findings(String),
}

impl Failure {
    /// A bad command line.
    pub fn usage(message: impl Into<String>) -> Self {
        Self::Usage(message.into())
    }

    /// A problem with the file, its password or its contents.
    pub fn input(message: impl Into<String>) -> Self {
        Self::Input(message.into())
    }

    /// Structural findings from `check --strict`.
    pub fn findings(message: impl Into<String>) -> Self {
        Self::Findings(message.into())
    }

    /// The process exit code for this failure.
    pub fn exit_code(&self) -> u8 {
        match self {
            Self::Usage(_) | Self::Findings(_) => 1,
            Self::Input(_) => 2,
        }
    }

    /// The message printed after `error: `.
    pub fn message(&self) -> &str {
        match self {
            Self::Usage(message) | Self::Input(message) | Self::Findings(message) => message,
        }
    }
}

/// Options shared by every command that opens a file.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Run {
    /// The file to open.
    pub file: PathBuf,
    /// Password for an encrypted document; empty means "no password".
    pub password: Vec<u8>,
    /// Machine-readable output.
    pub json: bool,
    /// `check` only: run the structural checks of `docs/plans/validation.md`
    /// beside the functional one. Opt-in, so `check` without it is unchanged.
    pub strict: bool,
    /// `check` only: the conformance profile to validate against, when named
    /// (`pdfa-1b`, `pdfa-2b`, `pdfa-3b` or `pdfa-4`). Opt-in, so `check`
    /// without it is unchanged.
    pub profile: Option<String>,
}

/// Which pages `text` should print.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Selection {
    /// One page, numbered from 1.
    Page(usize),
    /// Every page, in order.
    All,
}

/// A parsed command line.
// `PartialEq` but not `Eq`: the `render` command carries an `f64` scale, and
// `f64` is `PartialEq` but not `Eq`. The tests compare parsed commands with
// `assert_eq!`, which needs only `PartialEq`.
#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    /// `--help`: print usage and exit 0.
    Help,
    /// `--version`: print the version and exit 0.
    Version,
    /// `info`: document facts.
    Info(Run),
    /// `permissions`: decoded encryption /P permission bits.
    Permissions(Run),
    /// `pages`: one line per page.
    Pages(Run),
    /// `remove-page`: delete one page and write an incremental copy.
    RemovePage {
        run: Run,
        /// Which page to remove, numbered from 1.
        page: usize,
        /// Where to write the updated document.
        out: PathBuf,
    },
    /// `declared-pages`: declared /Pages /Count versus actual page count.
    DeclaredPages(Run),
    /// `add-page`: append a page and write an incremental copy.
    AddPage {
        run: Run,
        /// Optional content-stream bytes for the new page.
        content: Option<String>,
        /// Where to write the updated document.
        out: PathBuf,
    },
    /// `annotations`: one line per page annotation.
    Annotations(Run),
    /// `forms`: AcroForm fields.
    Forms(Run),
    /// `field-choices`: `/Opt` options of a choice field.
    FieldChoices { run: Run, name: String },
    /// `form-field`: details of one named AcroForm field.
    FormField { run: Run, name: String },
    /// `fill`: set a text or choice field value and write an incremental copy.
    Fill {
        run: Run,
        /// Fully-qualified field name.
        field: String,
        /// Text value to write.
        value: String,
        /// Ask the viewer to regenerate appearances.
        need_appearances: bool,
        /// Where to write the updated document.
        out: PathBuf,
    },
    /// `links`: one line per link annotation.
    Links(Run),
    /// `set-button`: choose a button state and write an incremental copy.
    SetButton {
        run: Run,
        /// Fully-qualified field name.
        field: String,
        /// Appearance state to select, e.g. `On` or `Off`.
        state: String,
        /// Where to write the updated document.
        out: PathBuf,
    },
    /// `outlines`: the bookmark tree.
    Outlines(Run),
    /// `set-default`: set a field's default `/DV` value and write an incremental copy.
    SetDefault {
        run: Run,
        field: String,
        value: String,
        out: PathBuf,
    },
    /// `structure`: tagged document structure tree.
    Structure(Run),
    /// `set-field-flag`: set or clear one AcroForm `/Ff` flag.
    SetFieldFlag {
        run: Run,
        /// Fully-qualified field name.
        field: String,
        /// Flag name: read-only, required, no-export, multiline or comb.
        flag: String,
        /// True to set the bit, false to clear it.
        on: bool,
        /// Where to write the updated document.
        out: PathBuf,
    },
    /// `destinations`: named destinations.
    Destinations(Run),
    /// `fragment`: resolve a URI fragment destination.
    Fragment { run: Run, uri: String },
    /// `open-action`: the catalog's OpenAction.
    OpenAction(Run),
    /// `parts`: PDF 2.0 document parts.
    Parts(Run),
    /// `stream-data`: decoded bytes of one object stream.
    StreamData { run: Run, number: u32 },
    /// `pieces`: page `/PieceInfo` application entries.
    Pieces { run: Run, selection: Selection },
    /// `page-units`: effective `/UserUnit` and media-box dimensions per page.
    PageUnits(Run),
    /// `page-boxes`: effective page boxes.
    PageBoxes { run: Run, selection: Selection },
    /// `associated-files`: catalog and page `/AF` file specifications.
    AssociatedFiles(Run),
    /// `associated-file-data`: extract one associated file's stream.
    AssociatedFileData {
        run: Run,
        index: usize,
        out: PathBuf,
    },
    /// `intents`: catalog `/OutputIntents`.
    Intents(Run),
    /// `output-profile`: extract an output intent profile stream.
    OutputProfile {
        run: Run,
        index: usize,
        out: PathBuf,
    },
    /// `set-metadata`: replace the catalog XMP packet and write an incremental copy.
    SetMetadata {
        run: Run,
        /// File containing the XMP packet bytes.
        xmp: PathBuf,
        /// Where to write the updated document.
        out: PathBuf,
    },
    /// `viewer`: catalog `/ViewerPreferences`.
    Viewer(Run),
    /// `set-info`: update trailer `/Info` fields and write an incremental copy.
    SetInfo {
        run: Run,
        /// Updated trailer `/Info` fields.
        info: pdf2::DocumentInfo,
        /// Where to write the updated document.
        out: PathBuf,
    },
    /// `linearization`: first-object `/Linearized` dictionary.
    Linearization(Run),
    /// `set-page-labels`: write one /PageLabels range and an incremental copy.
    SetPageLabels {
        run: Run,
        start: usize,
        style: Option<String>,
        prefix: Option<String>,
        first: i64,
        out: PathBuf,
    },
    /// `requirements`: catalog `/Requirements`.
    Requirements(Run),
    /// `xmp`: print or write the raw catalog XMP packet.
    Xmp { run: Run, out: Option<PathBuf> },
    /// `metadata-fields`: parsed XMP metadata fields.
    MetadataFields(Run),
    /// `extensions`: catalog `/Extensions`.
    Extensions(Run),
    /// `attachments`: list or extract embedded files.
    Attachments {
        run: Run,
        extract: Option<String>,
        out: Option<PathBuf>,
    },
    /// `attach`: embed a file and write an incremental copy.
    Attach {
        run: Run,
        /// Name used in the /EmbeddedFiles name tree.
        name: String,
        /// File whose bytes are embedded.
        payload: PathBuf,
        /// Optional /Desc text.
        description: Option<String>,
        /// Where to write the updated document.
        out: PathBuf,
    },
    /// `measurements`: page and annotation measurement dictionaries.
    Measurements { run: Run, selection: Selection },
    /// `transparency`: whether pages request transparency.
    Transparency { run: Run, selection: Selection },
    /// `page-labels`: the page labels of every page.
    PageLabels(Run),
    /// `page-content`: decoded content streams of selected pages.
    PageContent { run: Run, selection: Selection },
    /// `page-content-count`: number of content streams per page.
    PageContentCount { run: Run, selection: Selection },
    /// `geospatial`: a page's geospatial measure dictionary.
    Geospatial { run: Run, selection: Selection },
    /// `set-box`: set one page box and write an incremental copy.
    SetBox {
        run: Run,
        /// Which page to update, numbered from 1.
        page: usize,
        /// Box name: media, crop, trim, bleed or art.
        box_name: String,
        /// Rectangle coordinates x0 y0 x1 y1.
        rect: [f64; 4],
        /// Where to write the updated document.
        out: PathBuf,
    },
    /// `document-id`: the trailer `/ID` pair.
    DocumentId(Run),
    /// `limits`: decoder and reader resource limits.
    Limits(Run),
    /// `contains-object`: whether an object number exists in the xref.
    ContainsObject { run: Run, number: u32 },
    /// `xref-summary`: counts of xref entries by kind.
    XrefSummary(Run),
    /// `stream-offset`: file offset of a stream object's payload.
    StreamOffset { run: Run, number: u32 },
    /// `page-at`: pages whose media box contains a point.
    PageAt { run: Run, x: f64, y: f64 },
    /// `page-rotation`: each page's effective `/Rotate` in degrees.
    PageRotation { run: Run, selection: Selection },
    /// `text`: extracted text.
    Text { run: Run, selection: Selection },
    /// `spans`: extracted text lines with their page-space bounds.
    Spans { run: Run, selection: Selection },
    /// `glyphs`: painted glyphs with page-space position, advance and size.
    Glyphs { run: Run, selection: Selection },
    /// `search`: find text occurrences.
    Search { run: Run, needle: String },
    /// `check`: read every page and report failures.
    Check { run: Run, strict: bool },
    /// `render`: rasterise one page to a PNG.
    Render {
        run: Run,
        /// Which page to render, numbered from 1.
        page: usize,
        /// Device pixels per PDF point; `1.0` is 72 dpi.
        scale: f64,
        /// Where to write the PNG.
        out: PathBuf,
    },
    /// `rotate`: set one page's `/Rotate` and write an incremental copy.
    Rotate {
        run: Run,
        /// Which page to rotate, numbered from 1.
        page: usize,
        /// Clockwise rotation in degrees, a multiple of 90.
        degrees: i64,
        /// Where to write the updated document.
        out: PathBuf,
    },
}

/// Parse the arguments following the program name.
pub fn parse(args: &[String]) -> Result<Command, Failure> {
    let Some(name) = args.first() else {
        return Err(Failure::usage("missing command"));
    };
    let rest = &args[1..];
    match name.as_str() {
        "--help" | "-h" | "help" => Ok(Command::Help),
        "--version" | "-V" => Ok(Command::Version),
        "info" => Ok(Command::Info(run_options(rest, false)?)),
        "permissions" => Ok(Command::Permissions(run_options(rest, false)?)),
        "pages" => Ok(Command::Pages(run_options(rest, false)?)),
        "remove-page" => parse_remove_page(rest),
        "declared-pages" => Ok(Command::DeclaredPages(run_options(rest, false)?)),
        "add-page" => parse_add_page(rest),
        "annotations" => Ok(Command::Annotations(run_options(rest, false)?)),
        "forms" => Ok(Command::Forms(run_options(rest, false)?)),
        "field-choices" => parse_field_choices(rest),
        "form-field" => parse_form_field(rest),
        "fill" => parse_fill(rest),
        "links" => Ok(Command::Links(run_options(rest, false)?)),
        "set-button" => parse_set_button(rest),
        "outlines" => Ok(Command::Outlines(run_options(rest, false)?)),
        "set-default" => parse_set_default(rest),
        "structure" => Ok(Command::Structure(run_options(rest, false)?)),
        "set-field-flag" => parse_set_field_flag(rest),
        "destinations" => Ok(Command::Destinations(run_options(rest, false)?)),
        "fragment" => parse_fragment(rest),
        "open-action" => Ok(Command::OpenAction(run_options(rest, false)?)),
        "parts" => Ok(Command::Parts(run_options(rest, false)?)),
        "stream-data" => parse_stream_data(rest),
        "limits" => Ok(Command::Limits(run_options(rest, false)?)),
        "contains-object" => parse_contains_object(rest),
        "xref-summary" => Ok(Command::XrefSummary(run_options(rest, false)?)),
        "stream-offset" => parse_stream_offset(rest),
        "page-at" => parse_page_at(rest),
        "pieces" => parse_pieces(rest),
        "page-units" => Ok(Command::PageUnits(run_options(rest, false)?)),
        "page-boxes" => parse_page_boxes(rest),
        "associated-files" => Ok(Command::AssociatedFiles(run_options(rest, false)?)),
        "associated-file-data" => parse_associated_file_data(rest),
        "intents" => Ok(Command::Intents(run_options(rest, false)?)),
        "output-profile" => parse_output_profile(rest),
        "set-metadata" => parse_set_metadata(rest),
        "viewer" => Ok(Command::Viewer(run_options(rest, false)?)),
        "set-info" => parse_set_info(rest),
        "linearization" => Ok(Command::Linearization(run_options(rest, false)?)),
        "set-page-labels" => parse_set_page_labels(rest),
        "requirements" => Ok(Command::Requirements(run_options(rest, false)?)),
        "xmp" => parse_xmp(rest),
        "metadata-fields" => Ok(Command::MetadataFields(run_options(rest, false)?)),
        "extensions" => Ok(Command::Extensions(run_options(rest, false)?)),
        "attachments" => parse_attachments(rest),
        "attach" => parse_attach(rest),
        "check" => {
            let run = run_options_with_strict(rest)?;
            Ok(Command::Check {
                strict: run.strict,
                run,
            })
        }
        "measurements" => parse_measurements(rest),
        "transparency" => parse_transparency(rest),
        "page-labels" => Ok(Command::PageLabels(run_options(rest, false)?)),
        "page-content" => parse_page_content(rest),
        "page-content-count" => parse_page_content_count(rest),
        "geospatial" => parse_geospatial(rest),
        "set-box" => parse_set_box(rest),
        "document-id" => Ok(Command::DocumentId(run_options(rest, false)?)),
        "page-rotation" => parse_page_rotation(rest),
        "text" => parse_text(rest),
        "spans" => parse_spans(rest),
        "glyphs" => parse_glyphs(rest),
        "search" => parse_search(rest),
        "render" => parse_render(rest),
        "rotate" => parse_rotate(rest),
        other => Err(Failure::usage(format!("unknown command `{other}`"))),
    }
}

/// `render` options, parsed on their own because the command needs `--scale`
/// and `--out`, which the shared loop does not know.
///
/// Rendering is one page at a time, so `--page` selects it (default 1) and
/// `--all` is refused; `--scale` is device pixels per point (default 1.0, 72
/// dpi) and `--out` the PNG path, which is required.
fn parse_render(args: &[String]) -> Result<Command, Failure> {
    let mut run = Run::default();
    let mut file: Option<PathBuf> = None;
    let mut page: Option<usize> = None;
    let mut scale: Option<f64> = None;
    let mut out: Option<PathBuf> = None;
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--password" | "-p" => {
                run.password = value(args, index)?.as_bytes().to_vec();
                index += 2;
            }
            "--page" | "-n" => {
                let text = value(args, index)?;
                let number: usize = text.parse().map_err(|_| {
                    Failure::usage(format!("`--page` needs a number, got `{text}`"))
                })?;
                if number == 0 {
                    return Err(Failure::usage("`--page` counts from 1"));
                }
                page = Some(number);
                index += 2;
            }
            "--scale" => {
                let text = value(args, index)?;
                scale = Some(text.parse().map_err(|_| {
                    Failure::usage(format!("`--scale` needs a number, got `{text}`"))
                })?);
                index += 2;
            }
            "--out" => {
                out = Some(PathBuf::from(value(args, index)?));
                index += 2;
            }
            "--all" | "-a" => {
                return Err(Failure::usage(
                    "`render` draws one page; `--all` is not available here",
                ));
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
    let scale = scale.unwrap_or(1.0);
    if !scale.is_finite() || scale <= 0.0 {
        return Err(Failure::usage(format!(
            "`--scale` must be a positive number, got `{scale}`"
        )));
    }
    let out = out.ok_or_else(|| Failure::usage("`render` needs `--out <path>`"))?;
    Ok(Command::Render {
        run,
        page: page.unwrap_or(1),
        scale,
        out,
    })
}

/// `rotate` options: one page, a multiple of 90 degrees, and an output path.
fn parse_rotate(args: &[String]) -> Result<Command, Failure> {
    let mut run = Run::default();
    let mut file: Option<PathBuf> = None;
    let mut page: Option<usize> = None;
    let mut degrees: Option<i64> = None;
    let mut out: Option<PathBuf> = None;
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--password" | "-p" => {
                run.password = value(args, index)?.as_bytes().to_vec();
                index += 2;
            }
            "--page" | "-n" => {
                let text = value(args, index)?;
                let number: usize = text.parse().map_err(|_| {
                    Failure::usage(format!("`--page` needs a number, got `{text}`"))
                })?;
                if number == 0 {
                    return Err(Failure::usage("`--page` counts from 1"));
                }
                page = Some(number);
                index += 2;
            }
            "--degrees" => {
                let text = value(args, index)?;
                degrees = Some(text.parse().map_err(|_| {
                    Failure::usage(format!("`--degrees` needs a number, got `{text}`"))
                })?);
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
                if file.is_some() {
                    return Err(Failure::usage("only one file may be given"));
                }
                file = Some(PathBuf::from(value));
                index += 1;
            }
        }
    }
    run.file = file.ok_or_else(|| Failure::usage("missing <file>"))?;
    let page = page.ok_or_else(|| Failure::usage("`rotate` needs `--page <n>`"))?;
    let degrees = degrees.ok_or_else(|| Failure::usage("`rotate` needs `--degrees <n>`"))?;
    if degrees % 90 != 0 {
        return Err(Failure::usage("`--degrees` must be a multiple of 90"));
    }
    let out = out.ok_or_else(|| Failure::usage("`rotate` needs `--out <path>`"))?;
    Ok(Command::Rotate {
        run,
        page,
        degrees,
        out,
    })
}

/// Options for commands without page selection.
fn run_options(args: &[String], allow_selection: bool) -> Result<Run, Failure> {
    let (run, selection) = options(args, allow_selection, false)?;
    if selection.is_some() {
        // Unreachable: selection options are only accepted when requested.
        return Err(Failure::usage("page selection is not available here"));
    }
    Ok(run)
}

/// `check` options: the shared loop with `--strict` accepted.
fn run_options_with_strict(args: &[String]) -> Result<Run, Failure> {
    let (run, selection) = options(args, false, true)?;
    if selection.is_some() {
        // Unreachable: selection options are only accepted when requested.
        return Err(Failure::usage("page selection is not available here"));
    }
    Ok(run)
}

fn parse_stream_data(args: &[String]) -> Result<Command, Failure> {
    let mut run = Run::default();
    let mut file: Option<PathBuf> = None;
    let mut number: Option<u32> = None;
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
            option if option.starts_with('-') => {
                return Err(Failure::usage(format!("unknown option `{option}`")));
            }
            value => {
                if file.is_none() {
                    file = Some(PathBuf::from(value));
                } else if number.is_none() {
                    number = Some(value.parse().map_err(|_| {
                        Failure::usage(format!("object number needs a number, got `{value}`"))
                    })?);
                } else {
                    return Err(Failure::usage("only one object number may be given"));
                }
                index += 1;
            }
        }
    }
    run.file = file.ok_or_else(|| Failure::usage("missing <file>"))?;
    let number = number.ok_or_else(|| Failure::usage("missing <object>"))?;
    if number == 0 {
        return Err(Failure::usage("object numbers count from 1"));
    }
    Ok(Command::StreamData { run, number })
}

fn parse_contains_object(args: &[String]) -> Result<Command, Failure> {
    let mut run = Run::default();
    let mut file: Option<PathBuf> = None;
    let mut number: Option<u32> = None;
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
            option if option.starts_with('-') => {
                return Err(Failure::usage(format!("unknown option `{option}`")));
            }
            value => {
                if file.is_none() {
                    file = Some(PathBuf::from(value));
                } else if number.is_none() {
                    number = Some(value.parse().map_err(|_| {
                        Failure::usage(format!("object number needs a number, got `{value}`"))
                    })?);
                } else {
                    return Err(Failure::usage("only one object number may be given"));
                }
                index += 1;
            }
        }
    }
    let run = Run {
        file: file.ok_or_else(|| Failure::usage("missing <file>"))?,
        ..run
    };
    let number = number.ok_or_else(|| Failure::usage("missing <object>"))?;
    if number == 0 {
        return Err(Failure::usage("object numbers count from 1"));
    }
    Ok(Command::ContainsObject { run, number })
}

fn parse_stream_offset(args: &[String]) -> Result<Command, Failure> {
    let mut run = Run::default();
    let mut file: Option<PathBuf> = None;
    let mut number: Option<u32> = None;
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
            option if option.starts_with('-') => {
                return Err(Failure::usage(format!("unknown option `{option}`")));
            }
            value => {
                if file.is_none() {
                    file = Some(PathBuf::from(value));
                } else if number.is_none() {
                    number = Some(value.parse().map_err(|_| {
                        Failure::usage(format!("object number needs a number, got `{value}`"))
                    })?);
                } else {
                    return Err(Failure::usage("only one object number may be given"));
                }
                index += 1;
            }
        }
    }
    let run = Run {
        file: file.ok_or_else(|| Failure::usage("missing <file>"))?,
        ..run
    };
    let number = number.ok_or_else(|| Failure::usage("missing <object>"))?;
    if number == 0 {
        return Err(Failure::usage("object numbers count from 1"));
    }
    Ok(Command::StreamOffset { run, number })
}

fn parse_page_at(args: &[String]) -> Result<Command, Failure> {
    let mut run = Run::default();
    let mut file: Option<PathBuf> = None;
    let mut coords: Vec<f64> = Vec::new();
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
            option if option.starts_with('-') => {
                return Err(Failure::usage(format!("unknown option `{option}`")));
            }
            value => {
                if file.is_none() {
                    file = Some(PathBuf::from(value));
                } else {
                    let coordinate = value.parse::<f64>().map_err(|_| {
                        Failure::usage(format!("coordinates need numbers, got `{value}`"))
                    })?;
                    if !coordinate.is_finite() {
                        return Err(Failure::usage("coordinates must be finite"));
                    }
                    coords.push(coordinate);
                }
                index += 1;
            }
        }
    }
    let run = Run {
        file: file.ok_or_else(|| Failure::usage("missing <file>"))?,
        ..run
    };
    if coords.len() != 2 {
        return Err(Failure::usage("page-at needs <x> <y>"));
    }
    Ok(Command::PageAt {
        run,
        x: coords[0],
        y: coords[1],
    })
}

/// `attach` options: name, payload file, optional description and output path.
fn parse_attach(args: &[String]) -> Result<Command, Failure> {
    let mut run = Run::default();
    let mut positional: Vec<String> = Vec::new();
    let mut description: Option<String> = None;
    let mut out: Option<PathBuf> = None;
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--password" | "-p" => {
                run.password = value(args, index)?.as_bytes().to_vec();
                index += 2;
            }
            "--description" => {
                description = Some(value(args, index)?.to_owned());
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
                positional.push(value.to_owned());
                index += 1;
            }
        }
    }
    if positional.len() != 3 {
        return Err(Failure::usage("`attach` needs <file> <name> <payload>"));
    }
    run.file = PathBuf::from(&positional[0]);
    let out = out.ok_or_else(|| Failure::usage("`attach` needs `--out <path>`"))?;
    Ok(Command::Attach {
        run,
        name: positional[1].clone(),
        payload: PathBuf::from(&positional[2]),
        description,
        out,
    })
}

fn parse_xmp(args: &[String]) -> Result<Command, Failure> {
    let mut run = Run::default();
    let mut file: Option<PathBuf> = None;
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
                if file.is_some() {
                    return Err(Failure::usage("only one file may be given"));
                }
                file = Some(PathBuf::from(value));
                index += 1;
            }
        }
    }
    run.file = file.ok_or_else(|| Failure::usage("missing <file>"))?;
    Ok(Command::Xmp { run, out })
}

fn parse_attachments(args: &[String]) -> Result<Command, Failure> {
    let mut run = Run::default();
    let mut file: Option<PathBuf> = None;
    let mut extract: Option<String> = None;
    let mut out: Option<PathBuf> = None;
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
            "--extract" => {
                extract = Some(value(args, index)?.to_owned());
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
                if file.is_some() {
                    return Err(Failure::usage("only one file may be given"));
                }
                file = Some(PathBuf::from(value));
                index += 1;
            }
        }
    }
    run.file = file.ok_or_else(|| Failure::usage("missing <file>"))?;
    if out.is_some() && extract.is_none() {
        return Err(Failure::usage("`--out` needs `--extract <name>`"));
    }
    Ok(Command::Attachments { run, extract, out })
}

fn parse_set_page_labels(args: &[String]) -> Result<Command, Failure> {
    let mut run = Run::default();
    let mut file: Option<PathBuf> = None;
    let mut start: Option<usize> = None;
    let mut style: Option<String> = None;
    let mut prefix: Option<String> = None;
    let mut first = 1i64;
    let mut out: Option<PathBuf> = None;
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--password" | "-p" => {
                run.password = value(args, index)?.as_bytes().to_vec();
                index += 2;
            }
            "--start" => {
                let text = value(args, index)?;
                let number: usize = text.parse().map_err(|_| {
                    Failure::usage(format!("`--start` needs a page number, got `{text}`"))
                })?;
                if number == 0 {
                    return Err(Failure::usage("`--start` counts from 1"));
                }
                start = Some(number);
                index += 2;
            }
            "--style" => {
                style = Some(value(args, index)?.to_owned());
                index += 2;
            }
            "--prefix" => {
                prefix = Some(value(args, index)?.to_owned());
                index += 2;
            }
            "--first" => {
                let text = value(args, index)?;
                first = text.parse().map_err(|_| {
                    Failure::usage(format!("`--first` needs a positive number, got `{text}`"))
                })?;
                if first < 1 {
                    return Err(Failure::usage("`--first` must be at least 1"));
                }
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
                if file.is_some() {
                    return Err(Failure::usage("only one file may be given"));
                }
                file = Some(PathBuf::from(value));
                index += 1;
            }
        }
    }
    run.file = file.ok_or_else(|| Failure::usage("missing <file>"))?;
    let start = start.ok_or_else(|| Failure::usage("`set-page-labels` needs `--start <n>`"))?;
    let out = out.ok_or_else(|| Failure::usage("`set-page-labels` needs `--out <path>`"))?;
    Ok(Command::SetPageLabels {
        run,
        start: start - 1,
        style,
        prefix,
        first,
        out,
    })
}

fn parse_fragment(args: &[String]) -> Result<Command, Failure> {
    let mut run = Run::default();
    let mut file: Option<PathBuf> = None;
    let mut uri: Option<String> = None;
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
            option if option.starts_with('-') => {
                return Err(Failure::usage(format!("unknown option `{option}`")));
            }
            value => {
                if file.is_none() {
                    file = Some(PathBuf::from(value));
                } else if uri.is_none() {
                    uri = Some(value.to_owned());
                } else {
                    return Err(Failure::usage("only one URI may be given"));
                }
                index += 1;
            }
        }
    }
    run.file = file.ok_or_else(|| Failure::usage("missing <file>"))?;
    let uri = uri.ok_or_else(|| Failure::usage("missing <uri>"))?;
    Ok(Command::Fragment { run, uri })
}
/// `set-button` options: field name, state and output path.
fn parse_set_button(args: &[String]) -> Result<Command, Failure> {
    let mut run = Run::default();
    let mut positional: Vec<String> = Vec::new();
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
                positional.push(value.to_owned());
                index += 1;
            }
        }
    }
    if positional.len() != 3 {
        return Err(Failure::usage("`set-button` needs <file> <field> <state>"));
    }
    run.file = PathBuf::from(&positional[0]);
    let out = out.ok_or_else(|| Failure::usage("`set-button` needs `--out <path>`"))?;
    Ok(Command::SetButton {
        run,
        field: positional[1].clone(),
        state: positional[2].clone(),
        out,
    })
}

/// `set-default` options: field name, default value and output path.
fn parse_set_default(args: &[String]) -> Result<Command, Failure> {
    let mut run = Run::default();
    let mut positional: Vec<String> = Vec::new();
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
                positional.push(value.to_owned());
                index += 1;
            }
        }
    }
    if positional.len() != 3 {
        return Err(Failure::usage("`set-default` needs <file> <field> <value>"));
    }
    run.file = PathBuf::from(&positional[0]);
    let out = out.ok_or_else(|| Failure::usage("`set-default` needs `--out <path>`"))?;
    Ok(Command::SetDefault {
        run,
        field: positional[1].clone(),
        value: positional[2].clone(),
        out,
    })
}

fn parse_search(args: &[String]) -> Result<Command, Failure> {
    let mut run = Run::default();
    let mut file: Option<PathBuf> = None;
    let mut needle: Option<String> = None;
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
            option if option.starts_with('-') => {
                return Err(Failure::usage(format!("unknown option `{option}`")));
            }
            value => {
                if file.is_none() {
                    file = Some(PathBuf::from(value));
                } else if needle.is_none() {
                    needle = Some(value.to_owned());
                } else {
                    return Err(Failure::usage("only one search needle may be given"));
                }
                index += 1;
            }
        }
    }
    run.file = file.ok_or_else(|| Failure::usage("missing <file>"))?;
    let needle = needle.ok_or_else(|| Failure::usage("missing <needle>"))?;
    Ok(Command::Search { run, needle })
}

/// `fill` options: field name, value, output path and appearance preference.
fn parse_fill(args: &[String]) -> Result<Command, Failure> {
    let mut run = Run::default();
    let mut positional: Vec<String> = Vec::new();
    let mut need_appearances = false;
    let mut out: Option<PathBuf> = None;
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--password" | "-p" => {
                run.password = value(args, index)?.as_bytes().to_vec();
                index += 2;
            }
            "--need-appearances" => {
                need_appearances = true;
                index += 1;
            }
            "--out" => {
                out = Some(PathBuf::from(value(args, index)?));
                index += 2;
            }
            option if option.starts_with('-') => {
                return Err(Failure::usage(format!("unknown option `{option}`")));
            }
            value => {
                positional.push(value.to_owned());
                index += 1;
            }
        }
    }
    if positional.len() != 3 {
        return Err(Failure::usage("`fill` needs <file> <field> <value>"));
    }
    run.file = PathBuf::from(&positional[0]);
    let out = out.ok_or_else(|| Failure::usage("`fill` needs `--out <path>`"))?;
    Ok(Command::Fill {
        run,
        field: positional[1].clone(),
        value: positional[2].clone(),
        need_appearances,
        out,
    })
}

/// `form-field` options: the file, the field name and optional password/json.
fn parse_form_field(args: &[String]) -> Result<Command, Failure> {
    let mut run = Run::default();
    let mut file: Option<PathBuf> = None;
    let mut name: Option<String> = None;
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
            option if option.starts_with('-') => {
                return Err(Failure::usage(format!("unknown option `{option}`")));
            }
            value => {
                if file.is_none() {
                    file = Some(PathBuf::from(value));
                } else if name.is_none() {
                    name = Some(value.to_owned());
                } else {
                    return Err(Failure::usage("only one field name may be given"));
                }
                index += 1;
            }
        }
    }
    run.file = file.ok_or_else(|| Failure::usage("missing <file>"))?;
    let name = name.ok_or_else(|| Failure::usage("missing <name>"))?;
    Ok(Command::FormField { run, name })
}

fn parse_field_choices(args: &[String]) -> Result<Command, Failure> {
    let mut run = Run::default();
    let mut file: Option<PathBuf> = None;
    let mut name: Option<String> = None;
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
            option if option.starts_with('-') => {
                return Err(Failure::usage(format!("unknown option `{option}`")));
            }
            value => {
                if file.is_none() {
                    file = Some(PathBuf::from(value));
                } else if name.is_none() {
                    name = Some(value.to_owned());
                } else {
                    return Err(Failure::usage("only one field name may be given"));
                }
                index += 1;
            }
        }
    }
    run.file = file.ok_or_else(|| Failure::usage("missing <file>"))?;
    let name = name.ok_or_else(|| Failure::usage("missing <name>"))?;
    Ok(Command::FieldChoices { run, name })
}

/// `set-field-flag` options: one flag, optionally cleared, and an output path.
fn parse_set_field_flag(args: &[String]) -> Result<Command, Failure> {
    let mut run = Run::default();
    let mut positional: Vec<String> = Vec::new();
    let mut flag: Option<String> = None;
    let mut on = true;
    let mut off_seen = false;
    let mut out: Option<PathBuf> = None;
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--password" | "-p" => {
                run.password = value(args, index)?.as_bytes().to_vec();
                index += 2;
            }
            "--flag" => {
                flag = Some(value(args, index)?.to_owned());
                index += 2;
            }
            "--off" => {
                on = false;
                off_seen = true;
                index += 1;
            }
            "--on" => {
                on = true;
                off_seen = true;
                index += 1;
            }
            "--out" => {
                out = Some(PathBuf::from(value(args, index)?));
                index += 2;
            }
            option if option.starts_with('-') => {
                return Err(Failure::usage(format!("unknown option `{option}`")));
            }
            value => {
                positional.push(value.to_owned());
                index += 1;
            }
        }
    }
    if positional.len() != 2 {
        return Err(Failure::usage("`set-field-flag` needs <file> <field>"));
    }
    if !off_seen {
        on = true;
    }
    run.file = PathBuf::from(&positional[0]);
    let flag = flag.ok_or_else(|| Failure::usage("`set-field-flag` needs `--flag <name>`"))?;
    if !matches!(
        flag.as_str(),
        "read-only" | "required" | "no-export" | "multiline" | "comb"
    ) {
        return Err(Failure::usage(format!(
            "unknown field flag `{flag}` (use read-only, required, no-export, multiline or comb)"
        )));
    }
    let out = out.ok_or_else(|| Failure::usage("`set-field-flag` needs `--out <path>`"))?;
    Ok(Command::SetFieldFlag {
        run,
        field: positional[1].clone(),
        flag,
        on,
        out,
    })
}

fn parse_page_content(args: &[String]) -> Result<Command, Failure> {
    let (run, selection) = options(args, true, false)?;
    Ok(Command::PageContent {
        run,
        selection: selection.unwrap_or(Selection::Page(1)),
    })
}

fn parse_page_content_count(args: &[String]) -> Result<Command, Failure> {
    let (run, selection) = options(args, true, false)?;
    Ok(Command::PageContentCount {
        run,
        selection: selection.unwrap_or(Selection::Page(1)),
    })
}
fn parse_geospatial(args: &[String]) -> Result<Command, Failure> {
    let (run, selection) = options(args, true, false)?;
    Ok(Command::Geospatial {
        run,
        selection: selection.unwrap_or(Selection::Page(1)),
    })
}

/// `set-box` options: page, box name, four rectangle numbers and output path.
fn parse_set_box(args: &[String]) -> Result<Command, Failure> {
    let mut run = Run::default();
    let mut file: Option<PathBuf> = None;
    let mut page: Option<usize> = None;
    let mut box_name: Option<String> = None;
    let mut rect: Vec<f64> = Vec::new();
    let mut out: Option<PathBuf> = None;
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--password" | "-p" => {
                run.password = value(args, index)?.as_bytes().to_vec();
                index += 2;
            }
            "--page" | "-n" => {
                let text = value(args, index)?;
                let number: usize = text.parse().map_err(|_| {
                    Failure::usage(format!("`--page` needs a number, got `{text}`"))
                })?;
                if number == 0 {
                    return Err(Failure::usage("`--page` counts from 1"));
                }
                page = Some(number);
                index += 2;
            }
            "--box" => {
                box_name = Some(value(args, index)?.to_owned());
                index += 2;
            }
            "--rect" => {
                for offset in 1..=4 {
                    let text = value(args, index + offset - 1)?;
                    let number: f64 = text.parse().map_err(|_| {
                        Failure::usage(format!("`--rect` needs four numbers, got `{text}`"))
                    })?;
                    if !number.is_finite() {
                        return Err(Failure::usage("`--rect` numbers must be finite"));
                    }
                    rect.push(number);
                }
                index += 5;
            }
            "--out" => {
                out = Some(PathBuf::from(value(args, index)?));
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
    let page = page.ok_or_else(|| Failure::usage("`set-box` needs `--page <n>`"))?;
    let box_name = box_name.ok_or_else(|| Failure::usage("`set-box` needs `--box <name>`"))?;
    if !matches!(
        box_name.as_str(),
        "media" | "crop" | "trim" | "bleed" | "art"
    ) {
        return Err(Failure::usage(format!(
            "unknown box `{box_name}` (use media, crop, trim, bleed or art)"
        )));
    }
    if rect.len() != 4 {
        return Err(Failure::usage("`set-box` needs `--rect x0 y0 x1 y1`"));
    }
    let out = out.ok_or_else(|| Failure::usage("`set-box` needs `--out <path>`"))?;
    Ok(Command::SetBox {
        run,
        page,
        box_name,
        rect: [rect[0], rect[1], rect[2], rect[3]],
        out,
    })
}

/// `add-page` options: an output path besides the file and password.
fn parse_add_page(args: &[String]) -> Result<Command, Failure> {
    let mut run = Run::default();
    let mut file: Option<PathBuf> = None;
    let mut out: Option<PathBuf> = None;
    let mut content: Option<String> = None;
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
            "--content" => {
                content = Some(value(args, index)?.to_owned());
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
    let out = out.ok_or_else(|| Failure::usage("`add-page` needs `--out <path>`"))?;
    Ok(Command::AddPage { run, content, out })
}

fn parse_transparency(args: &[String]) -> Result<Command, Failure> {
    let (run, selection) = options(args, true, false)?;
    Ok(Command::Transparency {
        run,
        selection: selection.unwrap_or(Selection::Page(1)),
    })
}

/// `remove-page` options: one page and an output path.
fn parse_remove_page(args: &[String]) -> Result<Command, Failure> {
    let mut run = Run::default();
    let mut file: Option<PathBuf> = None;
    let mut page: Option<usize> = None;
    let mut out: Option<PathBuf> = None;
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--password" | "-p" => {
                run.password = value(args, index)?.as_bytes().to_vec();
                index += 2;
            }
            "--page" | "-n" => {
                let text = value(args, index)?;
                let number: usize = text.parse().map_err(|_| {
                    Failure::usage(format!("`--page` needs a number, got `{text}`"))
                })?;
                if number == 0 {
                    return Err(Failure::usage("`--page` counts from 1"));
                }
                page = Some(number);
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
                if file.is_some() {
                    return Err(Failure::usage("only one file may be given"));
                }
                file = Some(PathBuf::from(value));
                index += 1;
            }
        }
    }
    run.file = file.ok_or_else(|| Failure::usage("missing <file>"))?;
    let page = page.ok_or_else(|| Failure::usage("`remove-page` needs `--page <n>`"))?;
    let out = out.ok_or_else(|| Failure::usage("`remove-page` needs `--out <path>`"))?;
    Ok(Command::RemovePage { run, page, out })
}

fn parse_page_boxes(args: &[String]) -> Result<Command, Failure> {
    let (run, selection) = options(args, true, false)?;
    Ok(Command::PageBoxes {
        run,
        selection: selection.unwrap_or(Selection::Page(1)),
    })
}

fn parse_measurements(args: &[String]) -> Result<Command, Failure> {
    let (run, selection) = options(args, true, false)?;
    Ok(Command::Measurements {
        run,
        selection: selection.unwrap_or(Selection::Page(1)),
    })
}

/// `set-metadata` options: an XMP file and an output path.
fn parse_set_metadata(args: &[String]) -> Result<Command, Failure> {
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

fn parse_associated_file_data(args: &[String]) -> Result<Command, Failure> {
    let mut run = Run::default();
    let mut file: Option<PathBuf> = None;
    let mut index = 0_usize;
    let mut out: Option<PathBuf> = None;
    let mut at = 0;
    while at < args.len() {
        match args[at].as_str() {
            "--password" | "-p" => {
                run.password = value(args, at)?.as_bytes().to_vec();
                at += 2;
            }
            "--json" => {
                run.json = true;
                at += 1;
            }
            "--index" => {
                let text = value(args, at)?;
                index = text.parse().map_err(|_| {
                    Failure::usage(format!("`--index` needs a number, got `{text}`"))
                })?;
                at += 2;
            }
            "--out" => {
                out = Some(PathBuf::from(value(args, at)?));
                at += 2;
            }
            option if option.starts_with('-') => {
                return Err(Failure::usage(format!("unknown option `{option}`")));
            }
            value => {
                if file.is_some() {
                    return Err(Failure::usage("only one file may be given"));
                }
                file = Some(PathBuf::from(value));
                at += 1;
            }
        }
    }
    run.file = file.ok_or_else(|| Failure::usage("missing <file>"))?;
    let out = out.ok_or_else(|| Failure::usage("`associated-file-data` needs `--out <path>`"))?;
    Ok(Command::AssociatedFileData { run, index, out })
}

fn parse_output_profile(args: &[String]) -> Result<Command, Failure> {
    let mut run = Run::default();
    let mut file: Option<PathBuf> = None;
    let mut index = 0_usize;
    let mut out: Option<PathBuf> = None;
    let mut at = 0;
    while at < args.len() {
        match args[at].as_str() {
            "--password" | "-p" => {
                run.password = value(args, at)?.as_bytes().to_vec();
                at += 2;
            }
            "--json" => {
                run.json = true;
                at += 1;
            }
            "--index" => {
                let text = value(args, at)?;
                index = text.parse().map_err(|_| {
                    Failure::usage(format!("`--index` needs a number, got `{text}`"))
                })?;
                at += 2;
            }
            "--out" => {
                out = Some(PathBuf::from(value(args, at)?));
                at += 2;
            }
            option if option.starts_with('-') => {
                return Err(Failure::usage(format!("unknown option `{option}`")));
            }
            value => {
                if file.is_some() {
                    return Err(Failure::usage("only one file may be given"));
                }
                file = Some(PathBuf::from(value));
                at += 1;
            }
        }
    }
    run.file = file.ok_or_else(|| Failure::usage("missing <file>"))?;
    let out = out.ok_or_else(|| Failure::usage("`output-profile` needs `--out <path>`"))?;
    Ok(Command::OutputProfile { run, index, out })
}

fn parse_pieces(args: &[String]) -> Result<Command, Failure> {
    let (run, selection) = options(args, true, false)?;
    Ok(Command::Pieces {
        run,
        selection: selection.unwrap_or(Selection::Page(1)),
    })
}

/// `set-info` options: any subset of the standard `/Info` fields.
fn parse_set_info(args: &[String]) -> Result<Command, Failure> {
    let mut run = Run::default();
    let mut info = pdf2::DocumentInfo::default();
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
    Ok(Command::SetInfo { run, info, out })
}

fn parse_page_rotation(args: &[String]) -> Result<Command, Failure> {
    let (run, selection) = options(args, true, false)?;
    Ok(Command::PageRotation {
        run,
        selection: selection.unwrap_or(Selection::Page(1)),
    })
}

fn parse_text(args: &[String]) -> Result<Command, Failure> {
    let (run, selection) = options(args, true, false)?;
    Ok(Command::Text {
        run,
        selection: selection.unwrap_or(Selection::Page(1)),
    })
}

fn parse_spans(args: &[String]) -> Result<Command, Failure> {
    let (run, selection) = options(args, true, false)?;
    Ok(Command::Spans {
        run,
        selection: selection.unwrap_or(Selection::Page(1)),
    })
}

fn parse_glyphs(args: &[String]) -> Result<Command, Failure> {
    let (run, selection) = options(args, true, false)?;
    Ok(Command::Glyphs {
        run,
        selection: selection.unwrap_or(Selection::Page(1)),
    })
}

/// Shared option loop. Returns the run options and, when `allow_selection` is
/// true, the page selection the command line asked for. `allow_strict` admits
/// `--strict`, which only `check` honours.
fn options(
    args: &[String],
    allow_selection: bool,
    allow_strict: bool,
) -> Result<(Run, Option<Selection>), Failure> {
    let mut run = Run::default();
    let mut file: Option<PathBuf> = None;
    let mut page: Option<usize> = None;
    let mut all = false;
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
            "--strict" if allow_strict => {
                run.strict = true;
                index += 1;
            }
            "--profile" if allow_strict => {
                run.profile = Some(value(args, index)?.to_ascii_lowercase());
                index += 2;
            }
            "--page" | "-n" if allow_selection => {
                let text = value(args, index)?;
                let number: usize = text.parse().map_err(|_| {
                    Failure::usage(format!("`--page` needs a number, got `{text}`"))
                })?;
                if number == 0 {
                    return Err(Failure::usage("`--page` counts from 1"));
                }
                page = Some(number);
                index += 2;
            }
            "--all" | "-a" if allow_selection => {
                all = true;
                index += 1;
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
    if all && page.is_some() {
        return Err(Failure::usage("`--page` and `--all` cannot be combined"));
    }
    let selection = if all {
        Some(Selection::All)
    } else {
        page.map(Selection::Page)
    };
    Ok((run, selection))
}

fn value(args: &[String], index: usize) -> Result<&str, Failure> {
    args.get(index + 1)
        .map(String::as_str)
        .ok_or_else(|| Failure::usage(format!("`{}` needs a value", args[index])))
}

#[cfg(test)]
mod tests {
    use super::{Command, Failure, Run, Selection, parse};
    use std::path::PathBuf;

    fn args(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| value.to_string()).collect()
    }

    fn run(file: &str) -> Run {
        Run {
            file: PathBuf::from(file),
            password: Vec::new(),
            json: false,
            strict: false,
            profile: None,
        }
    }

    #[test]
    fn help_and_version_are_flags() {
        assert_eq!(parse(&args(&["--help"])), Ok(Command::Help));
        assert_eq!(parse(&args(&["-h"])), Ok(Command::Help));
        assert_eq!(parse(&args(&["help"])), Ok(Command::Help));
        assert_eq!(parse(&args(&["--version"])), Ok(Command::Version));
        assert_eq!(parse(&args(&["-V"])), Ok(Command::Version));
    }

    #[test]
    fn every_command_takes_a_file_password_and_json() {
        for name in ["info", "pages", "check"] {
            let parsed = parse(&args(&[name, "a.pdf", "--password", "pw", "--json"]));
            let Ok(command) = parsed else {
                panic!("{name} did not parse: {parsed:?}");
            };
            let expected = Run {
                file: PathBuf::from("a.pdf"),
                password: b"pw".to_vec(),
                json: true,
                strict: false,
                profile: None,
            };
            let actual = match command {
                Command::Info(run) | Command::Pages(run) => run,
                Command::Check { run, .. } => run,
                other => panic!("{name} parsed as {other:?}"),
            };
            assert_eq!(actual, expected);
        }
    }

    #[test]
    fn strict_is_only_a_check_option() {
        let parsed = parse(&args(&["check", "a.pdf", "--strict"])).expect("check --strict");
        match parsed {
            Command::Check { run, strict } => {
                assert!(strict, "--strict was parsed");
                assert!(run.strict, "the flag is recorded on the run options");
            }
            other => panic!("check parsed as {other:?}"),
        }
        // Every other command refuses it rather than ignoring it.
        for name in ["info", "pages", "text"] {
            match parse(&args(&[name, "a.pdf", "--strict"])) {
                Err(Failure::Usage(_)) => {}
                other => panic!("{name} accepted --strict: {other:?}"),
            }
        }
    }

    #[test]
    fn text_defaults_to_the_first_page() {
        assert_eq!(
            parse(&args(&["text", "a.pdf"])),
            Ok(Command::Text {
                run: run("a.pdf"),
                selection: Selection::Page(1)
            })
        );
        assert_eq!(
            parse(&args(&["text", "a.pdf", "--page", "3"])),
            Ok(Command::Text {
                run: run("a.pdf"),
                selection: Selection::Page(3)
            })
        );
        assert_eq!(
            parse(&args(&["text", "a.pdf", "--all"])),
            Ok(Command::Text {
                run: run("a.pdf"),
                selection: Selection::All
            })
        );
    }

    #[test]
    fn usage_errors_are_rejected() {
        let cases: &[&[&str]] = &[
            &[],
            &["frobnicate"],
            &["info"],
            &["info", "a.pdf", "b.pdf"],
            &["info", "a.pdf", "--password"],
            &["info", "a.pdf", "--nope"],
            &["text", "a.pdf", "--page", "0"],
            &["text", "a.pdf", "--page", "x"],
            &["text", "a.pdf", "--all", "--page", "2"],
            &["info", "a.pdf", "--page", "2"],
            &["info", "a.pdf", "--all"],
        ];
        for case in cases {
            match parse(&args(case)) {
                Err(Failure::Usage(_)) => {}
                other => panic!("{case:?} parsed as {other:?}"),
            }
        }
    }

    #[test]
    fn exit_codes_distinguish_usage_from_input() {
        assert_eq!(Failure::usage("x").exit_code(), 1);
        assert_eq!(Failure::input("x").exit_code(), 2);
    }
}
