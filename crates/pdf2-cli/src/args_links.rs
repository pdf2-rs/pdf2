//! Command-line parser for `add-link`.

use std::path::PathBuf;

use pdf2::DestinationView;

use crate::args::{Command, Failure, Run, value};
use crate::args_annotations::{check_rect, page_value, rect_value, xyz_value};

/// Where an `add-link` annotation points.
#[derive(Debug, Clone, PartialEq)]
pub enum LinkTarget {
    /// A `/URI` action with the given URI.
    Uri(String),
    /// A `/GoTo` destination on `page` (numbered from 1) with a view.
    Destination {
        /// Target page, numbered from 1.
        page: usize,
        /// Destination view written after the page reference.
        view: DestinationView,
    },
}

/// A parsed `add-link` command.
#[derive(Debug, Clone, PartialEq)]
pub struct AddLink {
    /// Shared run options.
    pub run: Run,
    /// Page the link sits on, numbered from 1.
    pub page: usize,
    /// Link rectangle `x0 y0 x1 y1` in page user space.
    pub rect: [f64; 4],
    /// Where the link points.
    pub target: LinkTarget,
    /// Where to write the updated document.
    pub out: PathBuf,
}

/// `add-link` options: page, rectangle, URI or GoTo destination, and output.
pub(crate) fn parse_add_link(args: &[String]) -> Result<Command, Failure> {
    let mut run = Run::default();
    let mut file: Option<PathBuf> = None;
    let mut page: Option<usize> = None;
    let mut rect: Option<[f64; 4]> = None;
    let mut uri: Option<String> = None;
    let mut dest_page: Option<usize> = None;
    let mut fit = false;
    let mut xyz: Option<DestinationView> = None;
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
            "--rect" => {
                rect = Some(rect_value(args, index)?);
                index += 5;
            }
            "--uri" => {
                uri = Some(value(args, index)?.to_owned());
                index += 2;
            }
            "--dest-page" => {
                dest_page = Some(page_value(args, index, "--dest-page")?);
                index += 2;
            }
            "--fit" => {
                fit = true;
                index += 1;
            }
            "--xyz" => {
                xyz = Some(xyz_value(args, index)?);
                index += 4;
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
    let page = page.ok_or_else(|| Failure::usage("`add-link` needs `--page <n>`"))?;
    let rect = rect.ok_or_else(|| Failure::usage("`add-link` needs `--rect x0 y0 x1 y1`"))?;
    check_rect(rect, false)?;
    let has_view = fit || xyz.is_some();
    let target = match (uri, dest_page) {
        (Some(_), Some(_)) => {
            return Err(Failure::usage(
                "`--uri` and `--dest-page` cannot be combined",
            ));
        }
        (None, None) => {
            return Err(Failure::usage(
                "`add-link` needs `--uri <uri>` or `--dest-page <n>`",
            ));
        }
        (Some(uri), None) => {
            if has_view {
                return Err(Failure::usage(
                    "`--fit` and `--xyz` need `--dest-page`, not `--uri`",
                ));
            }
            LinkTarget::Uri(uri)
        }
        (None, Some(target_page)) => {
            let view = if let Some(view) = xyz {
                if fit {
                    return Err(Failure::usage("`--fit` and `--xyz` cannot be combined"));
                }
                view
            } else {
                DestinationView::Fit
            };
            LinkTarget::Destination {
                page: target_page,
                view,
            }
        }
    };
    let out = out.ok_or_else(|| Failure::usage("`add-link` needs `--out <path>`"))?;
    Ok(Command::AddLink(AddLink {
        run,
        page,
        rect,
        target,
        out,
    }))
}
