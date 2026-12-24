//! Command-line parsers for wave 19 named-destination and page-organisation
//! commands.

use std::path::PathBuf;

use pdf2::{DestinationView, NamedDestinationEntry, OutlineDestination};

use crate::args::{Failure, Run, value};
use crate::args_wave19::{Wave19Command, positive, require_out};

pub(crate) fn parse_set_named_destination(args: &[String]) -> Result<Wave19Command, Failure> {
    let mut run = Run::default();
    let mut file = None;
    let mut name = None;
    let mut page = None;
    let mut view = DestinationView::Fit;
    let mut out = None;
    let mut at = 0;
    while at < args.len() {
        match args[at].as_str() {
            "--name" => {
                name = Some(value(args, at)?.to_owned());
                at += 2;
            }
            "--page" => {
                page = Some(positive(value(args, at)?, "--page")?);
                at += 2;
            }
            "--fit" => {
                view = DestinationView::Fit;
                at += 1;
            }
            "--fit-h" => {
                let top: f64 = value(args, at)?
                    .parse()
                    .map_err(|_| Failure::usage("`--fit-h` needs a finite top coordinate"))?;
                view = DestinationView::FitHorizontally(Some(top));
                at += 2;
            }
            "--fit-v" => {
                let left: f64 = value(args, at)?
                    .parse()
                    .map_err(|_| Failure::usage("`--fit-v` needs a finite left coordinate"))?;
                view = DestinationView::FitVertically(Some(left));
                at += 2;
            }
            "--xyz" => {
                if at + 3 >= args.len() {
                    return Err(Failure::usage("`--xyz` needs left top zoom"));
                }
                let parse = |text: &str| -> Result<f64, Failure> {
                    text.parse()
                        .map_err(|_| Failure::usage("`--xyz` needs numbers for left, top and zoom"))
                };
                view = DestinationView::Xyz {
                    left: Some(parse(&args[at + 1])?),
                    top: Some(parse(&args[at + 2])?),
                    zoom: Some(parse(&args[at + 3])?),
                };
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
    let name = name.ok_or_else(|| Failure::usage("`set-named-destination` needs `--name`"))?;
    let page = page.ok_or_else(|| Failure::usage("`set-named-destination` needs `--page <n>`"))?;
    Ok(Wave19Command::SetNamedDestination {
        run: Run {
            file: file.ok_or_else(|| Failure::usage("missing <file>"))?,
            ..run
        },
        entry: NamedDestinationEntry {
            name,
            destination: OutlineDestination {
                page: page - 1,
                view,
            },
        },
        out: require_out(out, "set-named-destination")?,
    })
}

pub(crate) fn parse_remove_named_destination(args: &[String]) -> Result<Wave19Command, Failure> {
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
    if positional.len() != 2 {
        return Err(Failure::usage(
            "`remove-named-destination` needs `<file> <name>`",
        ));
    }
    Ok(Wave19Command::RemoveNamedDestination {
        run: Run {
            file: PathBuf::from(&positional[0]),
            ..run
        },
        name: positional[1].clone(),
        out: require_out(out, "remove-named-destination")?,
    })
}

pub(crate) fn parse_insert_page(args: &[String]) -> Result<Wave19Command, Failure> {
    let mut run = Run::default();
    let mut file = None;
    let mut page = None;
    let mut content = None;
    let mut out = None;
    let mut at = 0;
    while at < args.len() {
        match args[at].as_str() {
            "--page" => {
                page = Some(positive(value(args, at)?, "--page")?);
                at += 2;
            }
            "--content" => {
                content = Some(value(args, at)?.to_owned());
                at += 2;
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
    Ok(Wave19Command::InsertPage {
        run: Run {
            file: file.ok_or_else(|| Failure::usage("missing <file>"))?,
            ..run
        },
        page: page.ok_or_else(|| Failure::usage("`insert-page` needs `--page <n>`"))?,
        content,
        out: require_out(out, "insert-page")?,
    })
}

pub(crate) fn parse_duplicate_page(args: &[String]) -> Result<Wave19Command, Failure> {
    let mut run = Run::default();
    let mut file = None;
    let mut page = None;
    let mut out = None;
    let mut at = 0;
    while at < args.len() {
        match args[at].as_str() {
            "--page" => {
                page = Some(positive(value(args, at)?, "--page")?);
                at += 2;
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
    Ok(Wave19Command::DuplicatePage {
        run: Run {
            file: file.ok_or_else(|| Failure::usage("missing <file>"))?,
            ..run
        },
        page: page.ok_or_else(|| Failure::usage("`duplicate-page` needs `--page <n>`"))?,
        out: require_out(out, "duplicate-page")?,
    })
}

pub(crate) fn parse_move_page(args: &[String]) -> Result<Wave19Command, Failure> {
    let mut run = Run::default();
    let mut file = None;
    let mut from = None;
    let mut to = None;
    let mut out = None;
    let mut at = 0;
    while at < args.len() {
        match args[at].as_str() {
            "--from" => {
                from = Some(positive(value(args, at)?, "--from")?);
                at += 2;
            }
            "--to" => {
                to = Some(positive(value(args, at)?, "--to")?);
                at += 2;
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
    Ok(Wave19Command::MovePage {
        run: Run {
            file: file.ok_or_else(|| Failure::usage("missing <file>"))?,
            ..run
        },
        from: from.ok_or_else(|| Failure::usage("`move-page` needs `--from <n>`"))?,
        to: to.ok_or_else(|| Failure::usage("`move-page` needs `--to <n>`"))?,
        out: require_out(out, "move-page")?,
    })
}

// Keep `OutlineDestination` referenced for callers reading the JSON shape note.
#[allow(dead_code)]
fn _view_type(_: OutlineDestination) {}
