//! `images`: image XObjects and inline images used by selected pages.

use std::io::Write as _;

use pdf2::{Dictionary, Document, Object, ObjectId};

use crate::args::{Failure, Run, Selection};
use crate::commands::{at, display, open};
use crate::inspect::{
    check_entries, dict_bool, dict_int, dict_name, int_text, name_text, object_label, resolve,
    resolve_subdict, selected_pages, write_int,
};
use crate::json;

/// One image discovered on a page.
struct ImageEntry {
    name: Option<String>,
    object: Option<ObjectId>,
    inline: bool,
    width: Option<i64>,
    height: Option<i64>,
    bits_per_component: Option<i64>,
    color_space: Option<String>,
    filters: Vec<String>,
    mask: Option<String>,
    predictor: Option<i64>,
    interpolate: bool,
}

/// Metadata shared by resource and inline images.
struct ImageDetails {
    width: Option<i64>,
    height: Option<i64>,
    bits_per_component: Option<i64>,
    color_space: Option<String>,
    filters: Vec<String>,
    mask: Option<String>,
    predictor: Option<i64>,
    interpolate: bool,
}

/// Run `images` for the selected pages.
pub fn run(run: &Run, selection: Selection) -> Result<(), Failure> {
    let document = open(run)?;
    let pages = selected_pages(&document, run, selection)?;
    let mut rows = Vec::with_capacity(pages.len());
    for page_number in pages {
        let page = document
            .page(page_number - 1)
            .map_err(|error| at(run, error))?;
        let mut images = resource_images(&document, run, &page, page_number)?;
        let content = document
            .page_content(&page)
            .map_err(|error| at(run, error))?;
        for dict in crate::inspect_inline::inline_dicts(run, &content, page_number)? {
            let what = format!("page {page_number} inline image");
            let details = extract_image(&document, run, &dict, &what)?;
            images.push(ImageEntry {
                name: None,
                object: None,
                inline: true,
                width: details.width,
                height: details.height,
                bits_per_component: details.bits_per_component,
                color_space: details.color_space,
                filters: details.filters,
                mask: details.mask,
                predictor: details.predictor,
                interpolate: details.interpolate,
            });
        }
        rows.push((page_number, images));
    }
    if run.json {
        write_json(run, &rows);
    } else {
        write_text(&rows);
    }
    Ok(())
}

/// Image XObjects listed in the page's effective `/Resources /XObject`.
fn resource_images(
    document: &Document,
    run: &Run,
    page: &pdf2::Page,
    page_number: usize,
) -> Result<Vec<ImageEntry>, Failure> {
    let Some(xobjects) = resolve_subdict(
        document,
        run,
        page.resources.as_ref(),
        b"XObject",
        page_number,
    )?
    else {
        return Ok(Vec::new());
    };
    check_entries(run, page_number, "/Resources /XObject", xobjects.len())?;
    let mut entries = Vec::new();
    for (name, value) in xobjects.entries() {
        let what = format!("page {page_number} /XObject /{}", name_text(name));
        let object = value.as_reference();
        let resolved = resolve(document, run, value, &what)?;
        let (dict, is_image) = match &resolved {
            Object::Stream(stream) => {
                let dict = stream.dict();
                let subtype = dict_name(document, run, dict, b"Subtype", &what)?;
                (dict, subtype.as_deref() == Some("Image"))
            }
            Object::Dictionary(dict) => {
                let subtype = dict_name(document, run, dict, b"Subtype", &what)?;
                (dict, subtype.as_deref() == Some("Image"))
            }
            _ => continue,
        };
        if !is_image {
            continue;
        }
        let details = extract_image(document, run, dict, &what)?;
        entries.push(ImageEntry {
            name: Some(name_text(name)),
            object,
            inline: false,
            width: details.width,
            height: details.height,
            bits_per_component: details.bits_per_component,
            color_space: details.color_space,
            filters: details.filters,
            mask: details.mask,
            predictor: details.predictor,
            interpolate: details.interpolate,
        });
    }
    Ok(entries)
}

/// Extract the metadata fields from one image dictionary (resource or inline).
fn extract_image(
    document: &Document,
    run: &Run,
    dict: &Dictionary,
    what: &str,
) -> Result<ImageDetails, Failure> {
    let width = dict_int(document, run, dict, b"Width", what)?;
    let height = dict_int(document, run, dict, b"Height", what)?;
    let bits_per_component = dict_int(document, run, dict, b"BitsPerComponent", what)?;
    let color_space = color_space_label(document, run, dict.get(b"ColorSpace"), what, 0)?;
    let filters = filter_names(document, run, dict.get(b"Filter"), what)?;
    let predictor = predictor_of(document, run, dict.get(b"DecodeParms"), what)?;
    let interpolate = dict_bool(document, run, dict, b"Interpolate", what)?.unwrap_or(false);
    let mask = mask_label(document, run, dict, what)?;
    Ok(ImageDetails {
        width,
        height,
        bits_per_component,
        color_space,
        filters,
        mask,
        predictor,
        interpolate,
    })
}

/// `/ColorSpace` as a readable summary such as `DeviceRGB` or `Indexed(DeviceRGB)`.
fn color_space_label(
    document: &Document,
    run: &Run,
    value: Option<&Object>,
    what: &str,
    depth: usize,
) -> Result<Option<String>, Failure> {
    if depth > 8 {
        return Ok(None);
    }
    let Some(value) = value else {
        return Ok(None);
    };
    match resolve(document, run, value, what)? {
        Object::Null => Ok(None),
        Object::Name(name) => Ok(Some(name_text(&name))),
        Object::Array(items) => {
            let Some(first) = items.first() else {
                return Ok(None);
            };
            let Object::Name(name) = resolve(document, run, first, what)? else {
                return Ok(None);
            };
            let kind = name_text(&name);
            match kind.as_str() {
                "ICCBased" | "CalRGB" | "CalGray" | "Lab" | "Pattern" => Ok(Some(kind)),
                "Indexed" => {
                    let base = match items.get(1) {
                        Some(base) => {
                            color_space_label(document, run, Some(base), what, depth + 1)?
                                .unwrap_or_default()
                        }
                        None => String::new(),
                    };
                    Ok(Some(if base.is_empty() {
                        "Indexed".to_owned()
                    } else {
                        format!("Indexed({base})")
                    }))
                }
                "Separation" => {
                    let spot = match items.get(1) {
                        Some(value) => match resolve(document, run, value, what)? {
                            Object::Name(name) => name_text(&name),
                            _ => String::new(),
                        },
                        None => String::new(),
                    };
                    Ok(Some(if spot.is_empty() {
                        "Separation".to_owned()
                    } else {
                        format!("Separation({spot})")
                    }))
                }
                "DeviceN" => {
                    let mut names = Vec::new();
                    if let Some(value) = items.get(1)
                        && let Object::Array(list) = resolve(document, run, value, what)?
                    {
                        for item in &list {
                            if let Object::Name(name) = resolve(document, run, item, what)? {
                                names.push(name_text(&name));
                            }
                        }
                    }
                    Ok(Some(if names.is_empty() {
                        "DeviceN".to_owned()
                    } else {
                        format!("DeviceN({})", names.join(","))
                    }))
                }
                _ => Ok(Some(kind)),
            }
        }
        _ => Ok(None),
    }
}

/// The `/Filter` names, with abbreviated inline filter names expanded.
fn filter_names(
    document: &Document,
    run: &Run,
    value: Option<&Object>,
    what: &str,
) -> Result<Vec<String>, Failure> {
    let Some(value) = value else {
        return Ok(Vec::new());
    };
    match resolve(document, run, value, what)? {
        Object::Null => Ok(Vec::new()),
        Object::Name(name) => Ok(vec![canonical_filter(&name)]),
        Object::Array(items) => {
            check_entries(run, 0, "a /Filter chain", items.len())?;
            let mut names = Vec::with_capacity(items.len());
            for item in &items {
                match resolve(document, run, item, what)? {
                    Object::Name(name) => names.push(canonical_filter(&name)),
                    Object::Null => {}
                    _ => {
                        return Err(Failure::input(format!(
                            "{}: {what} /Filter array entry is not a name",
                            display(run)
                        )));
                    }
                }
            }
            Ok(names)
        }
        _ => Err(Failure::input(format!(
            "{}: {what} /Filter is not a name or array of names",
            display(run)
        ))),
    }
}

fn canonical_filter(name: &[u8]) -> String {
    let mapped: &[u8] = match name {
        b"Fl" => b"FlateDecode",
        b"LZW" => b"LZWDecode",
        b"A85" => b"ASCII85Decode",
        b"AHx" => b"ASCIIHexDecode",
        b"RL" => b"RunLengthDecode",
        b"CCF" => b"CCITTFaxDecode",
        b"DCT" => b"DCTDecode",
        b"JPX" => b"JPXDecode",
        b"JBIG2" => b"JBIG2Decode",
        other => other,
    };
    name_text(mapped)
}

/// The first `/Predictor` stated in `/DecodeParms` (`dict` or array form).
fn predictor_of(
    document: &Document,
    run: &Run,
    value: Option<&Object>,
    what: &str,
) -> Result<Option<i64>, Failure> {
    let Some(value) = value else {
        return Ok(None);
    };
    match resolve(document, run, value, what)? {
        Object::Dictionary(parms) => predictor_in_dict(document, run, &parms, what),
        Object::Array(items) => {
            for item in &items {
                if let Object::Dictionary(parms) = resolve(document, run, item, what)?
                    && let Some(predictor) = predictor_in_dict(document, run, &parms, what)?
                {
                    return Ok(Some(predictor));
                }
            }
            Ok(None)
        }
        _ => Ok(None),
    }
}

fn predictor_in_dict(
    document: &Document,
    run: &Run,
    dict: &Dictionary,
    what: &str,
) -> Result<Option<i64>, Failure> {
    let Some(value) = dict.get(b"Predictor") else {
        return Ok(None);
    };
    Ok(match resolve(document, run, value, what)? {
        Object::Integer(predictor) => Some(predictor),
        _ => None,
    })
}

/// A summary of the image's mask entries: `imageMask`, `softMask`,
/// `stencilMask` and `colorKey`, joined with `+` when several are present.
fn mask_label(
    document: &Document,
    run: &Run,
    dict: &Dictionary,
    what: &str,
) -> Result<Option<String>, Failure> {
    let mut parts = Vec::new();
    if dict_bool(document, run, dict, b"ImageMask", what)?.unwrap_or(false) {
        parts.push("imageMask");
    }
    if let Some(value) = dict.get(b"SMask")
        && !matches!(resolve(document, run, value, what)?, Object::Null)
    {
        parts.push("softMask");
    }
    if let Some(value) = dict.get(b"Mask") {
        match resolve(document, run, value, what)? {
            Object::Null => {}
            Object::Array(_) => parts.push("colorKey"),
            _ => parts.push("stencilMask"),
        }
    }
    if parts.is_empty() {
        Ok(None)
    } else {
        Ok(Some(parts.join("+")))
    }
}

fn write_json(run: &Run, rows: &[(usize, Vec<ImageEntry>)]) {
    let mut out = json::buffer_stdout();
    let _ = write!(
        out,
        "{{\"file\":{},\"pages\":[",
        json::string(&display(run))
    );
    for (row_index, (page, images)) in rows.iter().enumerate() {
        if row_index > 0 {
            let _ = write!(out, ",");
        }
        let _ = write!(out, "{{\"page\":{page},\"images\":[");
        for (index, image) in images.iter().enumerate() {
            if index > 0 {
                let _ = write!(out, ",");
            }
            let _ = write!(out, "{{\"name\":");
            json::write_string_option(&mut out, image.name.as_deref());
            let _ = write!(out, ",\"object\":");
            match image.object {
                Some(id) => json::write_string(&mut out, &object_label(id)),
                None => {
                    let _ = write!(out, "null");
                }
            }
            let _ = write!(out, ",\"inline\":{},\"width\":", image.inline);
            write_int(&mut out, image.width);
            let _ = write!(out, ",\"height\":");
            write_int(&mut out, image.height);
            let _ = write!(out, ",\"bitsPerComponent\":");
            write_int(&mut out, image.bits_per_component);
            let _ = write!(out, ",\"colorSpace\":");
            json::write_string_option(&mut out, image.color_space.as_deref());
            let _ = write!(out, ",\"filters\":[");
            for (filter_index, filter) in image.filters.iter().enumerate() {
                if filter_index > 0 {
                    let _ = write!(out, ",");
                }
                json::write_string(&mut out, filter);
            }
            let _ = write!(out, "],\"mask\":");
            json::write_string_option(&mut out, image.mask.as_deref());
            let _ = write!(out, ",\"predictor\":");
            write_int(&mut out, image.predictor);
            let _ = write!(out, ",\"interpolate\":{}}}", image.interpolate);
        }
        let _ = write!(out, "]}}");
    }
    let _ = writeln!(out, "]}}");
}

fn write_text(rows: &[(usize, Vec<ImageEntry>)]) {
    let mut out = json::buffer_stdout();
    for (page, images) in rows {
        for image in images {
            let _ = write!(out, "page {page}: ");
            if image.inline {
                let _ = write!(out, "inline ");
            } else {
                if let Some(name) = &image.name {
                    let _ = write!(out, "/{name} ");
                }
                match image.object {
                    Some(id) => {
                        let _ = write!(out, "{} ", object_label(id));
                    }
                    None => {
                        let _ = write!(out, "- ");
                    }
                }
            }
            let filters = if image.filters.is_empty() {
                "none".to_owned()
            } else {
                image.filters.join(",")
            };
            let _ = writeln!(
                out,
                "{}x{} bpc {} color {} filters {} mask {} predictor {} interpolate {}",
                int_text(image.width),
                int_text(image.height),
                int_text(image.bits_per_component),
                image.color_space.as_deref().unwrap_or("none"),
                filters,
                image.mask.as_deref().unwrap_or("none"),
                int_text(image.predictor),
                crate::inspect::yes_no(image.interpolate),
            );
        }
    }
}
