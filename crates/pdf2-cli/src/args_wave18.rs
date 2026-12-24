//! Command-line parsers for the wave 18 authoring commands: path annotations,
//! cross-document page import and catalog version authoring.

use std::path::PathBuf;

use crate::args::{Command, Failure, Run, value};
use crate::args_annotations::page_value;

/// A parsed wave 18 command.
#[derive(Debug, Clone, PartialEq)]
pub enum Wave18Command {
    /// Adding an Ink, Polygon or Polyline annotation.
    AddPathAnnotation(AddPathAnnotation),
    /// Copying a page from another PDF.
    ImportPage(ImportPage),
    /// Setting or clearing the catalog `/Version` name.
    SetCatalogVersion {
        /// Shared run options.
        run: Run,
        /// The `/Version` name, or `None` to remove the entry.
        version: Option<String>,
        /// Where to write the updated document.
        out: PathBuf,
    },
}

const NAMES: &[&str] = &[
    "add-path-annotation",
    "import-page",
    "set-catalog-version",
    "clear-catalog-version",
];

/// Whether `name` is one of the wave 18 commands.
pub(crate) fn is_command(name: &str) -> bool {
    NAMES.contains(&name)
}

/// Parse the arguments following one of the wave 18 commands.
pub(crate) fn parse(name: &str, args: &[String]) -> Result<Command, Failure> {
    let command = match name {
        "add-path-annotation" => Wave18Command::AddPathAnnotation(parse_add_path_annotation(args)?),
        "import-page" => Wave18Command::ImportPage(parse_import_page(args)?),
        "set-catalog-version" => parse_set_catalog_version(args)?,
        "clear-catalog-version" => parse_clear_catalog_version(args)?,
        _ => return Err(Failure::usage(format!("unknown command `{name}`"))),
    };
    Ok(Command::Wave18(command))
}

/// Path annotation subtype authored by `add-path-annotation`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PathKind {
    /// `/Ink` freehand strokes.
    Ink,
    /// Closed `/Polygon`.
    Polygon,
    /// Open `/Polyline`.
    Polyline,
}

impl PathKind {
    /// Parse the `--kind` value.
    pub fn parse(text: &str) -> Option<Self> {
        match text {
            "ink" => Some(Self::Ink),
            "polygon" => Some(Self::Polygon),
            "polyline" => Some(Self::Polyline),
            _ => None,
        }
    }

    /// The PDF `/Subtype` written for this kind.
    pub fn subtype(self) -> &'static str {
        match self {
            Self::Ink => "Ink",
            Self::Polygon => "Polygon",
            Self::Polyline => "Polyline",
        }
    }
}

/// A parsed `add-path-annotation` command.
#[derive(Debug, Clone, PartialEq)]
pub struct AddPathAnnotation {
    /// Shared run options.
    pub run: Run,
    /// Page to annotate, numbered from 1.
    pub page: usize,
    /// Which subtype to add.
    pub kind: PathKind,
    /// One or more strokes/paths of page-space points.
    pub paths: Vec<Vec<(f64, f64)>>,
    /// Stroke colour components in `0..=1`.
    pub color: [f64; 3],
    /// Optional fill colour for a polygon.
    pub interior_color: Option<[f64; 3]>,
    /// Stroke width in page units.
    pub width: f64,
    /// Where to write the updated document.
    pub out: PathBuf,
}

/// A parsed `import-page` command.
#[derive(Debug, Clone, PartialEq)]
pub struct ImportPage {
    /// Target file run options.
    pub run: Run,
    /// Source document path.
    pub source: PathBuf,
    /// Password for the source document, if encrypted.
    pub source_password: Vec<u8>,
    /// Source page to copy, numbered from 1.
    pub page: usize,
    /// Insertion position, numbered from 1, before which to insert; `None`
    /// appends to the end of the target document.
    pub position: Option<usize>,
    /// Where to write the updated document.
    pub out: PathBuf,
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

/// Parse `"x,y x,y; x,y"` into strokes of `(x, y)` points.
fn parse_points(text: &str) -> Result<Vec<Vec<(f64, f64)>>, Failure> {
    let mut paths = Vec::new();
    for segment in text.split(';') {
        let trimmed = segment.trim();
        if trimmed.is_empty() {
            continue;
        }
        let mut path = Vec::new();
        for pair in trimmed.split_whitespace() {
            let (x, y) = pair.split_once(',').ok_or_else(|| {
                Failure::usage(format!("`--points` entries must be `x,y`, got `{pair}`"))
            })?;
            let x: f64 = x
                .parse()
                .map_err(|_| Failure::usage(format!("`--points` x must be a number, got `{x}`")))?;
            let y: f64 = y
                .parse()
                .map_err(|_| Failure::usage(format!("`--points` y must be a number, got `{y}`")))?;
            if !x.is_finite() || !y.is_finite() {
                return Err(Failure::usage("`--points` coordinates must be finite"));
            }
            path.push((x, y));
        }
        paths.push(path);
    }
    if paths.is_empty() {
        return Err(Failure::usage("`--points` needs at least one path"));
    }
    Ok(paths)
}

/// Parse the arguments following `add-path-annotation`.
fn parse_add_path_annotation(args: &[String]) -> Result<AddPathAnnotation, Failure> {
    let mut run = Run::default();
    let mut file: Option<PathBuf> = None;
    let mut page: Option<usize> = None;
    let mut kind: Option<PathKind> = None;
    let mut paths: Option<Vec<Vec<(f64, f64)>>> = None;
    let mut color_value = [0.0, 0.0, 0.0];
    let mut interior_color = None;
    let mut width: f64 = 1.0;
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
            "--page" | "-n" => {
                page = Some(page_value(args, index, "--page")?);
                index += 2;
            }
            "--kind" => {
                let text = value(args, index)?;
                kind = Some(PathKind::parse(text).ok_or_else(|| {
                    Failure::usage(format!(
                        "unknown path annotation kind `{text}` (use ink, polygon or polyline)"
                    ))
                })?);
                index += 2;
            }
            "--points" => {
                paths = Some(parse_points(value(args, index)?)?);
                index += 2;
            }
            "--color" => {
                color_value = color(args, index, "--color")?;
                index += 4;
            }
            "--interior-color" => {
                interior_color = Some(color(args, index, "--interior-color")?);
                index += 4;
            }
            "--width" => {
                let text = value(args, index)?;
                width = text.parse().map_err(|_| {
                    Failure::usage(format!("`--width` needs a number, got `{text}`"))
                })?;
                if !width.is_finite() || width <= 0.0 {
                    return Err(Failure::usage("`--width` must be positive"));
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
    let page = page.ok_or_else(|| Failure::usage("`add-path-annotation` needs `--page <n>`"))?;
    let kind = kind.ok_or_else(|| {
        Failure::usage("`add-path-annotation` needs `--kind <ink|polygon|polyline>`")
    })?;
    let paths =
        paths.ok_or_else(|| Failure::usage("`add-path-annotation` needs `--points <x,y ...>`"))?;
    let out = out.ok_or_else(|| Failure::usage("`add-path-annotation` needs `--out <path>`"))?;
    Ok(AddPathAnnotation {
        run,
        page,
        kind,
        paths,
        color: color_value,
        interior_color,
        width,
        out,
    })
}

/// Parse the arguments following `import-page`.
fn parse_import_page(args: &[String]) -> Result<ImportPage, Failure> {
    let mut run = Run::default();
    let mut file: Option<PathBuf> = None;
    let mut source: Option<PathBuf> = None;
    let mut source_password = Vec::new();
    let mut page: Option<usize> = None;
    let mut position: Option<usize> = None;
    let mut out: Option<PathBuf> = None;
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--password" | "-p" => {
                run.password = value(args, index)?.as_bytes().to_vec();
                index += 2;
            }
            "--source-password" => {
                source_password = value(args, index)?.as_bytes().to_vec();
                index += 2;
            }
            "--from" => {
                source = Some(PathBuf::from(value(args, index)?));
                index += 2;
            }
            "--page" | "-n" => {
                page = Some(page_value(args, index, "--page")?);
                index += 2;
            }
            "--at" => {
                position = Some(page_value(args, index, "--at")?);
                index += 2;
            }
            "--out" => {
                out = Some(PathBuf::from(value(args, index)?));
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
                if file.is_some() {
                    return Err(Failure::usage("only one target file may be given"));
                }
                file = Some(PathBuf::from(value));
                index += 1;
            }
        }
    }
    run.file = file.ok_or_else(|| Failure::usage("missing <target-file>"))?;
    let source = source.ok_or_else(|| Failure::usage("`import-page` needs `--from <source>`"))?;
    let page = page.ok_or_else(|| Failure::usage("`import-page` needs `--page <n>`"))?;
    let out = out.ok_or_else(|| Failure::usage("`import-page` needs `--out <path>`"))?;
    Ok(ImportPage {
        run,
        source,
        source_password,
        page,
        position,
        out,
    })
}

/// Parse `set-catalog-version <file> <version> --out <path>`.
fn parse_set_catalog_version(args: &[String]) -> Result<Wave18Command, Failure> {
    let mut run = Run::default();
    let mut out: Option<PathBuf> = None;
    let mut positional = Vec::new();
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
        return Err(Failure::usage(
            "`set-catalog-version` needs <file> <version>",
        ));
    }
    let out = out.ok_or_else(|| Failure::usage("`set-catalog-version` needs `--out <path>`"))?;
    run.file = PathBuf::from(positional.remove(0));
    let version = positional.remove(0);
    Ok(Wave18Command::SetCatalogVersion {
        run,
        version: Some(version),
        out,
    })
}

/// Parse `clear-catalog-version <file> --out <path>`.
fn parse_clear_catalog_version(args: &[String]) -> Result<Wave18Command, Failure> {
    let mut run = Run::default();
    let mut out: Option<PathBuf> = None;
    let mut positional = Vec::new();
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
            option if option.starts_with('-') => {
                return Err(Failure::usage(format!("unknown option `{option}`")));
            }
            value => {
                positional.push(value.to_owned());
                index += 1;
            }
        }
    }
    if positional.len() != 1 {
        return Err(Failure::usage("`clear-catalog-version` needs <file>"));
    }
    let out = out.ok_or_else(|| Failure::usage("`clear-catalog-version` needs `--out <path>`"))?;
    run.file = PathBuf::from(positional.remove(0));
    Ok(Wave18Command::SetCatalogVersion {
        run,
        version: None,
        out,
    })
}
