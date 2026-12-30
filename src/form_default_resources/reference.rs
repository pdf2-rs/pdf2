//! Borrowed indirect-reference resolution and shallow resource snapshots for
//! `/AcroForm /DR` reads.

use alloc::vec::Vec;

use crate::document::ObjectSource;
use crate::error::{Error, Result};
use crate::form_authoring::MAX_FORM_AUTHORING_ENTRIES;
use crate::object::{Dictionary, Object, ObjectId};

/// Number of indirect hops a resource reference chain may take before the
/// chain is refused as too deep.
const MAX_REFERENCE_DEPTH: usize = 32;

/// The next object an indirect chain points at, or the inspected terminal.
enum Step<T> {
    Next(ObjectId),
    Terminal(T),
    Uninspected,
}

/// Follow an indirect reference chain, borrowing each object through
/// [`ObjectSource::with_object`] and inspecting only the terminal object.
///
/// A chain that repeats an object id is refused as a cycle. A chain that
/// reaches its terminal only on the thirty-second hop keeps the previous
/// refusal as too deep, and the thirty-second fetch still propagates any
/// lookup error.
pub(super) fn resolve_chain<S, T>(
    source: &S,
    value: &Object,
    mut inspect: impl FnMut(&Object) -> Result<T>,
) -> Result<T>
where
    S: ObjectSource + ?Sized,
{
    let mut id = match value {
        Object::Reference(id) => *id,
        other => return inspect(other),
    };
    let mut seen = [ObjectId::new(0, 0); MAX_REFERENCE_DEPTH];
    for hop in 0..MAX_REFERENCE_DEPTH {
        if seen[..hop].contains(&id) {
            return Err(Error::malformed(
                "an indirect reference chain contains a cycle",
            ));
        }
        seen[hop] = id;
        let step = source.with_object(id, |object| match object {
            Object::Reference(next) => Ok(Step::Next(*next)),
            other if hop + 1 < MAX_REFERENCE_DEPTH => Ok(Step::Terminal(inspect(other)?)),
            _ => Ok(Step::Uninspected),
        })?;
        match step {
            Step::Next(next) => id = next,
            Step::Terminal(value) => return Ok(value),
            Step::Uninspected => break,
        }
    }
    Err(Error::malformed("an indirect reference chain is too deep"))
}

/// A shallow projection of one direct dictionary value: enough to follow a
/// reference or classify the expected scalar without cloning containers.
pub(super) enum Shallow {
    Missing,
    Null,
    Reference(ObjectId),
    Name(Vec<u8>),
    Other,
}

pub(super) fn shallow(value: Option<&Object>) -> Shallow {
    match value {
        None => Shallow::Missing,
        Some(Object::Null) => Shallow::Null,
        Some(Object::Reference(id)) => Shallow::Reference(*id),
        Some(Object::Name(name)) => Shallow::Name(name.clone()),
        Some(_) => Shallow::Other,
    }
}

/// A direct `/DR /Font` entry's shallow view: a reference to follow, an
/// inline font dictionary's needed fields, or a value that is not a font.
pub(super) enum FontEntry {
    Reference(ObjectId),
    Dictionary(FontFields),
    Other,
}

/// The font dictionary fields the read model needs, extracted while the
/// dictionary is borrowed.
pub(super) struct FontFields {
    pub(super) type_field: Shallow,
    pub(super) subtype: Shallow,
    pub(super) base_font: Shallow,
    pub(super) encoding: Encoding,
}

/// A font dictionary's `/Encoding` field, projected to only what the reader
/// inspects (a direct encoding dictionary yields just its `/BaseEncoding`).
pub(super) enum Encoding {
    Missing,
    Null,
    Reference(ObjectId),
    Name(Vec<u8>),
    Stream,
    Dictionary(Shallow),
    Other,
}

fn encoding_of(value: Option<&Object>) -> Encoding {
    match value {
        None => Encoding::Missing,
        Some(Object::Null) => Encoding::Null,
        Some(Object::Reference(id)) => Encoding::Reference(*id),
        Some(Object::Name(name)) => Encoding::Name(name.clone()),
        Some(Object::Stream(_)) => Encoding::Stream,
        Some(Object::Dictionary(dict)) => Encoding::Dictionary(shallow(dict.get(b"BaseEncoding"))),
        Some(_) => Encoding::Other,
    }
}

pub(super) fn font_fields(dict: &Dictionary) -> FontFields {
    FontFields {
        type_field: shallow(dict.get(b"Type")),
        subtype: shallow(dict.get(b"Subtype")),
        base_font: shallow(dict.get(b"BaseFont")),
        encoding: encoding_of(dict.get(b"Encoding")),
    }
}

pub(super) fn font_entry_snapshot(value: &Object) -> FontEntry {
    match value {
        Object::Reference(id) => FontEntry::Reference(*id),
        Object::Dictionary(dict) => FontEntry::Dictionary(font_fields(dict)),
        _ => FontEntry::Other,
    }
}

pub(super) fn snapshot_font_category(dict: &Dictionary) -> Vec<(Vec<u8>, FontEntry)> {
    dict.entries()
        .iter()
        .map(|(key, value)| (key.clone(), font_entry_snapshot(value)))
        .collect()
}

/// A direct `/DR /ColorSpace` entry's shallow view; checking an alias only
/// needs the terminal variant, not the colour space object itself.
#[derive(Clone, Copy)]
pub(super) enum ColorValue {
    Reference(ObjectId),
    Null,
    Name,
    Array,
    Dictionary,
    Stream,
    Other,
}

pub(super) fn color_value(value: &Object) -> ColorValue {
    match value {
        Object::Reference(id) => ColorValue::Reference(*id),
        Object::Null => ColorValue::Null,
        Object::Name(_) => ColorValue::Name,
        Object::Array(_) => ColorValue::Array,
        Object::Dictionary(_) => ColorValue::Dictionary,
        Object::Stream(_) => ColorValue::Stream,
        _ => ColorValue::Other,
    }
}

pub(super) fn snapshot_color_category(dict: &Dictionary) -> Vec<(Vec<u8>, ColorValue)> {
    dict.entries()
        .iter()
        .map(|(key, value)| (key.clone(), color_value(value)))
        .collect()
}

pub(super) type Entries<T> = Vec<(Vec<u8>, T)>;
pub(super) type Snapshot<T> = fn(&Dictionary) -> Entries<T>;

/// A `/DR` resource category: missing, null, a reference to resolve later, an
/// inline dictionary already snapshotted, or a non-dictionary value.
pub(super) enum Category<T> {
    Missing,
    Null,
    Reference(ObjectId),
    Entries(Entries<T>),
    Other,
}

pub(super) fn category_of<T>(value: Option<&Object>, snapshot: Snapshot<T>) -> Category<T> {
    match value {
        None => Category::Missing,
        Some(Object::Null) => Category::Null,
        Some(Object::Reference(id)) => Category::Reference(*id),
        Some(Object::Dictionary(dict)) => Category::Entries(snapshot(dict)),
        Some(_) => Category::Other,
    }
}

pub(super) fn bounded_count(count: usize, what: &'static str) -> Result<()> {
    if count > MAX_FORM_AUTHORING_ENTRIES {
        return Err(Error::TooMany {
            what,
            limit: MAX_FORM_AUTHORING_ENTRIES,
        });
    }
    Ok(())
}

/// Resolve one resource category dictionary, snapshot its entries, and apply
/// its entry cap before any alias is resolved.
pub(super) fn category_entries<S, T>(
    source: &S,
    category: Category<T>,
    what: &'static str,
    message: &'static str,
    snapshot: Snapshot<T>,
) -> Result<Entries<T>>
where
    S: ObjectSource + ?Sized,
{
    let entries = match category {
        Category::Missing | Category::Null => return Ok(Vec::new()),
        Category::Entries(entries) => entries,
        Category::Other => return Err(Error::malformed(message)),
        Category::Reference(id) => {
            let resolved = resolve_chain(source, &Object::Reference(id), |object| match object {
                Object::Dictionary(dict) => Ok(Some(snapshot(dict))),
                Object::Null => Ok(None),
                _ => Err(Error::malformed(message)),
            })?;
            match resolved {
                Some(entries) => entries,
                None => return Ok(Vec::new()),
            }
        }
    };
    bounded_count(entries.len(), what)?;
    Ok(entries)
}
