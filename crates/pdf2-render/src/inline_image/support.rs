//! Inline-image dictionary helpers: filter abbreviations and named colour
//! spaces resolved through the current resources (`8.9.7`).

use pdf2::{Dictionary, Document, Object};

/// Is this `/ColorSpace` name one of the device abbreviations or names?
/// Named colour spaces from the page's `/Resources /ColorSpace` are the names
/// not in this list.
fn is_builtin_light_space(name: &[u8]) -> bool {
    matches!(
        name,
        b"DeviceGray"
            | b"DeviceRGB"
            | b"DeviceCMYK"
            | b"G"
            | b"RGB"
            | b"CMYK"
            | b"CalGray"
            | b"CalRGB"
    )
}

/// Replace an inline image's named `/ColorSpace` with the object the current
/// resources' `/ColorSpace` dictionary names (8.9.7). A name that resolves to
/// nothing is left alone, so the decoder refuses it by name.
pub(super) fn resolve_resource_colour_space(
    document: &Document,
    resources: Option<&Dictionary>,
    dict: &mut Dictionary,
) -> crate::Result<()> {
    let Some(Object::Name(name)) = dict.get(b"ColorSpace") else {
        return Ok(());
    };
    if is_builtin_light_space(name) {
        return Ok(());
    }
    let name = name.clone();
    let Some(resources) = resources else {
        return Ok(());
    };
    let Some(entry) = resources.get(b"ColorSpace") else {
        return Ok(());
    };
    let spaces = match crate::image::resolve(document, Some(entry))? {
        Object::Dictionary(spaces) => spaces,
        _ => return Ok(()),
    };
    let Some(value) = spaces.get(name.as_slice()) else {
        return Ok(());
    };
    let value = crate::image::resolve(document, Some(value))?;
    if matches!(value, Object::Null) {
        return Ok(());
    }
    dict.insert(b"ColorSpace".to_vec(), value);
    Ok(())
}

const FILTER_NAMES: &[(&[u8], &[u8])] = &[
    (b"AHx", b"ASCIIHexDecode"),
    (b"A85", b"ASCII85Decode"),
    (b"LZW", b"LZWDecode"),
    (b"Fl", b"FlateDecode"),
    (b"RL", b"RunLengthDecode"),
    (b"CCF", b"CCITTFaxDecode"),
    (b"DCT", b"DCTDecode"),
];

fn canonical_filter_name(name: &[u8]) -> Option<&'static [u8]> {
    FILTER_NAMES
        .iter()
        .find(|(short, _)| *short == name)
        .map(|(_, full)| *full)
}

pub(super) fn canonicalize_filter(value: &mut Object) {
    match value {
        Object::Name(name) => {
            if let Some(canonical) = canonical_filter_name(name) {
                *name = canonical.to_vec();
            }
        }
        Object::Array(items) => {
            for item in items {
                if let Object::Name(name) = item
                    && let Some(canonical) = canonical_filter_name(name)
                {
                    *name = canonical.to_vec();
                }
            }
        }
        _ => {}
    }
}

pub(super) fn filter_names(dict: &Dictionary) -> crate::Result<Vec<Vec<u8>>> {
    match dict.get(b"Filter") {
        None | Some(Object::Null) => Ok(Vec::new()),
        Some(Object::Name(name)) => Ok(vec![name.clone()]),
        Some(Object::Array(items)) => items
            .iter()
            .map(|item| match item {
                Object::Name(name) => Ok(name.clone()),
                _ => Err(pdf2::Error::malformed(
                    "/Filter array entries must be names",
                )),
            })
            .collect(),
        Some(_) => Err(pdf2::Error::malformed(
            "/Filter must be a name or an array of names",
        )),
    }
}
