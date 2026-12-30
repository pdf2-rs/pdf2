//! Command-line parsers for the annotation-authoring commands.

use std::path::PathBuf;

use crate::args::{Command, Failure, Run, Selection, value};

mod values;
pub(crate) use values::{check_rect, page_value, rect_value, xyz_value};
use values::{color_value, icon_value, opacity_value};

/// Annotation subtype authored by `add-annotation`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnnotationKind {
    /// `/Highlight` markup.
    Highlight,
    /// `/Underline` markup.
    Underline,
    /// `/StrikeOut` markup.
    StrikeOut,
    /// Sticky-note `/Text` annotation.
    Text,
    /// `/FreeText` annotation.
    FreeText,
    /// `/Square` shape.
    Square,
    /// `/Circle` shape.
    Circle,
    /// `/Line` annotation.
    Line,
    /// `/Squiggly` markup annotation.
    Squiggly,
    /// `/Caret` annotation.
    Caret,
    /// `/Redact` annotation.
    Redact,
    /// `/Popup` annotation linked to a parent annotation.
    Popup,
    /// `/Watermark` annotation with `/FixedPrint` and a generated appearance.
    Watermark,
}

impl AnnotationKind {
    /// Parse the `--kind` value.
    pub fn parse(text: &str) -> Option<Self> {
        match text {
            "highlight" => Some(Self::Highlight),
            "underline" => Some(Self::Underline),
            "strikeout" => Some(Self::StrikeOut),
            "text" => Some(Self::Text),
            "freetext" => Some(Self::FreeText),
            "square" => Some(Self::Square),
            "circle" => Some(Self::Circle),
            "line" => Some(Self::Line),
            "squiggly" => Some(Self::Squiggly),
            "caret" => Some(Self::Caret),
            "redact" => Some(Self::Redact),
            "popup" => Some(Self::Popup),
            "watermark" => Some(Self::Watermark),
            _ => None,
        }
    }

    /// The PDF `/Subtype` name written for this kind.
    pub fn subtype(self) -> &'static str {
        match self {
            Self::Highlight => "Highlight",
            Self::Underline => "Underline",
            Self::StrikeOut => "StrikeOut",
            Self::Text => "Text",
            Self::FreeText => "FreeText",
            Self::Square => "Square",
            Self::Circle => "Circle",
            Self::Line => "Line",
            Self::Squiggly => "Squiggly",
            Self::Caret => "Caret",
            Self::Redact => "Redact",
            Self::Popup => "Popup",
            Self::Watermark => "Watermark",
        }
    }
}

/// A parsed `add-annotation` command.
#[derive(Debug, Clone, PartialEq)]
pub struct AddAnnotation {
    /// Shared run options.
    pub run: Run,
    /// Page to annotate, numbered from 1.
    pub page: usize,
    /// Which subtype to add.
    pub kind: AnnotationKind,
    /// Rectangle (or line endpoints) `x0 y0 x1 y1`.
    pub rect: [f64; 4],
    /// Optional `/Contents` text.
    pub contents: Option<String>,
    /// Optional `/Name` standard icon for a `/Text` annotation.
    pub icon: Option<String>,
    /// Whether a `/Text` annotation or `/Popup` starts open (`/Open true`).
    pub open: bool,
    /// One-based position of the parent annotation for `--kind popup`.
    pub parent: Option<usize>,
    /// Optional `/C` colour components in `0..=1`.
    pub color: Option<[f64; 3]>,
    /// Optional `/T` title.
    pub title: Option<String>,
    /// Optional `/Subj` subject.
    pub subject: Option<String>,
    /// Optional `/CA` constant opacity in `0..=1`.
    pub opacity: Option<f64>,
    /// Optional `/NM` unique name.
    pub unique_name: Option<String>,
    /// Optional `/M` modification date (PDF date string).
    pub modified: Option<String>,
    /// Optional `/CreationDate` creation date (PDF date string).
    pub created: Option<String>,
    /// Optional `/BM` blend mode name.
    pub blend_mode: Option<String>,
    /// Optional `/IC` interior colour components in `0..=1`.
    pub interior_color: Option<[f64; 3]>,
    /// Optional `/BS /S` border style (`S`, `D`, `B`, `I` or `U`).
    pub border_style: Option<String>,
    /// Optional `/BS /W` border width.
    pub border_width: Option<f64>,
    /// Where to write the updated document.
    pub out: PathBuf,
}

/// A parsed `remove-annotation` command.
#[derive(Debug, Clone, PartialEq)]
pub struct RemoveAnnotation {
    /// Shared run options.
    pub run: Run,
    /// Page holding the annotation, numbered from 1.
    pub page: usize,
    /// One-based position of the annotation in the page's `/Annots` order.
    pub index: usize,
    /// Where to write the updated document.
    pub out: PathBuf,
}

/// A parsed `clear-annotations` command.
#[derive(Debug, Clone, PartialEq)]
pub struct ClearAnnotations {
    /// Shared run options.
    pub run: Run,
    /// One page or every page.
    pub selection: Selection,
    /// Where to write the updated document.
    pub out: PathBuf,
}

/// `add-annotation` options: page, kind, rect, property flags and output.
pub(crate) fn parse_add_annotation(args: &[String]) -> Result<Command, Failure> {
    let mut run = Run::default();
    let mut file: Option<PathBuf> = None;
    let mut page: Option<usize> = None;
    let mut kind: Option<AnnotationKind> = None;
    let mut rect: Option<[f64; 4]> = None;
    let mut contents: Option<String> = None;
    let mut icon: Option<String> = None;
    let mut open = false;
    let mut parent: Option<usize> = None;
    let mut color: Option<[f64; 3]> = None;
    let mut title: Option<String> = None;
    let mut subject: Option<String> = None;
    let mut opacity: Option<f64> = None;
    let mut unique_name: Option<String> = None;
    let mut modified: Option<String> = None;
    let mut created: Option<String> = None;
    let mut blend_mode: Option<String> = None;
    let mut interior_color: Option<[f64; 3]> = None;
    let mut border_style: Option<String> = None;
    let mut border_width: Option<f64> = None;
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
                kind = Some(AnnotationKind::parse(text).ok_or_else(|| {
                    Failure::usage(format!(
                        "unknown annotation kind `{text}` (use highlight, underline, strikeout, \
                             text, freetext, square, circle, line, squiggly, caret, redact, popup \
                             or watermark)"
                    ))
                })?);
                index += 2;
            }
            "--rect" => {
                rect = Some(rect_value(args, index)?);
                index += 5;
            }
            "--contents" => {
                contents = Some(value(args, index)?.to_owned());
                index += 2;
            }
            "--icon" => {
                icon = Some(icon_value(args, index)?);
                index += 2;
            }
            "--open" => {
                open = true;
                index += 1;
            }
            "--parent" => {
                let text = value(args, index)?;
                let number: usize = text.parse().map_err(|_| {
                    Failure::usage(format!("`--parent` needs a number, got `{text}`"))
                })?;
                if number == 0 {
                    return Err(Failure::usage("`--parent` counts from 1"));
                }
                parent = Some(number);
                index += 2;
            }
            "--color" => {
                color = Some(color_value(args, index)?);
                index += 4;
            }
            "--title" => {
                title = Some(value(args, index)?.to_owned());
                index += 2;
            }
            "--subject" => {
                subject = Some(value(args, index)?.to_owned());
                index += 2;
            }
            "--opacity" => {
                opacity = Some(opacity_value(args, index)?);
                index += 2;
            }
            "--unique-name" => {
                unique_name = Some(value(args, index)?.to_owned());
                index += 2;
            }
            "--modified" => {
                modified = Some(value(args, index)?.to_owned());
                index += 2;
            }
            "--created" => {
                created = Some(value(args, index)?.to_owned());
                index += 2;
            }
            "--blend-mode" => {
                blend_mode = Some(value(args, index)?.to_owned());
                index += 2;
            }
            "--interior-color" => {
                interior_color = Some(color_value(args, index)?);
                index += 4;
            }
            "--border-style" => {
                let text = value(args, index)?;
                if !pdf2::BORDER_STYLES.contains(&text) {
                    return Err(Failure::usage("`--border-style` must be S, D, B, I or U"));
                }
                border_style = Some(text.to_owned());
                index += 2;
            }
            "--border-width" => {
                let text = value(args, index)?;
                let number: f64 = text.parse().map_err(|_| {
                    Failure::usage(format!("`--border-width` needs a number, got `{text}`"))
                })?;
                if !number.is_finite() || number < 0.0 {
                    return Err(Failure::usage("`--border-width` must be non-negative"));
                }
                border_width = Some(number);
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
    let run = Run {
        file: file.ok_or_else(|| Failure::usage("missing <file>"))?,
        ..run
    };
    let page = page.ok_or_else(|| Failure::usage("`add-annotation` needs `--page <n>`"))?;
    let kind = kind.ok_or_else(|| {
        Failure::usage(
            "`add-annotation` needs `--kind <highlight|underline|strikeout|squiggly|text|freetext|square|circle|line|caret|redact|popup|watermark>`",
        )
    })?;
    let rect = rect.ok_or_else(|| Failure::usage("`add-annotation` needs `--rect x0 y0 x1 y1`"))?;
    check_rect(rect, kind == AnnotationKind::Line)?;
    if icon.is_some() && kind != AnnotationKind::Text {
        return Err(Failure::usage("`--icon` applies only to `--kind text`"));
    }
    if open && !matches!(kind, AnnotationKind::Text | AnnotationKind::Popup) {
        return Err(Failure::usage(
            "`--open` applies only to `--kind text` and `--kind popup`",
        ));
    }
    if kind == AnnotationKind::Popup && parent.is_none() {
        return Err(Failure::usage("`--kind popup` needs `--parent <n>`"));
    }
    if parent.is_some() && kind != AnnotationKind::Popup {
        return Err(Failure::usage("`--parent` applies only to `--kind popup`"));
    }
    if kind == AnnotationKind::Watermark && contents.is_none() {
        return Err(Failure::usage(
            "`--kind watermark` needs `--contents <text>`",
        ));
    }
    let out = out.ok_or_else(|| Failure::usage("`add-annotation` needs `--out <path>`"))?;
    Ok(Command::AddAnnotation(AddAnnotation {
        run,
        page,
        kind,
        rect,
        contents,
        icon,
        open,
        parent,
        color,
        title,
        subject,
        opacity,
        unique_name,
        modified,
        created,
        blend_mode,
        interior_color,
        border_style,
        border_width,
        out,
    }))
}

/// `remove-annotation` options: page, one-based annotation index and output.
pub(crate) fn parse_remove_annotation(args: &[String]) -> Result<Command, Failure> {
    let mut run = Run::default();
    let mut file: Option<PathBuf> = None;
    let mut page: Option<usize> = None;
    let mut annotation: Option<usize> = None;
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
            "--index" => {
                let text = value(args, index)?;
                let number: usize = text.parse().map_err(|_| {
                    Failure::usage(format!("`--index` needs a number, got `{text}`"))
                })?;
                if number == 0 {
                    return Err(Failure::usage("`--index` counts from 1"));
                }
                annotation = Some(number);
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
    let run = Run {
        file: file.ok_or_else(|| Failure::usage("missing <file>"))?,
        ..run
    };
    let page = page.ok_or_else(|| Failure::usage("`remove-annotation` needs `--page <n>`"))?;
    let index =
        annotation.ok_or_else(|| Failure::usage("`remove-annotation` needs `--index <n>`"))?;
    let out = out.ok_or_else(|| Failure::usage("`remove-annotation` needs `--out <path>`"))?;
    Ok(Command::RemoveAnnotation(RemoveAnnotation {
        run,
        page,
        index,
        out,
    }))
}

/// `clear-annotations` options: one page or `--all`, and output.
pub(crate) fn parse_clear_annotations(args: &[String]) -> Result<Command, Failure> {
    let mut run = Run::default();
    let mut file: Option<PathBuf> = None;
    let mut page: Option<usize> = None;
    let mut all = false;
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
            "--all" | "-a" => {
                all = true;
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
                if file.is_some() {
                    return Err(Failure::usage("only one file may be given"));
                }
                file = Some(PathBuf::from(value));
                index += 1;
            }
        }
    }
    let run = Run {
        file: file.ok_or_else(|| Failure::usage("missing <file>"))?,
        ..run
    };
    if all && page.is_some() {
        return Err(Failure::usage("`--page` and `--all` cannot be combined"));
    }
    let selection = match (page, all) {
        (Some(page), false) => Selection::Page(page),
        (None, true) => Selection::All,
        _ => {
            return Err(Failure::usage(
                "`clear-annotations` needs `--page <n>` or `--all`",
            ));
        }
    };
    let out = out.ok_or_else(|| Failure::usage("`clear-annotations` needs `--out <path>`"))?;
    Ok(Command::ClearAnnotations(ClearAnnotations {
        run,
        selection,
        out,
    }))
}
