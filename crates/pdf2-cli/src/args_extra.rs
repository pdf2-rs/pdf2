//! CLI commands for `/MarkInfo`, structured page-label ranges and page-level
//! XMP metadata.

use std::path::PathBuf;

use pdf2::{MarkInfo, MutableDocument};

use crate::args::{Command, Failure, Run, value};
use crate::authoring_edit::save_and_write;
use crate::commands::{at, display, open, option_json, path_text};
use crate::json;

const NAMES: &[&str] = &[
    "mark-info",
    "set-mark-info",
    "clear-mark-info",
    "page-label-ranges",
    "page-metadata",
    "set-page-metadata",
    "clear-page-metadata",
];

/// A parsed extra CLI command.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Extra {
    MarkInfo(Run),
    SetMarkInfo {
        run: Run,
        info: MarkInfo,
        out: PathBuf,
    },
    ClearMarkInfo {
        run: Run,
        out: PathBuf,
    },
    PageLabelRanges(Run),
    PageMetadata {
        run: Run,
        page: usize,
        out: Option<PathBuf>,
    },
    SetPageMetadata {
        run: Run,
        page: usize,
        xmp: PathBuf,
        out: PathBuf,
    },
    ClearPageMetadata {
        run: Run,
        page: usize,
        out: PathBuf,
    },
    Wave25(crate::args_wave25::Wave25Command),
    PageContent(crate::args_page_content::PageContentCommand),
    PageThumbnail(crate::args_page_thumbnail::PageThumbnailCommand),
    AddTextPage(crate::args_text_page::AddTextPage),
    AddImagePage(crate::args_image_page::AddImagePage),
}

pub(crate) fn is_command(name: &str) -> bool {
    NAMES.contains(&name)
        || crate::args_wave25::is_command(name)
        || crate::args_page_content::is_command(name)
        || crate::args_page_thumbnail::is_command(name)
        || crate::args_text_page::is_command(name)
        || crate::args_image_page::is_command(name)
}

fn bool_value(text: &str) -> Result<bool, Failure> {
    match text {
        "true" => Ok(true),
        "false" => Ok(false),
        other => Err(Failure::usage(format!(
            "expected `true` or `false`, got `{other}`"
        ))),
    }
}

pub(crate) fn parse(name: &str, args: &[String]) -> Result<Command, Failure> {
    if crate::args_page_content::is_command(name) {
        let command = crate::args_page_content::parse(name, args)?;
        return Ok(Command::Extra(Extra::PageContent(command)));
    }
    if crate::args_page_thumbnail::is_command(name) {
        let command = crate::args_page_thumbnail::parse(name, args)?;
        return Ok(Command::Extra(Extra::PageThumbnail(command)));
    }
    if crate::args_wave25::is_command(name) {
        let command = crate::args_wave25::parse(name, args)?;
        return Ok(Command::Extra(Extra::Wave25(command)));
    }
    if crate::args_text_page::is_command(name) {
        return Ok(Command::Extra(Extra::AddTextPage(
            crate::args_text_page::parse(args)?,
        )));
    }
    if crate::args_image_page::is_command(name) {
        return Ok(Command::Extra(Extra::AddImagePage(
            crate::args_image_page::parse(args)?,
        )));
    }
    let mut run = Run::default();
    let mut out: Option<PathBuf> = None;
    let mut page: Option<usize> = None;
    let mut files: Vec<PathBuf> = Vec::new();
    let mut info = MarkInfo::default();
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
            "--marked" => {
                info.marked = bool_value(value(args, index)?)?;
                index += 2;
            }
            "--suspects" => {
                info.suspects = bool_value(value(args, index)?)?;
                index += 2;
            }
            "--user-properties" => {
                info.user_properties = bool_value(value(args, index)?)?;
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
    let file = files
        .first()
        .cloned()
        .ok_or_else(|| Failure::usage("missing <file>"))?;
    run.file = file;
    let extra = match name {
        "mark-info" => Extra::MarkInfo(run),
        "page-label-ranges" => Extra::PageLabelRanges(run),
        "set-mark-info" => Extra::SetMarkInfo {
            run,
            info,
            out: out.ok_or_else(|| Failure::usage("`set-mark-info` needs `--out <path>`"))?,
        },
        "clear-mark-info" => Extra::ClearMarkInfo {
            run,
            out: out.ok_or_else(|| Failure::usage("`clear-mark-info` needs `--out <path>`"))?,
        },
        "page-metadata" => Extra::PageMetadata {
            run,
            page: page.ok_or_else(|| Failure::usage("`page-metadata` needs `--page <n>`"))?,
            out,
        },
        "set-page-metadata" => {
            let xmp = files.get(1).cloned().ok_or_else(|| {
                Failure::usage(
                    "`set-page-metadata` needs `<file> --page <n> <xmp-file> --out <path>`",
                )
            })?;
            Extra::SetPageMetadata {
                run,
                page: page
                    .ok_or_else(|| Failure::usage("`set-page-metadata` needs `--page <n>`"))?,
                xmp,
                out: out
                    .ok_or_else(|| Failure::usage("`set-page-metadata` needs `--out <path>`"))?,
            }
        }
        "clear-page-metadata" => Extra::ClearPageMetadata {
            run,
            page: page.ok_or_else(|| Failure::usage("`clear-page-metadata` needs `--page <n>`"))?,
            out: out.ok_or_else(|| Failure::usage("`clear-page-metadata` needs `--out <path>`"))?,
        },
        other => return Err(Failure::usage(format!("unknown command `{other}`"))),
    };
    Ok(Command::Extra(extra))
}

fn written(run: &Run, out: &std::path::Path, action: &str) -> Result<(), Failure> {
    if run.json {
        println!(
            "{{\"file\":{},\"out\":{}}}",
            json::string(&display(run)),
            json::string(&path_text(out))
        );
    } else {
        println!("wrote {}: {action}", path_text(out));
    }
    Ok(())
}

pub(crate) fn run(extra: &Extra) -> Result<(), Failure> {
    match extra {
        Extra::MarkInfo(run) => {
            let document = open(run)?;
            let info = document.mark_info().map_err(|error| at(run, error))?;
            if run.json {
                let value = match &info {
                    Some(info) => format!(
                        "{{\"marked\":{},\"suspects\":{},\"userProperties\":{}}}",
                        info.marked, info.suspects, info.user_properties
                    ),
                    None => "null".to_owned(),
                };
                println!(
                    "{{\"file\":{},\"markInfo\":{value}}}",
                    json::string(&display(run))
                );
            } else {
                let Some(info) = info else {
                    println!("none");
                    return Ok(());
                };
                println!("marked: {}", info.marked);
                println!("suspects: {}", info.suspects);
                println!("user properties: {}", info.user_properties);
            }
            Ok(())
        }
        Extra::SetMarkInfo { run, info, out } => {
            let mut edit = MutableDocument::new(open(run)?);
            edit.set_mark_info(info).map_err(|error| at(run, error))?;
            save_and_write(&edit, run, out)?;
            written(run, out, "mark info set")
        }
        Extra::ClearMarkInfo { run, out } => {
            let mut edit = MutableDocument::new(open(run)?);
            edit.clear_mark_info().map_err(|error| at(run, error))?;
            save_and_write(&edit, run, out)?;
            written(run, out, "mark info cleared")
        }
        Extra::PageLabelRanges(run) => {
            let document = open(run)?;
            let ranges = document
                .page_label_ranges()
                .map_err(|error| at(run, error))?;
            if run.json {
                let mut entries = String::new();
                for (index, range) in ranges.iter().enumerate() {
                    if index > 0 {
                        entries.push(',');
                    }
                    entries.push_str(&format!(
                        "{{\"start\":{},\"style\":{},\"prefix\":{},\"first\":{}}}",
                        range.start,
                        option_json(range.style.as_deref()),
                        option_json(range.prefix.as_deref()),
                        range.first
                    ));
                }
                println!(
                    "{{\"file\":{},\"ranges\":[{entries}]}}",
                    json::string(&display(run))
                );
            } else if ranges.is_empty() {
                println!("none");
            } else {
                for range in ranges {
                    println!(
                        "start {}: style {} prefix {} first {}",
                        range.start,
                        range.style.as_deref().unwrap_or("-"),
                        range.prefix.as_deref().unwrap_or("-"),
                        range.first
                    );
                }
            }
            Ok(())
        }
        Extra::PageMetadata { run, page, out } => {
            let document = open(run)?;
            let packet = document
                .page_metadata(*page)
                .map_err(|error| at(run, error))?;
            if let Some(path) = out {
                let Some(packet) = &packet else {
                    return Err(Failure::input(format!(
                        "{}: page {} has no metadata",
                        display(run),
                        page + 1
                    )));
                };
                std::fs::write(path, packet).map_err(|error| {
                    Failure::input(format!("{}: {}: {error}", display(run), path_text(path)))
                })?;
                println!("wrote {} ({} bytes)", path_text(path), packet.len());
            } else if run.json {
                println!(
                    "{{\"file\":{},\"page\":{},\"hasPageMetadata\":{},\"bytes\":{}}}",
                    json::string(&display(run)),
                    page + 1,
                    packet.is_some(),
                    packet.as_ref().map_or(0, Vec::len)
                );
            } else {
                let Some(packet) = packet else {
                    println!("none");
                    return Ok(());
                };
                use std::io::Write;
                std::io::stdout()
                    .write_all(&packet)
                    .map_err(|error| Failure::input(error.to_string()))?;
            }
            Ok(())
        }
        Extra::SetPageMetadata {
            run,
            page,
            xmp,
            out,
        } => {
            let bytes = std::fs::read(xmp)
                .map_err(|error| Failure::input(format!("{}: {error}", path_text(xmp))))?;
            let mut edit = MutableDocument::new(open(run)?);
            edit.set_page_metadata(*page, &bytes)
                .map_err(|error| at(run, error))?;
            save_and_write(&edit, run, out)?;
            written(run, out, "page metadata set")
        }
        Extra::ClearPageMetadata { run, page, out } => {
            let mut edit = MutableDocument::new(open(run)?);
            edit.clear_page_metadata(*page)
                .map_err(|error| at(run, error))?;
            save_and_write(&edit, run, out)?;
            written(run, out, "page metadata cleared")
        }
        Extra::Wave25(command) => crate::authoring_wave25::run(command),
        Extra::PageContent(command) => crate::authoring_page_content::run(command),
        Extra::PageThumbnail(command) => crate::args_page_thumbnail::run(command),
        Extra::AddTextPage(spec) => crate::text_page_edit::add_text_page(spec),
        Extra::AddImagePage(spec) => crate::image_page_edit::add_image_page(spec),
    }
}
