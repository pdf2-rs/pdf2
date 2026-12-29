//! `annotations`: list page annotations or extract one annotation appearance.

use std::io::Write as _;
use std::path::{Path, PathBuf};

use crate::args::{Command, Failure, Run, value};
use crate::args_annotations::page_value;
use crate::commands::{at, display, open, option_json, path_text};
use crate::json;

/// A parsed `annotations` command.
#[derive(Debug, Clone, PartialEq)]
pub struct Annotations {
    /// Shared run options.
    pub run: Run,
    /// Zero-based page holding the extracted annotation.
    pub page: usize,
    /// Zero-based `/Annots` index whose appearance is extracted.
    pub extract_appearance: Option<usize>,
    /// Appearance role to extract: `/AP /N`, `/AP /R` or `/AP /D`.
    pub role: pdf2::AppearanceRole,
    /// Where to write the extracted decoded stream; stdout when absent.
    pub out: Option<PathBuf>,
}

/// Parse `annotations` options: listing, or extraction of one annotation appearance.
pub(crate) fn parse(args: &[String]) -> Result<Command, Failure> {
    let mut run = Run::default();
    let mut file: Option<PathBuf> = None;
    let mut page: Option<usize> = None;
    let mut extract: Option<usize> = None;
    let mut role: Option<pdf2::AppearanceRole> = None;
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
            "--extract-appearance" => {
                let text = value(args, index)?;
                let number: usize = text.parse().map_err(|_| {
                    Failure::usage(format!(
                        "`--extract-appearance` needs a number, got `{text}`"
                    ))
                })?;
                if number == 0 {
                    return Err(Failure::usage("`--extract-appearance` counts from 1"));
                }
                extract = Some(number);
                index += 2;
            }
            "--role" => {
                let text = value(args, index)?;
                role = Some(match text {
                    "normal" => pdf2::AppearanceRole::Normal,
                    "rollover" => pdf2::AppearanceRole::Rollover,
                    "down" => pdf2::AppearanceRole::Down,
                    _ => {
                        return Err(Failure::usage(format!(
                            "`--role` must be normal, rollover or down, got `{text}`"
                        )));
                    }
                });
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
    if extract.is_none() {
        if page.is_some() {
            return Err(Failure::usage("`--page` needs `--extract-appearance <n>`"));
        }
        if out.is_some() {
            return Err(Failure::usage("`--out` needs `--extract-appearance <n>`"));
        }
        if role.is_some() {
            return Err(Failure::usage("`--role` needs `--extract-appearance <n>`"));
        }
    }
    Ok(Command::Annotations(Annotations {
        run,
        page: page.unwrap_or(1) - 1,
        extract_appearance: extract.map(|number| number - 1),
        role: role.unwrap_or(pdf2::AppearanceRole::Normal),
        out,
    }))
}

/// Run the annotations command: extract one appearance or list every annotation.
pub(crate) fn run(spec: &Annotations) -> Result<(), Failure> {
    let Some(index) = spec.extract_appearance else {
        return crate::commands::annotations(&spec.run);
    };
    let document = open(&spec.run)?;
    let Some(appearance) = document
        .page_annotation_appearance_role(spec.page, index, spec.role)
        .map_err(|error| at(&spec.run, error))?
    else {
        return Err(Failure::input(format!(
            "{}: annotation {} on page {} has no {} appearance",
            display(&spec.run),
            index + 1,
            spec.page + 1,
            role_word(spec.role)
        )));
    };
    if let Some(path) = &spec.out {
        std::fs::write(path, &appearance.data).map_err(|error| {
            Failure::input(format!(
                "{}: {}: {error}",
                display(&spec.run),
                path_text(path)
            ))
        })?;
        if spec.run.json {
            println!("{}", summary_json(spec, index, &appearance, Some(path)));
        } else {
            println!(
                "wrote {} ({} bytes)",
                path_text(path),
                appearance.data.len()
            );
        }
        return Ok(());
    }
    if spec.run.json {
        println!("{}", summary_json(spec, index, &appearance, None));
        return Ok(());
    }
    std::io::stdout()
        .write_all(&appearance.data)
        .map_err(|error| Failure::input(error.to_string()))
}

fn role_word(role: pdf2::AppearanceRole) -> &'static str {
    match role {
        pdf2::AppearanceRole::Normal => "normal",
        pdf2::AppearanceRole::Rollover => "rollover",
        pdf2::AppearanceRole::Down => "down",
    }
}

fn summary_json(
    spec: &Annotations,
    index: usize,
    appearance: &pdf2::AnnotationAppearance,
    out: Option<&Path>,
) -> String {
    let role = match spec.role {
        pdf2::AppearanceRole::Normal => String::new(),
        role => format!(",\"role\":{}", json::string(role_word(role))),
    };
    let state = option_json(appearance.state.as_deref());
    let stream = format!(
        "{} {}",
        appearance.stream.number, appearance.stream.generation
    );
    let bbox = json::numbers(
        appearance
            .bbox
            .map(|rect| [rect.x0, rect.y0, rect.x1, rect.y1]),
    );
    let matrix = appearance
        .matrix
        .into_iter()
        .map(|value| json::number(Some(value)))
        .collect::<Vec<_>>()
        .join(", ");
    let tail = match out {
        Some(path) => format!(",\"out\":{}", json::string(&path_text(path))),
        None => format!(
            ",\"data\":{}",
            json::string(&String::from_utf8_lossy(&appearance.data))
        ),
    };
    format!(
        "{{\"file\":{},\"page\":{},\"annotation\":{}{role},\"state\":{state},\"stream\":{},\"bbox\":{bbox},\"matrix\":[{matrix}],\"bytes\":{}{tail}}}",
        json::string(&display(&spec.run)),
        spec.page + 1,
        index + 1,
        json::string(&stream),
        appearance.data.len(),
    )
}
