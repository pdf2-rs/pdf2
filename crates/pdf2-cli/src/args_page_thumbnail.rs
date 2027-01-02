//! Command-line parsing and execution for `page-thumbnail`,
//! `set-page-thumbnail` and `clear-page-thumbnail`.

use std::path::{Path, PathBuf};

use pdf2::{MAX_THUMBNAIL_DIMENSION, MutableDocument};

use crate::args::{Failure, Run, value};
use crate::authoring_edit::save_and_write;
use crate::commands::{at, display, open, option_json, path_text};
use crate::json;
use crate::term;

const NAMES: &[&str] = &[
    "page-thumbnail",
    "set-page-thumbnail",
    "clear-page-thumbnail",
];

/// A parsed page thumbnail command.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum PageThumbnailCommand {
    /// `page-thumbnail`: read metadata or extract the payload to `--out`.
    Read {
        /// Shared run options.
        run: Run,
        /// Zero-based page index.
        page: usize,
        /// Where to write the decoded/terminal codec payload.
        out: Option<PathBuf>,
    },
    /// `set-page-thumbnail`: author a Flate `/DeviceRGB` thumbnail.
    Set {
        /// Shared run options.
        run: Run,
        /// Zero-based page index.
        page: usize,
        /// Thumbnail width in samples.
        width: u32,
        /// Thumbnail height in samples.
        height: u32,
        /// Raw RGB8 file.
        rgb: PathBuf,
        /// Where to write the updated document.
        out: PathBuf,
    },
    /// `clear-page-thumbnail`: remove the page `/Thumb` entry.
    Clear {
        /// Shared run options.
        run: Run,
        /// Zero-based page index.
        page: usize,
        /// Where to write the updated document.
        out: PathBuf,
    },
}

/// Whether `name` is one of the page thumbnail commands.
pub(crate) fn is_command(name: &str) -> bool {
    NAMES.contains(&name)
}

fn dimension(text: &str, option: &str) -> Result<u32, Failure> {
    let parsed: u32 = text.parse().map_err(|_| {
        Failure::usage(format!(
            "`{option}` needs a positive integer up to {MAX_THUMBNAIL_DIMENSION}, got `{text}`"
        ))
    })?;
    if parsed == 0 || parsed > MAX_THUMBNAIL_DIMENSION {
        return Err(Failure::usage(format!(
            "`{option}` needs a positive integer up to {MAX_THUMBNAIL_DIMENSION}, got `{text}`"
        )));
    }
    Ok(parsed)
}

/// Parse the arguments following one of the page thumbnail commands.
pub(crate) fn parse(name: &str, args: &[String]) -> Result<PageThumbnailCommand, Failure> {
    let mut run = Run::default();
    let mut out: Option<PathBuf> = None;
    let mut page: Option<usize> = None;
    let mut width: Option<u32> = None;
    let mut height: Option<u32> = None;
    let mut rgb: Option<PathBuf> = None;
    let mut files: Vec<PathBuf> = Vec::new();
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
            "--page" | "-n" => {
                let text = value(args, index)?;
                let number: usize = text.parse().map_err(|_| {
                    Failure::usage(format!("`--page` needs a number, got `{text}`"))
                })?;
                if number == 0 {
                    return Err(Failure::usage("`--page` counts from 1"));
                }
                page = Some(number - 1);
                index += 2;
            }
            "--width" => {
                width = Some(dimension(value(args, index)?, "--width")?);
                index += 2;
            }
            "--height" => {
                height = Some(dimension(value(args, index)?, "--height")?);
                index += 2;
            }
            "--rgb" | "--rgb-file" => {
                if rgb.is_some() {
                    return Err(Failure::usage("`--rgb-file` may only be given once"));
                }
                rgb = Some(PathBuf::from(value(args, index)?));
                index += 2;
            }
            option if option.starts_with('-') => {
                return Err(Failure::usage(format!("unknown option `{option}`")));
            }
            value => {
                files.push(PathBuf::from(value));
                index += 1;
            }
        }
    }
    let mut files = files.into_iter();
    let file = files
        .next()
        .ok_or_else(|| Failure::usage("missing <file>"))?;
    let positional_rgb = files.next();
    if files.next().is_some() {
        return Err(Failure::usage("too many file arguments"));
    }
    let page = page.ok_or_else(|| Failure::usage(format!("`{name}` needs `--page <n>`")))?;
    let out_required = || {
        out.clone()
            .ok_or_else(|| Failure::usage(format!("`{name}` needs `--out <path>`")))
    };
    run.file = file;
    match name {
        "page-thumbnail" => {
            if width.is_some() || height.is_some() || rgb.is_some() || positional_rgb.is_some() {
                return Err(Failure::usage(
                    "`page-thumbnail` takes only <file> and --page <n>",
                ));
            }
            Ok(PageThumbnailCommand::Read { run, page, out })
        }
        "set-page-thumbnail" => {
            if rgb.is_some() && positional_rgb.is_some() {
                return Err(Failure::usage(
                    "`set-page-thumbnail` takes one RGB file, not two",
                ));
            }
            let rgb = rgb.or(positional_rgb).ok_or_else(|| {
                Failure::usage(
                    "`set-page-thumbnail` needs <rgb-file> (raw RGB8 bytes) and --width/--height",
                )
            })?;
            let width =
                width.ok_or_else(|| Failure::usage("`set-page-thumbnail` needs --width <n>"))?;
            let height =
                height.ok_or_else(|| Failure::usage("`set-page-thumbnail` needs --height <n>"))?;
            Ok(PageThumbnailCommand::Set {
                run,
                page,
                width,
                height,
                rgb,
                out: out_required()?,
            })
        }
        "clear-page-thumbnail" => {
            if width.is_some() || height.is_some() || rgb.is_some() || positional_rgb.is_some() {
                return Err(Failure::usage(
                    "`clear-page-thumbnail` takes only <file> and --page <n>",
                ));
            }
            Ok(PageThumbnailCommand::Clear {
                run,
                page,
                out: out_required()?,
            })
        }
        other => Err(Failure::usage(format!("unknown command `{other}`"))),
    }
}

/// Run one parsed page thumbnail command.
pub(crate) fn run(command: &PageThumbnailCommand) -> Result<(), Failure> {
    match command {
        PageThumbnailCommand::Read { run, page, out } => read(run, *page, out.as_deref()),
        PageThumbnailCommand::Set {
            run,
            page,
            width,
            height,
            rgb,
            out,
        } => set(run, *page, *width, *height, rgb, out),
        PageThumbnailCommand::Clear { run, page, out } => clear(run, *page, out),
    }
}

fn read(run: &Run, page: usize, out: Option<&Path>) -> Result<(), Failure> {
    let document = open(run)?;
    let thumbnail = document
        .page_thumbnail(page)
        .map_err(|error| at(run, error))?;
    if let Some(path) = out {
        let Some(thumbnail) = &thumbnail else {
            return Err(Failure::input(format!(
                "{}: page {} has no thumbnail",
                display(run),
                page + 1
            )));
        };
        std::fs::write(path, &thumbnail.data).map_err(|error| {
            Failure::input(format!("{}: {}: {error}", display(run), path_text(path)))
        })?;
        println!("wrote {} ({} bytes)", path_text(path), thumbnail.data.len());
        return Ok(());
    }
    if run.json {
        let Some(thumbnail) = &thumbnail else {
            println!(
                "{{\"file\":{},\"page\":{},\"hasPageThumbnail\":false,\"bytes\":0}}",
                json::string(&display(run)),
                page + 1
            );
            return Ok(());
        };
        let bits = thumbnail
            .bits_per_component
            .map_or_else(|| "null".to_owned(), |value| value.to_string());
        let filters = thumbnail
            .filters
            .iter()
            .map(|filter| json::string(filter))
            .collect::<Vec<_>>()
            .join(",");
        println!(
            "{{\"file\":{},\"page\":{},\"hasPageThumbnail\":true,\"width\":{},\"height\":{},\"bitsPerComponent\":{bits},\"colorSpace\":{},\"filters\":[{filters}],\"bytes\":{}}}",
            json::string(&display(run)),
            page + 1,
            thumbnail.width,
            thumbnail.height,
            option_json(thumbnail.color_space.as_deref()),
            thumbnail.data.len()
        );
    } else {
        let Some(thumbnail) = &thumbnail else {
            println!("none");
            return Ok(());
        };
        let filters = if thumbnail.filters.is_empty() {
            "none".to_owned()
        } else {
            thumbnail.filters.join(",")
        };
        println!("width: {}", thumbnail.width);
        println!("height: {}", thumbnail.height);
        if let Some(bits) = thumbnail.bits_per_component {
            println!("bits per component: {bits}");
        }
        if let Some(space) = &thumbnail.color_space {
            println!("color space: {}", term::safe(space));
        }
        println!("filters: {}", term::safe(&filters));
        println!("bytes: {}", thumbnail.data.len());
    }
    Ok(())
}

fn set(
    run: &Run,
    page: usize,
    width: u32,
    height: u32,
    rgb: &Path,
    out: &Path,
) -> Result<(), Failure> {
    let bytes = std::fs::read(rgb)
        .map_err(|error| Failure::input(format!("{}: {error}", path_text(rgb))))?;
    let mut edit = MutableDocument::new(open(run)?);
    edit.set_page_thumbnail(page, width, height, &bytes)
        .map_err(|error| at(run, error))?;
    save_and_write(&edit, run, out)?;
    if run.json {
        println!(
            "{{\"file\":{},\"out\":{},\"page\":{},\"width\":{width},\"height\":{height},\"bytes\":{}}}",
            json::string(&display(run)),
            json::string(&path_text(out)),
            page + 1,
            bytes.len()
        );
    } else {
        println!(
            "wrote {}: page {} thumbnail set ({width}x{height}, {} bytes)",
            path_text(out),
            page + 1,
            bytes.len()
        );
    }
    Ok(())
}

fn clear(run: &Run, page: usize, out: &Path) -> Result<(), Failure> {
    let mut edit = MutableDocument::new(open(run)?);
    edit.clear_page_thumbnail(page)
        .map_err(|error| at(run, error))?;
    save_and_write(&edit, run, out)?;
    if run.json {
        println!(
            "{{\"file\":{},\"out\":{},\"page\":{}}}",
            json::string(&display(run)),
            json::string(&path_text(out)),
            page + 1
        );
    } else {
        println!(
            "wrote {}: page {} thumbnail cleared",
            path_text(out),
            page + 1
        );
    }
    Ok(())
}
