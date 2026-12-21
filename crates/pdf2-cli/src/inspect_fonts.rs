//! `fonts`: font resources used by selected pages.

use std::io::Write as _;

use pdf2::{Dictionary, Document, Object, ObjectId};

use crate::args::{Failure, Run, Selection};
use crate::commands::{at, display, open};
use crate::inspect::{
    MAX_RESOURCE_ENTRIES, check_entries, count_text, dict_int, dict_name, int_text, name_text,
    object_label, resolve, resolve_subdict, selected_pages, write_count, write_int, yes_no,
};
use crate::json;

/// A descendant (CID) font entry summarized under a composite font.
struct Descendant {
    object: Option<ObjectId>,
    subtype: Option<String>,
    base_font: Option<String>,
    embedded: Option<String>,
    widths: Option<u64>,
    default_width: Option<i64>,
}

/// One font resource discovered on a page.
struct FontEntry {
    name: String,
    object: Option<ObjectId>,
    subtype: Option<String>,
    base_font: Option<String>,
    encoding: Option<String>,
    embedded: Option<String>,
    to_unicode: bool,
    widths: Option<u64>,
    default_width: Option<i64>,
    first_char: Option<i64>,
    last_char: Option<i64>,
    descendants: Vec<Descendant>,
}

/// Run `fonts` for the selected pages.
pub fn run(run: &Run, selection: Selection) -> Result<(), Failure> {
    let document = open(run)?;
    let pages = selected_pages(&document, run, selection)?;
    let mut rows = Vec::with_capacity(pages.len());
    for page_number in pages {
        let page = document
            .page(page_number - 1)
            .map_err(|error| at(run, error))?;
        let fonts = page_fonts(&document, run, &page, page_number)?;
        rows.push((page_number, fonts));
    }
    if run.json {
        write_json(run, &rows);
    } else {
        write_text(&rows);
    }
    Ok(())
}

/// Font resources listed in the page's effective `/Resources /Font`.
fn page_fonts(
    document: &Document,
    run: &Run,
    page: &pdf2::Page,
    page_number: usize,
) -> Result<Vec<FontEntry>, Failure> {
    let Some(fonts) =
        resolve_subdict(document, run, page.resources.as_ref(), b"Font", page_number)?
    else {
        return Ok(Vec::new());
    };
    check_entries(run, page_number, "/Resources /Font", fonts.len())?;
    let mut entries = Vec::new();
    for (name, value) in fonts.entries() {
        let what = format!("page {page_number} /Font /{}", name_text(name));
        let object = value.as_reference();
        match resolve(document, run, value, &what)? {
            Object::Dictionary(dict) => {
                entries.push(font_entry(
                    document,
                    run,
                    &dict,
                    name_text(name),
                    object,
                    &what,
                )?);
            }
            Object::Null => {}
            _ => {
                return Err(Failure::input(format!(
                    "{}: {what} is not a dictionary",
                    display(run)
                )));
            }
        }
    }
    Ok(entries)
}

fn font_entry(
    document: &Document,
    run: &Run,
    dict: &Dictionary,
    name: String,
    object: Option<ObjectId>,
    what: &str,
) -> Result<FontEntry, Failure> {
    let subtype = dict_name(document, run, dict, b"Subtype", what)?;
    let base_font = dict_name(document, run, dict, b"BaseFont", what)?;
    let encoding = encoding_summary(document, run, dict, what)?;
    let to_unicode = to_unicode_present(document, run, dict, what)?;
    let first_char = dict_int(document, run, dict, b"FirstChar", what)?;
    let last_char = dict_int(document, run, dict, b"LastChar", what)?;
    let mut widths = widths_count(document, run, dict, what)?;
    let mut default_width = default_width(document, run, dict, what)?;
    let mut embedded = embedded_program(document, run, dict, subtype.as_deref(), what)?;
    let descendants = descendant_fonts(document, run, dict, what)?;
    if widths.is_none() {
        widths = descendants.first().and_then(|descendant| descendant.widths);
    }
    if default_width.is_none() {
        default_width = descendants
            .first()
            .and_then(|descendant| descendant.default_width);
    }
    if embedded.is_none() {
        embedded = descendants
            .first()
            .and_then(|descendant| descendant.embedded.clone());
    }
    Ok(FontEntry {
        name,
        object,
        subtype,
        base_font,
        encoding,
        embedded,
        to_unicode,
        widths,
        default_width,
        first_char,
        last_char,
        descendants,
    })
}

/// `/Encoding`: a name, an embedded CMap stream, or a dictionary with a base
/// encoding and a `/Differences` count.
fn encoding_summary(
    document: &Document,
    run: &Run,
    dict: &Dictionary,
    what: &str,
) -> Result<Option<String>, Failure> {
    let Some(value) = dict.get(b"Encoding") else {
        return Ok(None);
    };
    match resolve(document, run, value, what)? {
        Object::Null => Ok(None),
        Object::Name(name) => Ok(Some(name_text(&name))),
        Object::Stream(_) => Ok(Some("embedded CMap".to_owned())),
        Object::Dictionary(encoding) => {
            let base = dict_name(document, run, &encoding, b"BaseEncoding", what)?;
            let differences = match encoding.get(b"Differences") {
                Some(value) => match resolve(document, run, value, what)? {
                    Object::Array(items) => items.len(),
                    _ => 0,
                },
                None => 0,
            };
            let text = match (base, differences) {
                (Some(base), 0) => base,
                (Some(base), count) => format!("{base} ({count} differences)"),
                (None, 0) => "custom".to_owned(),
                (None, count) => format!("custom ({count} differences)"),
            };
            Ok(Some(text))
        }
        _ => Ok(None),
    }
}

/// Whether `/ToUnicode` resolves to a stream.
fn to_unicode_present(
    document: &Document,
    run: &Run,
    dict: &Dictionary,
    what: &str,
) -> Result<bool, Failure> {
    let Some(value) = dict.get(b"ToUnicode") else {
        return Ok(false);
    };
    Ok(matches!(
        resolve(document, run, value, what)?,
        Object::Stream(_)
    ))
}

/// `/FontDescriptor` resolved to a dictionary, if present.
fn resolve_descriptor(
    document: &Document,
    run: &Run,
    dict: &Dictionary,
    what: &str,
) -> Result<Option<Dictionary>, Failure> {
    let Some(value) = dict.get(b"FontDescriptor") else {
        return Ok(None);
    };
    Ok(match resolve(document, run, value, what)? {
        Object::Dictionary(descriptor) => Some(descriptor),
        _ => None,
    })
}

/// Resolve a descriptor's font-program entry when it is a stream.
fn program_stream(
    document: &Document,
    run: &Run,
    descriptor: &Dictionary,
    key: &[u8],
    what: &str,
) -> Result<Option<Dictionary>, Failure> {
    let Some(value) = descriptor.get(key) else {
        return Ok(None);
    };
    Ok(match resolve(document, run, value, what)? {
        Object::Stream(stream) => Some(stream.dict().clone()),
        _ => None,
    })
}

/// The embedded font program type: `Type1`, `TrueType`, a `/FontFile3`
/// subtype such as `Type1C`/`CIDFontType0C`/`OpenType`, or `Type3` for a
/// self-contained Type3 font.
fn embedded_program(
    document: &Document,
    run: &Run,
    dict: &Dictionary,
    subtype: Option<&str>,
    what: &str,
) -> Result<Option<String>, Failure> {
    if let Some(descriptor) = resolve_descriptor(document, run, dict, what)? {
        if program_stream(document, run, &descriptor, b"FontFile", what)?.is_some() {
            return Ok(Some("Type1".to_owned()));
        }
        if program_stream(document, run, &descriptor, b"FontFile2", what)?.is_some() {
            return Ok(Some("TrueType".to_owned()));
        }
        if let Some(stream) = program_stream(document, run, &descriptor, b"FontFile3", what)? {
            let program = dict_name(document, run, &stream, b"Subtype", what)?
                .unwrap_or_else(|| "FontFile3".to_owned());
            return Ok(Some(program));
        }
    }
    if subtype == Some("Type3") {
        return Ok(Some("Type3".to_owned()));
    }
    Ok(None)
}

/// `/Widths` length or the number of glyph widths described by `/W`.
fn widths_count(
    document: &Document,
    run: &Run,
    dict: &Dictionary,
    what: &str,
) -> Result<Option<u64>, Failure> {
    if let Some(value) = dict.get(b"Widths")
        && let Object::Array(items) = resolve(document, run, value, what)?
    {
        return Ok(Some(items.len() as u64));
    }
    let Some(value) = dict.get(b"W") else {
        return Ok(None);
    };
    let Object::Array(items) = resolve(document, run, value, what)? else {
        return Ok(None);
    };
    let mut count: u64 = 0;
    let mut index = 0;
    while index < items.len() {
        let Object::Integer(first) = resolve(document, run, &items[index], what)? else {
            break;
        };
        index += 1;
        if index >= items.len() {
            break;
        }
        match resolve(document, run, &items[index], what)? {
            Object::Array(widths) => {
                count = count.saturating_add(widths.len() as u64);
                index += 1;
            }
            Object::Integer(last) => {
                index += 1;
                if index >= items.len()
                    || !matches!(
                        resolve(document, run, &items[index], what)?,
                        Object::Integer(_) | Object::Real(_)
                    )
                {
                    break;
                }
                if last >= first {
                    let span = i128::from(last) - i128::from(first) + 1;
                    count = count.saturating_add(span.min(i128::from(u64::MAX)) as u64);
                }
                index += 1;
            }
            _ => break,
        }
    }
    Ok(Some(count))
}

/// `/DW` or the descriptor's `/MissingWidth`.
fn default_width(
    document: &Document,
    run: &Run,
    dict: &Dictionary,
    what: &str,
) -> Result<Option<i64>, Failure> {
    if let Some(width) = dict_int(document, run, dict, b"DW", what)? {
        return Ok(Some(width));
    }
    if let Some(descriptor) = resolve_descriptor(document, run, dict, what)?
        && let Some(width) = dict_int(document, run, &descriptor, b"MissingWidth", what)?
    {
        return Ok(Some(width));
    }
    Ok(None)
}

/// `/DescendantFonts` resolved and summarized.
fn descendant_fonts(
    document: &Document,
    run: &Run,
    dict: &Dictionary,
    what: &str,
) -> Result<Vec<Descendant>, Failure> {
    let Some(value) = dict.get(b"DescendantFonts") else {
        return Ok(Vec::new());
    };
    let Object::Array(items) = resolve(document, run, value, what)? else {
        return Ok(Vec::new());
    };
    if items.len() > MAX_RESOURCE_ENTRIES {
        return Err(Failure::input(format!(
            "{}: {what} /DescendantFonts has {} entries (limit {MAX_RESOURCE_ENTRIES})",
            display(run),
            items.len()
        )));
    }
    let mut descendants = Vec::with_capacity(items.len());
    for item in &items {
        let object = item.as_reference();
        let child_what = format!("{what} /DescendantFonts");
        let Object::Dictionary(font) = resolve(document, run, item, &child_what)? else {
            continue;
        };
        let subtype = dict_name(document, run, &font, b"Subtype", &child_what)?;
        let base_font = dict_name(document, run, &font, b"BaseFont", &child_what)?;
        let embedded = embedded_program(document, run, &font, subtype.as_deref(), &child_what)?;
        let widths = widths_count(document, run, &font, &child_what)?;
        let default_width = default_width(document, run, &font, &child_what)?;
        descendants.push(Descendant {
            object,
            subtype,
            base_font,
            embedded,
            widths,
            default_width,
        });
    }
    Ok(descendants)
}

fn widths_text(widths: Option<u64>, first: Option<i64>, last: Option<i64>) -> String {
    match (widths, first, last) {
        (Some(count), Some(first), Some(last)) => format!("{first}..{last} ({count})"),
        (Some(count), _, _) => count.to_string(),
        (None, _, _) => "none".to_owned(),
    }
}

fn write_json(run: &Run, rows: &[(usize, Vec<FontEntry>)]) {
    let mut out = json::buffer_stdout();
    let _ = write!(
        out,
        "{{\"file\":{},\"pages\":[",
        json::string(&display(run))
    );
    for (row_index, (page, fonts)) in rows.iter().enumerate() {
        if row_index > 0 {
            let _ = write!(out, ",");
        }
        let _ = write!(out, "{{\"page\":{page},\"fonts\":[");
        for (index, font) in fonts.iter().enumerate() {
            if index > 0 {
                let _ = write!(out, ",");
            }
            let _ = write!(out, "{{\"name\":");
            json::write_string(&mut out, &font.name);
            let _ = write!(out, ",\"object\":");
            match font.object {
                Some(id) => json::write_string(&mut out, &object_label(id)),
                None => {
                    let _ = write!(out, "null");
                }
            }
            let _ = write!(out, ",\"subtype\":");
            json::write_string_option(&mut out, font.subtype.as_deref());
            let _ = write!(out, ",\"baseFont\":");
            json::write_string_option(&mut out, font.base_font.as_deref());
            let _ = write!(out, ",\"encoding\":");
            json::write_string_option(&mut out, font.encoding.as_deref());
            let _ = write!(out, ",\"embedded\":");
            json::write_string_option(&mut out, font.embedded.as_deref());
            let _ = write!(out, ",\"toUnicode\":{},\"widths\":", font.to_unicode);
            write_count(&mut out, font.widths);
            let _ = write!(out, ",\"defaultWidth\":");
            write_int(&mut out, font.default_width);
            let _ = write!(out, ",\"firstChar\":");
            write_int(&mut out, font.first_char);
            let _ = write!(out, ",\"lastChar\":");
            write_int(&mut out, font.last_char);
            let _ = write!(out, ",\"descendants\":[");
            for (child_index, descendant) in font.descendants.iter().enumerate() {
                if child_index > 0 {
                    let _ = write!(out, ",");
                }
                let _ = write!(out, "{{\"object\":");
                match descendant.object {
                    Some(id) => json::write_string(&mut out, &object_label(id)),
                    None => {
                        let _ = write!(out, "null");
                    }
                }
                let _ = write!(out, ",\"subtype\":");
                json::write_string_option(&mut out, descendant.subtype.as_deref());
                let _ = write!(out, ",\"baseFont\":");
                json::write_string_option(&mut out, descendant.base_font.as_deref());
                let _ = write!(out, ",\"embedded\":");
                json::write_string_option(&mut out, descendant.embedded.as_deref());
                let _ = write!(out, ",\"widths\":");
                write_count(&mut out, descendant.widths);
                let _ = write!(out, ",\"defaultWidth\":");
                write_int(&mut out, descendant.default_width);
                let _ = write!(out, "}}");
            }
            let _ = write!(out, "]}}");
        }
        let _ = write!(out, "]}}");
    }
    let _ = writeln!(out, "]}}");
}

fn write_text(rows: &[(usize, Vec<FontEntry>)]) {
    let mut out = json::buffer_stdout();
    for (page, fonts) in rows {
        for font in fonts {
            let object = font.object.map_or_else(|| "-".to_owned(), object_label);
            let subtype = font.subtype.as_deref().unwrap_or("unknown");
            let base = font.base_font.as_deref().unwrap_or("none");
            let encoding = font.encoding.as_deref().unwrap_or("none");
            let embedded = font.embedded.as_deref().unwrap_or("none");
            let widths = widths_text(font.widths, font.first_char, font.last_char);
            let default = int_text(font.default_width);
            let to_unicode = yes_no(font.to_unicode);
            let _ = writeln!(
                out,
                "page {page}: /{} {object} {subtype} base {base} encoding {encoding} embedded {embedded} toUnicode {to_unicode} widths {widths} defaultWidth {default}",
                font.name,
            );
            for descendant in &font.descendants {
                let object = descendant
                    .object
                    .map_or_else(|| "-".to_owned(), object_label);
                let subtype = descendant.subtype.as_deref().unwrap_or("unknown");
                let base = descendant.base_font.as_deref().unwrap_or("none");
                let embedded = descendant.embedded.as_deref().unwrap_or("none");
                let widths = count_text(descendant.widths);
                let default = int_text(descendant.default_width);
                let _ = writeln!(
                    out,
                    "  descendant {object} {subtype} base {base} embedded {embedded} widths {widths} defaultWidth {default}",
                );
            }
        }
    }
}
