//! Command-line parsers for the wave 25 document-assembly commands: importing
//! selected pages or a whole document into an opened PDF, merging inputs into
//! a new PDF and extracting selected pages into a new PDF.

use std::path::PathBuf;

use crate::args::{Failure, Run, value};

/// Most pages one command-line selection may name, matching the reader's
/// default page limit.
const MAX_PAGE_SELECTION: usize = 1 << 17;

const NAMES: &[&str] = &["import-pages", "import-document", "merge", "extract-pages"];

/// Whether `name` is one of the wave 25 document-assembly commands.
pub(crate) fn is_command(name: &str) -> bool {
    NAMES.contains(&name)
}

/// A parsed wave 25 command.
#[derive(Debug, Clone, PartialEq)]
pub enum Wave25Command {
    /// Append selected pages from another PDF to an opened one.
    ImportPages(ImportPages),
    /// Append every page of another PDF to an opened one.
    ImportDocument {
        /// Shared run options for the target file.
        run: Run,
        /// Source document path.
        source: PathBuf,
        /// Password for the source document, if encrypted.
        source_password: Vec<u8>,
        /// Where to write the updated document.
        out: PathBuf,
    },
    /// Build a new PDF from every page of one or more input files.
    Merge {
        /// Where to write the new document.
        out: PathBuf,
        /// Input documents, in order.
        sources: Vec<PathBuf>,
        /// Password for the input documents, if encrypted.
        password: Vec<u8>,
        /// Machine-readable output.
        json: bool,
    },
    /// Write a new PDF containing selected pages of one input file.
    ExtractPages {
        /// Shared run options for the input file.
        run: Run,
        /// Selected pages, numbered from 1, in output order.
        pages: Vec<usize>,
        /// Where to write the new document.
        out: PathBuf,
    },
}

/// A parsed `import-pages` command.
#[derive(Debug, Clone, PartialEq)]
pub struct ImportPages {
    /// Shared run options for the target file.
    pub run: Run,
    /// Source document path.
    pub source: PathBuf,
    /// Password for the source document, if encrypted.
    pub source_password: Vec<u8>,
    /// Selected source pages, numbered from 1, in append order.
    pub pages: Vec<usize>,
    /// Where to write the updated document.
    pub out: PathBuf,
}

/// Parse a comma-separated selection of 1-based pages and inclusive ranges,
/// for example `1,3-5`.
pub(crate) fn parse_page_list(text: &str, command: &str) -> Result<Vec<usize>, Failure> {
    if text.trim().is_empty() {
        return Err(Failure::usage(format!(
            "`{command}` needs at least one page in `--pages`"
        )));
    }
    let mut pages = Vec::new();
    for part in text.split(',') {
        let part = part.trim();
        if part.is_empty() {
            return Err(Failure::usage(format!(
                "`{command}` has an empty entry in `--pages`"
            )));
        }
        let (start, end) = match part.split_once('-') {
            Some((start, end)) => (
                parse_positive(start, "--pages")?,
                parse_positive(end, "--pages")?,
            ),
            None => {
                let page = parse_positive(part, "--pages")?;
                (page, page)
            }
        };
        if end < start {
            return Err(Failure::usage(format!(
                "`--pages` range `{part}` runs backwards"
            )));
        }
        if end - start + 1 > MAX_PAGE_SELECTION.saturating_sub(pages.len()) {
            return Err(Failure::usage(format!(
                "`--pages` selects more than {MAX_PAGE_SELECTION} pages"
            )));
        }
        pages.extend(start..=end);
    }
    Ok(pages)
}

fn parse_positive(text: &str, option: &str) -> Result<usize, Failure> {
    let number: usize = text
        .trim()
        .parse()
        .map_err(|_| Failure::usage(format!("`{option}` needs a page number, got `{text}`")))?;
    if number == 0 {
        return Err(Failure::usage(format!("`{option}` counts from 1")));
    }
    Ok(number)
}

struct Parsed {
    run: Run,
    out: Option<PathBuf>,
    source: Option<PathBuf>,
    source_password: Vec<u8>,
    pages: Option<Vec<usize>>,
    files: Vec<PathBuf>,
    out_seen: bool,
}

impl Parsed {
    fn new() -> Self {
        Self {
            run: Run::default(),
            out: None,
            source: None,
            source_password: Vec::new(),
            pages: None,
            files: Vec::new(),
            out_seen: false,
        }
    }
}

fn parse_options(
    args: &[String],
    command: &str,
    allow_pages: bool,
    allow_source_password: bool,
    repeat_sources: bool,
) -> Result<Parsed, Failure> {
    let mut parsed = Parsed::new();
    let mut at = 0;
    while at < args.len() {
        match args[at].as_str() {
            "--password" | "-p" => {
                parsed.run.password = value(args, at)?.as_bytes().to_vec();
                at += 2;
            }
            "--source-password" if allow_source_password => {
                parsed.source_password = value(args, at)?.as_bytes().to_vec();
                at += 2;
            }
            "--from" => {
                let path = PathBuf::from(value(args, at)?);
                if parsed.source.is_some() && !repeat_sources {
                    return Err(Failure::usage("only one `--from` may be given"));
                }
                if repeat_sources {
                    parsed.files.push(path);
                } else {
                    parsed.source = Some(path);
                }
                at += 2;
            }
            "--pages" if allow_pages => {
                parsed.pages = Some(parse_page_list(value(args, at)?, command)?);
                at += 2;
            }
            "--out" => {
                if parsed.out_seen {
                    return Err(Failure::usage("only one `--out` may be given"));
                }
                parsed.out = Some(PathBuf::from(value(args, at)?));
                parsed.out_seen = true;
                at += 2;
            }
            "--json" => {
                parsed.run.json = true;
                at += 1;
            }
            option if option.starts_with('-') => {
                return Err(Failure::usage(format!("unknown option `{option}`")));
            }
            other => {
                parsed.files.push(PathBuf::from(other));
                at += 1;
            }
        }
    }
    Ok(parsed)
}

fn need<T>(value: Option<T>, command: &str, what: &str) -> Result<T, Failure> {
    value.ok_or_else(|| Failure::usage(format!("`{command}` needs {what}")))
}

fn finished_run(run: Run, file: PathBuf) -> Run {
    Run { file, ..run }
}

/// Parse the arguments following one of the wave 25 commands.
pub(crate) fn parse(name: &str, args: &[String]) -> Result<Wave25Command, Failure> {
    match name {
        "import-pages" => {
            let parsed = parse_options(args, name, true, true, false)?;
            if parsed.files.len() != 1 {
                return Err(Failure::usage(
                    "`import-pages` needs `<target-file> --from <source>`",
                ));
            }
            let pages = need(parsed.pages, name, "`--pages <list>`")?;
            Ok(Wave25Command::ImportPages(ImportPages {
                run: finished_run(parsed.run, parsed.files[0].clone()),
                source: need(parsed.source, name, "`--from <source>`")?,
                source_password: parsed.source_password,
                pages,
                out: need(parsed.out, name, "`--out <path>`")?,
            }))
        }
        "import-document" => {
            let parsed = parse_options(args, name, false, true, false)?;
            if parsed.files.len() != 1 {
                return Err(Failure::usage(
                    "`import-document` needs `<target-file> --from <source>`",
                ));
            }
            Ok(Wave25Command::ImportDocument {
                run: finished_run(parsed.run, parsed.files[0].clone()),
                source: need(parsed.source, name, "`--from <source>`")?,
                source_password: parsed.source_password,
                out: need(parsed.out, name, "`--out <path>`")?,
            })
        }
        "merge" => parse_merge(args),
        "extract-pages" => {
            let parsed = parse_options(args, name, true, false, false)?;
            if parsed.files.len() != 1 {
                return Err(Failure::usage("`extract-pages` needs `<file>`"));
            }
            let pages = need(parsed.pages, name, "`--pages <list>`")?;
            Ok(Wave25Command::ExtractPages {
                run: finished_run(parsed.run, parsed.files[0].clone()),
                pages,
                out: need(parsed.out, name, "`--out <path>`")?,
            })
        }
        other => Err(Failure::usage(format!("unknown command `{other}`"))),
    }
}

fn parse_merge(args: &[String]) -> Result<Wave25Command, Failure> {
    let mut run = Run::default();
    let mut out: Option<PathBuf> = None;
    let mut sources: Vec<PathBuf> = Vec::new();
    let mut at = 0;
    while at < args.len() {
        match args[at].as_str() {
            "--password" | "-p" => {
                run.password = value(args, at)?.as_bytes().to_vec();
                at += 2;
            }
            "--from" => {
                sources.push(PathBuf::from(value(args, at)?));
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
                if out.is_some() {
                    return Err(Failure::usage("`merge` takes one `<out>` path"));
                }
                out = Some(PathBuf::from(other));
                at += 1;
            }
        }
    }
    let out = out.ok_or_else(|| Failure::usage("`merge` needs `<out>`"))?;
    if sources.is_empty() {
        return Err(Failure::usage("`merge` needs at least one `--from <file>`"));
    }
    Ok(Wave25Command::Merge {
        out,
        sources,
        password: run.password,
        json: run.json,
    })
}
