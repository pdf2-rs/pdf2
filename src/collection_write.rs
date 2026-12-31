//! Writing the catalog's `/Collection` dictionary (§12.3.5).

use crate::collection::{Collection, CollectionField, CollectionSort};
use crate::collection_colors::{CollectionColors, validate_color};
use crate::collection_split::{CollectionSplit, validate_direction, validate_position};
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object};

const MAX_ENTRIES: usize = 4096;

fn checked_name(text: &str, what: &'static str) -> Result<()> {
    if text.is_empty() {
        return Err(Error::malformed(what));
    }
    crate::caps::check_text(text)
}

fn sort_dictionary(sort: &CollectionSort) -> Result<Dictionary> {
    checked_name(&sort.key, "a collection sort key must not be empty")?;
    let mut dict = Dictionary::new();
    dict.insert("S", Object::name(sort.key.as_bytes().to_vec()));
    dict.insert("A", Object::Boolean(sort.ascending));
    Ok(dict)
}

fn field_dictionary(field: &CollectionField) -> Result<Dictionary> {
    checked_name(&field.name, "a collection field name must not be empty")?;
    if !matches!(field.subtype.as_str(), "S" | "D" | "N") {
        return Err(Error::malformed(
            "a collection field /Subtype must be S, D or N",
        ));
    }
    let mut dict = Dictionary::new();
    dict.insert("Subtype", Object::name(field.subtype.as_bytes().to_vec()));
    if let Some(order) = field.order {
        dict.insert("Order", Object::Integer(order));
    }
    if field.read_only {
        dict.insert("ReadOnly", Object::Boolean(true));
    }
    if field.hidden {
        dict.insert("Hidden", Object::Boolean(true));
    }
    if field.editable {
        dict.insert("Editable", Object::Boolean(true));
    }
    Ok(dict)
}

/// Build the `/Collection` dictionary for `collection`, or `None` when the
/// value carries no view, sort or schema fields.
pub(crate) fn collection_dictionary(collection: &Collection) -> Result<Option<Dictionary>> {
    if collection.view.is_none() && collection.sort.is_none() && collection.fields.is_empty() {
        return Ok(None);
    }
    if collection.fields.len() > MAX_ENTRIES {
        return Err(Error::TooMany {
            what: "/Collection /Schema entries",
            limit: MAX_ENTRIES,
        });
    }
    let mut dict = Dictionary::new();
    if let Some(view) = &collection.view {
        if !matches!(view.as_str(), "D" | "T" | "H") {
            return Err(Error::malformed("a collection /View must be D, T or H"));
        }
        dict.insert("View", Object::name(view.as_bytes().to_vec()));
    }
    if let Some(sort) = &collection.sort {
        dict.insert("Sort", Object::Dictionary(sort_dictionary(sort)?));
    }
    if !collection.fields.is_empty() {
        let mut schema = Dictionary::new();
        let mut seen = alloc::collections::BTreeSet::new();
        for field in &collection.fields {
            checked_name(&field.name, "a collection field name must not be empty")?;
            if !seen.insert(field.name.clone()) {
                return Err(Error::malformed("collection field names must be unique"));
            }
            schema.insert(
                field.name.as_bytes().to_vec(),
                Object::Dictionary(field_dictionary(field)?),
            );
        }
        dict.insert("Schema", Object::Dictionary(schema));
    }
    Ok(Some(dict))
}

fn color_array(color: [f64; 3]) -> Result<Object> {
    validate_color(color)?;
    Ok(Object::Array(color.into_iter().map(Object::Real).collect()))
}

/// Build the `/Collection /Colors` dictionary for `colors`, or `None` when no
/// color is set.
pub(crate) fn collection_colors_dictionary(
    colors: &CollectionColors,
) -> Result<Option<Dictionary>> {
    if colors.background.is_none()
        && colors.card_background.is_none()
        && colors.card_border.is_none()
        && colors.primary_text.is_none()
        && colors.secondary_text.is_none()
    {
        return Ok(None);
    }
    let mut dict = Dictionary::new();
    dict.insert("Type", Object::name(b"CollectionColors".to_vec()));
    if let Some(color) = colors.background {
        dict.insert("Background", color_array(color)?);
    }
    if let Some(color) = colors.card_background {
        dict.insert("CardBackground", color_array(color)?);
    }
    if let Some(color) = colors.card_border {
        dict.insert("CardBorder", color_array(color)?);
    }
    if let Some(color) = colors.primary_text {
        dict.insert("PrimaryText", color_array(color)?);
    }
    if let Some(color) = colors.secondary_text {
        dict.insert("SecondaryText", color_array(color)?);
    }
    Ok(Some(dict))
}

/// Build the `/Collection /Split` dictionary for `split`, or `None` when
/// neither direction nor position is set.
pub(crate) fn collection_split_dictionary(split: &CollectionSplit) -> Result<Option<Dictionary>> {
    if split.direction.is_none() && split.position.is_none() {
        return Ok(None);
    }
    let mut dict = Dictionary::new();
    dict.insert("Type", Object::name(b"CollectionSplit".to_vec()));
    if let Some(direction) = &split.direction {
        validate_direction(direction)?;
        dict.insert("Direction", Object::name(direction.as_bytes().to_vec()));
    }
    if let Some(position) = split.position {
        validate_position(position)?;
        dict.insert("Position", Object::Real(position));
    }
    Ok(Some(dict))
}
