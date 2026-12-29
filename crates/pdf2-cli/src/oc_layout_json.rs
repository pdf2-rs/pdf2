//! JSON parsing for optional-content configuration layout entries

use pdf2::{ObjectId, OcOrderEntry, OptionalContentLayout, OptionalContentListMode};

use crate::authoring_wave11_json::{field_value, optional_string};
use crate::json_parse::Value;
use crate::outlines_edit::string_field;

const MAX_ENTRIES: usize = 4096;
const MAX_DEPTH: usize = 64;

/// One raw `/Order` entry: an object id string or a nested array.
#[derive(Debug)]
pub(crate) enum RawOrderEntry {
    /// An object id string, resolved later.
    Group(String),
    /// A nested array of entries.
    Array(Vec<RawOrderEntry>),
}

/// Layout fields parsed from JSON before ids or names resolve to groups.
#[derive(Debug, Default)]
pub(crate) struct RawLayout {
    /// `/Order` tree with raw group strings.
    pub(crate) order: Vec<RawOrderEntry>,
    /// `/RBGroups` arrays of raw group strings.
    pub(crate) rbgroups: Vec<Vec<String>>,
    /// `/Locked` raw group strings.
    pub(crate) locked: Vec<String>,
    /// `/ListMode`.
    pub(crate) list_mode: OptionalContentListMode,
    /// Whether any layout field appeared in the JSON object.
    pub(crate) present: bool,
}

fn take_entry(budget: &mut usize, path: &str) -> Result<(), String> {
    if *budget == 0 {
        return Err(format!(
            "{path}: too many layout entries (limit {MAX_ENTRIES})"
        ));
    }
    *budget -= 1;
    Ok(())
}

fn order_array(
    items: &[Value],
    path: &str,
    depth: usize,
    budget: &mut usize,
) -> Result<Vec<RawOrderEntry>, String> {
    if depth > MAX_DEPTH {
        return Err(format!("{path}: nesting is deeper than {MAX_DEPTH} levels"));
    }
    let mut out = Vec::with_capacity(items.len());
    for (index, item) in items.iter().enumerate() {
        take_entry(budget, path)?;
        let item_path = format!("{path}[{index}]");
        match item {
            Value::String(text) => out.push(RawOrderEntry::Group(text.clone())),
            Value::Array(nested) => out.push(RawOrderEntry::Array(order_array(
                nested,
                &item_path,
                depth + 1,
                budget,
            )?)),
            _ => {
                return Err(format!(
                    "{item_path}: `order` entries must be object id strings or arrays"
                ));
            }
        }
    }
    Ok(out)
}

/// Parse optional `order`, `rbgroups`, `locked` and `listMode` fields.
pub(crate) fn parse_layout(fields: &[(String, Value)], path: &str) -> Result<RawLayout, String> {
    let present = fields
        .iter()
        .any(|(key, _)| matches!(key.as_str(), "order" | "rbgroups" | "locked" | "listMode"));
    let list_mode = match optional_string(fields, "listMode", path)?.as_deref() {
        None | Some("AllPages") => OptionalContentListMode::AllPages,
        Some("VisiblePages") => OptionalContentListMode::VisiblePages,
        Some(other) => {
            return Err(format!(
                "{path}: `listMode` must be AllPages or VisiblePages, got `{other}`"
            ));
        }
    };
    let mut budget = MAX_ENTRIES;
    let mut order = Vec::new();
    if let Some(value) = field_value(fields, "order") {
        match value {
            Value::Null => {}
            Value::Array(items) => {
                order = order_array(items, &format!("{path}.order"), 1, &mut budget)?;
            }
            _ => {
                return Err(format!(
                    "{path}: `order` must be an array of object ids or arrays"
                ));
            }
        }
    }
    let mut rbgroups = Vec::new();
    if let Some(value) = field_value(fields, "rbgroups") {
        match value {
            Value::Null => {}
            Value::Array(groups) => {
                if groups.len() > MAX_ENTRIES {
                    return Err(format!(
                        "{path}: too many `rbgroups` entries ({MAX_ENTRIES} max)"
                    ));
                }
                for (group_index, group) in groups.iter().enumerate() {
                    let group_path = format!("{path}.rbgroups[{group_index}]");
                    let Value::Array(items) = group else {
                        return Err(format!(
                            "{group_path}: each `rbgroups` entry must be an array of object ids"
                        ));
                    };
                    let mut ids = Vec::with_capacity(items.len());
                    for (index, item) in items.iter().enumerate() {
                        take_entry(&mut budget, &group_path)?;
                        let item_path = format!("{group_path}[{index}]");
                        ids.push(string_field(item, &item_path, "rbgroups")?.to_owned());
                    }
                    rbgroups.push(ids);
                }
            }
            _ => {
                return Err(format!(
                    "{path}: `rbgroups` must be an array of arrays of object ids"
                ));
            }
        }
    }
    let mut locked = Vec::new();
    if let Some(value) = field_value(fields, "locked") {
        match value {
            Value::Null => {}
            Value::Array(items) => {
                for (index, item) in items.iter().enumerate() {
                    take_entry(&mut budget, &format!("{path}.locked[{index}]"))?;
                    let item_path = format!("{path}.locked[{index}]");
                    locked.push(string_field(item, &item_path, "locked")?.to_owned());
                }
            }
            _ => {
                return Err(format!("{path}: `locked` must be an array of object ids"));
            }
        }
    }
    Ok(RawLayout {
        order,
        rbgroups,
        locked,
        list_mode,
        present,
    })
}

fn resolve_order<E>(
    entries: &[RawOrderEntry],
    path: &str,
    resolve_id: &mut impl FnMut(&str, &str, &str) -> Result<ObjectId, E>,
) -> Result<Vec<OcOrderEntry>, E> {
    let mut out = Vec::with_capacity(entries.len());
    for (index, entry) in entries.iter().enumerate() {
        let item_path = format!("{path}[{index}]");
        out.push(match entry {
            RawOrderEntry::Group(text) => {
                OcOrderEntry::Group(resolve_id(text, &item_path, "order")?)
            }
            RawOrderEntry::Array(nested) => {
                OcOrderEntry::Array(resolve_order(nested, &item_path, resolve_id)?)
            }
        });
    }
    Ok(out)
}

/// Resolve raw layout strings into group ids with `resolve_id`.
pub(crate) fn resolve_layout<E>(
    raw: &RawLayout,
    path: &str,
    mut resolve_id: impl FnMut(&str, &str, &str) -> Result<ObjectId, E>,
) -> Result<OptionalContentLayout, E> {
    let order = resolve_order(&raw.order, &format!("{path}.order"), &mut resolve_id)?;
    let mut rbgroups = Vec::with_capacity(raw.rbgroups.len());
    for (group_index, group) in raw.rbgroups.iter().enumerate() {
        let group_path = format!("{path}.rbgroups[{group_index}]");
        let mut ids = Vec::with_capacity(group.len());
        for (index, text) in group.iter().enumerate() {
            ids.push(resolve_id(
                text,
                &format!("{group_path}[{index}]"),
                "rbgroups",
            )?);
        }
        rbgroups.push(ids);
    }
    let mut locked = Vec::with_capacity(raw.locked.len());
    for (index, text) in raw.locked.iter().enumerate() {
        locked.push(resolve_id(
            text,
            &format!("{path}.locked[{index}]"),
            "locked",
        )?);
    }
    Ok(OptionalContentLayout {
        order,
        rbgroups,
        locked,
        list_mode: raw.list_mode,
    })
}
