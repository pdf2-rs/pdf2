//! CLI commands for page `/VP` viewports (§12.9.1, Table 265).

use std::path::{Path, PathBuf};

use pdf2::{Dictionary, MutableDocument, Object, PdfString, Rect, Viewport};

use crate::args::{Command, Failure, Run, value};
use crate::authoring_edit::{load_json, save_and_write};
use crate::commands::{at, display, open, option_json, path_text};
use crate::json;
use crate::json_parse::Value;
use crate::outlines_edit::object_fields;
use crate::term;

const NAMES: &[&str] = &[
    "page-viewports",
    "set-page-viewports",
    "clear-page-viewports",
];

/// A parsed page viewport command.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum PageViewportsCommand {
    /// `page-viewports`: read one page's `/VP` array.
    Read { run: Run, page: usize },
    /// `set-page-viewports`: replace one page's `/VP` array from JSON.
    Set {
        run: Run,
        page: usize,
        viewports: PathBuf,
        out: PathBuf,
    },
    /// `clear-page-viewports`: remove one page's `/VP` array.
    Clear { run: Run, page: usize, out: PathBuf },
}

pub(crate) fn is_command(name: &str) -> bool {
    NAMES.contains(&name)
}

pub(crate) fn parse(name: &str, args: &[String]) -> Result<Command, Failure> {
    let mut run = Run::default();
    let mut page: Option<usize> = None;
    let mut viewports: Option<PathBuf> = None;
    let mut out: Option<PathBuf> = None;
    let mut files: Vec<String> = Vec::new();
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
            "--page" | "-n" => {
                let text = value(args, at)?;
                let number: usize = text.parse().map_err(|_| {
                    Failure::usage(format!("`--page` needs a number, got `{text}`"))
                })?;
                if number == 0 {
                    return Err(Failure::usage("`--page` counts from 1"));
                }
                page = Some(number - 1);
                at += 2;
            }
            "--viewports" => {
                viewports = Some(PathBuf::from(value(args, at)?));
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
                files.push(value.to_owned());
                at += 1;
            }
        }
    }
    let file = files
        .first()
        .cloned()
        .ok_or_else(|| Failure::usage("missing <file>"))?;
    run.file = PathBuf::from(file);
    let needs_page = |page: Option<usize>| {
        page.ok_or_else(|| Failure::usage(format!("`{name}` needs `--page <n>`")))
    };
    let needs_out = || {
        out.clone()
            .ok_or_else(|| Failure::usage(format!("`{name}` needs `--out <path>`")))
    };
    let command = match name {
        "page-viewports" => PageViewportsCommand::Read {
            run,
            page: needs_page(page)?,
        },
        "set-page-viewports" => PageViewportsCommand::Set {
            run,
            page: needs_page(page)?,
            viewports: viewports.ok_or_else(|| {
                Failure::usage("`set-page-viewports` needs `--viewports <json-file>`")
            })?,
            out: needs_out()?,
        },
        "clear-page-viewports" => PageViewportsCommand::Clear {
            run,
            page: needs_page(page)?,
            out: needs_out()?,
        },
        other => return Err(Failure::usage(format!("unknown command `{other}`"))),
    };
    Ok(Command::PageViewports(command))
}

pub(crate) fn run(command: &PageViewportsCommand) -> Result<(), Failure> {
    match command {
        PageViewportsCommand::Read { run, page } => read(run, *page),
        PageViewportsCommand::Set {
            run,
            page,
            viewports,
            out,
        } => set(run, *page, viewports, out),
        PageViewportsCommand::Clear { run, page, out } => clear(run, *page, out),
    }
}

fn read(run: &Run, page: usize) -> Result<(), Failure> {
    let document = open(run)?;
    let viewports = document
        .page_viewports(page)
        .map_err(|error| at(run, error))?;
    if run.json {
        let entries = viewports
            .iter()
            .map(viewport_json)
            .collect::<Vec<_>>()
            .join(",");
        println!(
            "{{\"file\":{},\"page\":{},\"viewports\":[{entries}]}}",
            json::string(&display(run)),
            page + 1
        );
    } else if viewports.is_empty() {
        println!("none");
    } else {
        for (index, viewport) in viewports.iter().enumerate() {
            println!("viewport {}:", index + 1);
            println!(
                "  bbox: {} {} {} {}",
                viewport.bbox.x0, viewport.bbox.y0, viewport.bbox.x1, viewport.bbox.y1
            );
            if let Some(name) = &viewport.name {
                println!("  name: {}", term::safe(name));
            }
            if let Some(measure) = &viewport.measure {
                println!("  measure: {}", term::safe(&measure.subtype));
                if let Some(ratio) = &measure.scale_ratio {
                    println!("  scale ratio: {}", term::safe(ratio));
                }
            }
            if let Some(geo) = &viewport.geospatial {
                println!("  geospatial: {} points", geo.gpts.len());
                if let Some(kind) = &geo.gcs.kind {
                    println!("  gcs: {}", term::safe(kind));
                }
            }
            if let Some(pt_data) = &viewport.pt_data {
                println!("  ptData: {} entries", pt_data.len());
            }
        }
    }
    Ok(())
}

fn set(run: &Run, page: usize, file: &Path, out: &Path) -> Result<(), Failure> {
    let viewports = load_json(file, parse_viewports)?;
    let mut edit = MutableDocument::new(open(run)?);
    edit.set_page_viewports(page, &viewports)
        .map_err(|error| at(run, error))?;
    save_and_write(&edit, run, out)?;
    if run.json {
        println!(
            "{{\"file\":{},\"out\":{},\"page\":{},\"viewports\":{}}}",
            json::string(&display(run)),
            json::string(&path_text(out)),
            page + 1,
            viewports.len(),
        );
    } else {
        println!(
            "wrote {}: page {} viewports set ({})",
            path_text(out),
            page + 1,
            viewports.len()
        );
    }
    Ok(())
}

fn clear(run: &Run, page: usize, out: &Path) -> Result<(), Failure> {
    let mut edit = MutableDocument::new(open(run)?);
    edit.clear_page_viewports(page)
        .map_err(|error| at(run, error))?;
    save_and_write(&edit, run, out)?;
    if run.json {
        println!(
            "{{\"file\":{},\"out\":{},\"page\":{}}}",
            json::string(&display(run)),
            json::string(&path_text(out)),
            page + 1,
        );
    } else {
        println!(
            "wrote {}: page {} viewports cleared",
            path_text(out),
            page + 1
        );
    }
    Ok(())
}

fn parse_viewports(value: &Value) -> Result<Vec<Viewport>, String> {
    let Value::Array(items) = value else {
        return Err("page viewports must be a JSON array".to_owned());
    };
    if items.len() > 4096 {
        return Err(format!(
            "page viewports: too many entries ({} > 4096)",
            items.len()
        ));
    }
    items
        .iter()
        .enumerate()
        .map(|(index, item)| parse_viewport(item, &format!("viewport {}", index + 1)))
        .collect()
}

fn parse_viewport(value: &Value, path: &str) -> Result<Viewport, String> {
    let fields = object_fields(value, path)?;
    let mut bbox = None;
    let mut name = None;
    let mut measure = None;
    let mut geospatial = None;
    let mut pt_data = None;
    for (key, value) in fields {
        match key.as_str() {
            "bbox" => bbox = Some(bbox_field(value, &format!("{path} > bbox"))?),
            "name" => name = nullable_string(value, &format!("{path} > name"))?,
            "measure" => {
                measure = match value {
                    Value::Null => None,
                    _ => Some(
                        crate::authoring_json::measurement(value)
                            .map_err(|error| format!("{path} > measure: {error}"))?,
                    ),
                }
            }
            "geospatial" => {
                geospatial = match value {
                    Value::Null => None,
                    _ => Some(
                        crate::authoring_json::geospatial(value)
                            .map_err(|error| format!("{path} > geospatial: {error}"))?,
                    ),
                }
            }
            "ptData" => {
                pt_data = match value {
                    Value::Null => None,
                    _ => Some(json_object(value, &format!("{path} > ptData"), 0)?),
                }
            }
            other => return Err(format!("{path}: unknown field `{other}`")),
        }
    }
    let bbox = bbox.ok_or_else(|| format!("{path}: missing `bbox`"))?;
    Ok(Viewport {
        bbox,
        name,
        measure,
        geospatial,
        pt_data,
    })
}

fn bbox_field(value: &Value, path: &str) -> Result<Rect, String> {
    let Value::Array(items) = value else {
        return Err(format!("{path}: must be an array of four numbers"));
    };
    if items.len() != 4 {
        return Err(format!("{path}: must be an array of four numbers"));
    }
    let mut numbers = [0.0_f64; 4];
    for (slot, item) in numbers.iter_mut().zip(items) {
        let Value::Number(number) = item else {
            return Err(format!("{path}: must be an array of four numbers"));
        };
        if !number.is_finite() {
            return Err(format!("{path}: must contain finite numbers"));
        }
        *slot = *number;
    }
    Ok(Rect::new(numbers[0], numbers[1], numbers[2], numbers[3]))
}

fn nullable_string(value: &Value, path: &str) -> Result<Option<String>, String> {
    match value {
        Value::Null => Ok(None),
        Value::String(text) => Ok(Some(text.clone())),
        _ => Err(format!("{path}: must be a string or null")),
    }
}

fn json_object(value: &Value, path: &str, depth: usize) -> Result<Dictionary, String> {
    if depth > 64 {
        return Err(format!("{path}: nested deeper than 64 levels"));
    }
    let fields = object_fields(value, path)?;
    let mut dict = Dictionary::new();
    for (key, value) in fields {
        if key.as_bytes().contains(&0) {
            return Err(format!("{path}: a dictionary key cannot contain NUL"));
        }
        dict.insert(
            key.as_bytes().to_vec(),
            json_value(value, &format!("{path} > {key}"), depth + 1)?,
        );
    }
    Ok(dict)
}

fn json_value(value: &Value, path: &str, depth: usize) -> Result<Object, String> {
    if depth > 64 {
        return Err(format!("{path}: nested deeper than 64 levels"));
    }
    match value {
        Value::Null => Ok(Object::Null),
        Value::Bool(flag) => Ok(Object::Boolean(*flag)),
        Value::Number(number) => {
            if !number.is_finite() {
                return Err(format!("{path}: must be a finite number"));
            }
            if number.fract() == 0.0 && *number >= i64::MIN as f64 && *number < i64::MAX as f64 {
                Ok(Object::Integer(*number as i64))
            } else {
                Ok(Object::Real(*number))
            }
        }
        Value::String(text) => {
            let mut string = PdfString::literal(Vec::new());
            string.set_text_value(text);
            Ok(Object::String(string))
        }
        Value::Array(items) => {
            if items.len() > 4096 {
                return Err(format!("{path}: too many entries ({} > 4096)", items.len()));
            }
            let mut out = Vec::with_capacity(items.len());
            for (index, item) in items.iter().enumerate() {
                out.push(json_value(item, &format!("{path}[{index}]"), depth + 1)?);
            }
            Ok(Object::Array(out))
        }
        Value::Object(_) => Ok(Object::Dictionary(json_object(value, path, depth)?)),
    }
}

fn viewport_json(viewport: &Viewport) -> String {
    let bbox = json::numbers(Some([
        viewport.bbox.x0,
        viewport.bbox.y0,
        viewport.bbox.x1,
        viewport.bbox.y1,
    ]));
    let measure = viewport
        .measure
        .as_ref()
        .map_or_else(|| "null".to_owned(), measurement_json);
    let geospatial = viewport
        .geospatial
        .as_ref()
        .map_or_else(|| "null".to_owned(), geospatial_json);
    let pt_data = viewport
        .pt_data
        .as_ref()
        .map_or_else(|| "null".to_owned(), |dict| dict_json(dict, 0));
    format!(
        "{{\"bbox\":{bbox},\"name\":{},\"measure\":{measure},\"geospatial\":{geospatial},\"ptData\":{pt_data}}}",
        option_json(viewport.name.as_deref())
    )
}

fn measurement_json(measure: &pdf2::Measurement) -> String {
    format!(
        "{{\"subtype\":{},\"scaleRatio\":{}}}",
        json::string(&measure.subtype),
        option_json(measure.scale_ratio.as_deref())
    )
}

fn coordinate_json(cs: &pdf2::CoordinateSystem) -> String {
    format!(
        "{{\"type\":{},\"epsg\":{},\"wkt\":{}}}",
        option_json(cs.kind.as_deref()),
        cs.epsg
            .map_or_else(|| "null".to_owned(), |value| value.to_string()),
        option_json(cs.wkt.as_deref())
    )
}

fn numbers_json(values: &[f64]) -> String {
    let items = values
        .iter()
        .map(|value| {
            if value.is_finite() {
                format!("{value}")
            } else {
                "null".to_owned()
            }
        })
        .collect::<Vec<_>>()
        .join(",");
    format!("[{items}]")
}

fn geospatial_json(geo: &pdf2::Geospatial) -> String {
    let dcs = geo
        .dcs
        .as_ref()
        .map_or_else(|| "null".to_owned(), coordinate_json);
    let pdu = geo
        .pdu
        .iter()
        .map(|name| json::string(name))
        .collect::<Vec<_>>()
        .join(",");
    let pcsm = geo
        .pcsm
        .as_ref()
        .map_or_else(|| "null".to_owned(), |values| numbers_json(values));
    format!(
        "{{\"bounds\":{},\"gcs\":{},\"dcs\":{dcs},\"pdu\":[{pdu}],\"gpts\":{},\"lpts\":{},\"pcsm\":{pcsm}}}",
        numbers_json(&geo.bounds),
        coordinate_json(&geo.gcs),
        numbers_json(&geo.gpts),
        numbers_json(&geo.lpts),
    )
}

fn dict_json(dict: &Dictionary, depth: usize) -> String {
    if depth > 64 {
        return "null".to_owned();
    }
    let entries = dict
        .entries()
        .iter()
        .map(|(key, value)| {
            format!(
                "{}:{}",
                json::string(&String::from_utf8_lossy(key)),
                object_json(value, depth + 1)
            )
        })
        .collect::<Vec<_>>()
        .join(",");
    format!("{{{entries}}}")
}

fn object_json(object: &Object, depth: usize) -> String {
    if depth > 64 {
        return "null".to_owned();
    }
    match object {
        Object::Null => "null".to_owned(),
        Object::Boolean(flag) => flag.to_string(),
        Object::Integer(value) => value.to_string(),
        Object::Real(value) if value.is_finite() => format!("{value}"),
        Object::Real(_) => "null".to_owned(),
        Object::String(text) => json::string(&text.text_value()),
        Object::Name(name) => json::string(&String::from_utf8_lossy(name)),
        Object::Array(items) => {
            let values = items
                .iter()
                .map(|item| object_json(item, depth + 1))
                .collect::<Vec<_>>()
                .join(",");
            format!("[{values}]")
        }
        Object::Dictionary(dict) => dict_json(dict, depth + 1),
        Object::Stream(_) | Object::Reference(_) => "null".to_owned(),
    }
}
