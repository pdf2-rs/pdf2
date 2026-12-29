//! JSON shape for the wave 17 `edit-document-organization` command.

use pdf2::{
    ArticleBeadEntry, ArticleThreadEntry, DocumentPartEntry, ObjectId, OptionalContentBaseState,
    OptionalContentConfiguration, OptionalContentCreatorInfo, OptionalContentGroupSpec,
    OptionalContentLayout, OptionalContentUsage, OptionalContentUsageState, Rect,
};

use crate::authoring_wave11_json::{check_keys, field_value, optional_string};
use crate::json_parse::Value;
use crate::oc_layout_json;
use crate::outlines_edit::{object_fields, page_number, string_field};

/// Optional content group changes applied in declaration order.
#[derive(Debug, Default)]
pub(crate) struct GroupOps {
    pub(crate) add: Vec<OptionalContentGroupSpec>,
    pub(crate) update: Vec<(ObjectId, OptionalContentGroupSpec)>,
    pub(crate) remove: Vec<ObjectId>,
}

/// Named configurations and the selected configuration.
#[derive(Debug)]
pub(crate) struct ConfigurationsSpec {
    pub(crate) configurations: Vec<OptionalContentConfiguration>,
    pub(crate) layouts: Vec<OptionalContentLayout>,
    pub(crate) selected: Option<String>,
}

/// Parsed document organization updates.
#[derive(Debug, Default)]
pub(crate) struct OrganizationSpec {
    pub(crate) document_parts: Option<Option<Vec<DocumentPartEntry>>>,
    pub(crate) threads: Option<Option<Vec<ArticleThreadEntry>>>,
    pub(crate) groups: Option<Option<GroupOps>>,
    pub(crate) configurations: Option<Option<ConfigurationsSpec>>,
}

fn bool_value(value: &Value, path: &str, key: &str) -> Result<bool, String> {
    match value {
        Value::Bool(flag) => Ok(*flag),
        _ => Err(format!("{path}: `{key}` must be true or false")),
    }
}

fn id_value(text: &str, path: &str, key: &str) -> Result<ObjectId, String> {
    let mut parts = text.split_whitespace();
    let number = parts
        .next()
        .and_then(|part| part.parse::<u32>().ok())
        .ok_or_else(|| format!("{path}: `{key}` must be an object id `number generation`"))?;
    let generation = match parts.next() {
        Some(part) => part
            .parse::<u16>()
            .map_err(|_| format!("{path}: `{key}` must be an object id `number generation`"))?,
        None => 0,
    };
    if parts.next().is_some() {
        return Err(format!(
            "{path}: `{key}` must be an object id `number generation`"
        ));
    }
    Ok(ObjectId::new(number, generation))
}

fn id_field(fields: &[(String, Value)], key: &str, path: &str) -> Result<ObjectId, String> {
    let value = field_value(fields, key).ok_or_else(|| format!("{path}: missing `{key}`"))?;
    let text = string_field(value, path, key)?;
    id_value(text, path, key)
}

fn id_array(fields: &[(String, Value)], key: &str, path: &str) -> Result<Vec<ObjectId>, String> {
    let Some(value) = field_value(fields, key) else {
        return Ok(Vec::new());
    };
    let Value::Array(items) = value else {
        return Err(format!("{path}: `{key}` must be an array of object ids"));
    };
    if items.len() > 4096 {
        return Err(format!("{path}: too many entries in `{key}`"));
    }
    let mut ids = Vec::with_capacity(items.len());
    for (index, item) in items.iter().enumerate() {
        let item_path = format!("{path}.{key}[{index}]");
        let text = string_field(item, &item_path, key)?;
        ids.push(id_value(text, &item_path, key)?);
    }
    Ok(ids)
}

fn intent_field(fields: &[(String, Value)], path: &str) -> Result<Vec<String>, String> {
    let Some(value) = field_value(fields, "intent") else {
        return Ok(Vec::new());
    };
    let Value::Array(items) = value else {
        return Err(format!("{path}: `intent` must be an array of names"));
    };
    if items.len() > 4096 {
        return Err(format!("{path}: too many entries in `intent`"));
    }
    let mut intents = Vec::with_capacity(items.len());
    for (index, item) in items.iter().enumerate() {
        intents.push(string_field(item, &format!("{path}.intent[{index}]"), "intent")?.to_owned());
    }
    Ok(intents)
}

fn group_spec(
    value: &Value,
    path: &str,
    allow_id: bool,
) -> Result<(Option<ObjectId>, OptionalContentGroupSpec), String> {
    let fields = object_fields(value, path)?;
    if allow_id {
        check_keys(fields, &["id", "name", "intent", "visible"], path)?;
    } else {
        check_keys(fields, &["name", "intent", "visible"], path)?;
    }
    let name = field_value(fields, "name").ok_or_else(|| format!("{path}: missing `name`"))?;
    let name = string_field(name, path, "name")?.to_owned();
    let intent = intent_field(fields, path)?;
    let visible = match field_value(fields, "visible") {
        None | Some(Value::Null) => true,
        Some(value) => bool_value(value, path, "visible")?,
    };
    let id = if allow_id {
        Some(id_field(fields, "id", path)?)
    } else {
        None
    };
    Ok((
        id,
        OptionalContentGroupSpec {
            name,
            intent,
            visible_by_default: visible,
        },
    ))
}

fn group_ops(value: &Value, path: &str) -> Result<GroupOps, String> {
    let fields = object_fields(value, path)?;
    check_keys(fields, &["add", "update", "remove"], path)?;
    let mut ops = GroupOps::default();
    if let Some(value) = field_value(fields, "add") {
        let Value::Array(items) = value else {
            return Err(format!("{path}: `add` must be an array"));
        };
        if items.len() > 4096 {
            return Err(format!("{path}: too many entries in `add`"));
        }
        for (index, item) in items.iter().enumerate() {
            ops.add
                .push(group_spec(item, &format!("{path}.add[{index}]"), false)?.1);
        }
    }
    if let Some(value) = field_value(fields, "update") {
        let Value::Array(items) = value else {
            return Err(format!("{path}: `update` must be an array"));
        };
        if items.len() > 4096 {
            return Err(format!("{path}: too many entries in `update`"));
        }
        for (index, item) in items.iter().enumerate() {
            let (id, spec) = group_spec(item, &format!("{path}.update[{index}]"), true)?;
            ops.update.push((id.expect("update has an id"), spec));
        }
    }
    if let Some(value) = field_value(fields, "remove") {
        let Value::Array(items) = value else {
            return Err(format!("{path}: `remove` must be an array of object ids"));
        };
        if items.len() > 4096 {
            return Err(format!("{path}: too many entries in `remove`"));
        }
        for (index, item) in items.iter().enumerate() {
            let item_path = format!("{path}.remove[{index}]");
            let text = string_field(item, &item_path, "remove")?;
            ops.remove.push(id_value(text, &item_path, "remove")?);
        }
    }
    Ok(ops)
}

fn base_state(fields: &[(String, Value)], path: &str) -> Result<OptionalContentBaseState, String> {
    match optional_string(fields, "baseState", path)?.as_deref() {
        None | Some("ON") => Ok(OptionalContentBaseState::On),
        Some("OFF") => Ok(OptionalContentBaseState::Off),
        Some("Unchanged") => Ok(OptionalContentBaseState::Unchanged),
        Some(other) => Err(format!("{path}: unknown baseState `{other}`")),
    }
}

fn configurations_spec(value: &Value, path: &str) -> Result<ConfigurationsSpec, String> {
    let fields = object_fields(value, path)?;
    check_keys(fields, &["configurations", "selected"], path)?;
    let Some(value) = field_value(fields, "configurations") else {
        return Err(format!("{path}: missing `configurations`"));
    };
    let Value::Array(items) = value else {
        return Err(format!("{path}: `configurations` must be an array"));
    };
    if items.len() > 4096 {
        return Err(format!("{path}: too many configurations"));
    }
    let mut configurations = Vec::with_capacity(items.len());
    let mut layouts = Vec::with_capacity(items.len());
    for (index, item) in items.iter().enumerate() {
        let item_path = format!("{path}.configurations[{index}]");
        let fields = object_fields(item, &item_path)?;
        check_keys(
            fields,
            &[
                "name",
                "baseState",
                "on",
                "off",
                "order",
                "rbgroups",
                "locked",
                "listMode",
            ],
            &item_path,
        )?;
        let name =
            field_value(fields, "name").ok_or_else(|| format!("{item_path}: missing `name`"))?;
        configurations.push(OptionalContentConfiguration {
            name: string_field(name, &item_path, "name")?.to_owned(),
            base_state: base_state(fields, &item_path)?,
            on: id_array(fields, "on", &item_path)?,
            off: id_array(fields, "off", &item_path)?,
        });
        let raw_layout = oc_layout_json::parse_layout(fields, &item_path)?;
        layouts.push(oc_layout_json::resolve_layout(
            &raw_layout,
            &item_path,
            id_value,
        )?);
    }
    let selected = optional_string(fields, "selected", path)?;
    Ok(ConfigurationsSpec {
        configurations,
        layouts,
        selected,
    })
}

fn part_node(value: &Value, path: &str) -> Result<DocumentPartEntry, String> {
    let fields = object_fields(value, path)?;
    check_keys(fields, &["children"], path)?;
    let mut children = Vec::new();
    if let Some(value) = field_value(fields, "children") {
        let Value::Array(items) = value else {
            return Err(format!("{path}: `children` must be an array"));
        };
        for (index, item) in items.iter().enumerate() {
            children.push(part_node(item, &format!("{path}.children[{index}]"))?);
        }
    }
    Ok(DocumentPartEntry { children })
}

fn parts_array(value: &Value, path: &str) -> Result<Vec<DocumentPartEntry>, String> {
    let Value::Array(items) = value else {
        return Err(format!("{path}: `documentParts` must be an array"));
    };
    let mut parts = Vec::with_capacity(items.len());
    for (index, item) in items.iter().enumerate() {
        parts.push(part_node(item, &format!("{path}[{index}]"))?);
    }
    Ok(parts)
}

fn rect_field(value: &Value, path: &str) -> Result<Rect, String> {
    let Value::Array(items) = value else {
        return Err(format!("{path}: `rect` must be an array of four numbers"));
    };
    if items.len() != 4 {
        return Err(format!("{path}: `rect` must be an array of four numbers"));
    }
    let mut values = [0.0_f64; 4];
    for (slot, item) in values.iter_mut().zip(items) {
        let Value::Number(number) = item else {
            return Err(format!("{path}: `rect` must be an array of four numbers"));
        };
        if !number.is_finite() {
            return Err(format!("{path}: `rect` numbers must be finite"));
        }
        *slot = *number;
    }
    Ok(Rect::new(values[0], values[1], values[2], values[3]))
}

fn threads_array(value: &Value, path: &str) -> Result<Vec<ArticleThreadEntry>, String> {
    let Value::Array(items) = value else {
        return Err(format!("{path}: `threads` must be an array"));
    };
    if items.len() > 4096 {
        return Err(format!("{path}: too many threads"));
    }
    let mut threads = Vec::with_capacity(items.len());
    for (index, item) in items.iter().enumerate() {
        let item_path = format!("{path}[{index}]");
        let fields = object_fields(item, &item_path)?;
        check_keys(
            fields,
            &["title", "author", "subject", "keywords", "beads"],
            &item_path,
        )?;
        let Some(value) = field_value(fields, "beads") else {
            return Err(format!("{item_path}: missing `beads`"));
        };
        let Value::Array(beads_items) = value else {
            return Err(format!("{item_path}: `beads` must be an array"));
        };
        let mut beads = Vec::with_capacity(beads_items.len());
        for (bead_index, bead) in beads_items.iter().enumerate() {
            let bead_path = format!("{item_path}.beads[{bead_index}]");
            let fields = object_fields(bead, &bead_path)?;
            check_keys(fields, &["page", "rect"], &bead_path)?;
            let page_value = field_value(fields, "page")
                .ok_or_else(|| format!("{bead_path}: missing `page`"))?;
            let rect_value = field_value(fields, "rect")
                .ok_or_else(|| format!("{bead_path}: missing `rect`"))?;
            beads.push(ArticleBeadEntry {
                page: page_number(page_value, &bead_path)? - 1,
                rect: rect_field(rect_value, &bead_path)?,
            });
        }
        threads.push(ArticleThreadEntry {
            title: optional_string(fields, "title", &item_path)?,
            author: optional_string(fields, "author", &item_path)?,
            subject: optional_string(fields, "subject", &item_path)?,
            keywords: optional_string(fields, "keywords", &item_path)?,
            beads,
        });
    }
    Ok(threads)
}

fn usage_state(
    fields: &[(String, Value)],
    key: &str,
    path: &str,
) -> Result<OptionalContentUsageState, String> {
    match optional_string(fields, key, path)?.as_deref() {
        None | Some("ON") => Ok(OptionalContentUsageState::On),
        Some("OFF") => Ok(OptionalContentUsageState::Off),
        Some(other) => Err(format!("{path}: `{key}` must be ON or OFF, got `{other}`")),
    }
}

fn creator_info(value: &Value, path: &str) -> Result<OptionalContentCreatorInfo, String> {
    let fields = object_fields(value, path)?;
    check_keys(fields, &["creator", "producer", "creationDate"], path)?;
    let creator =
        field_value(fields, "creator").ok_or_else(|| format!("{path}: missing `creator`"))?;
    Ok(OptionalContentCreatorInfo {
        creator: string_field(creator, path, "creator")?.to_owned(),
        producer: optional_string(fields, "producer", path)?,
        creation_date: optional_string(fields, "creationDate", path)?,
    })
}

/// Convert an optional content group usage JSON object; `null` clears it.
pub(crate) fn usage(value: &Value) -> Result<Option<OptionalContentUsage>, String> {
    if matches!(value, Value::Null) {
        return Ok(None);
    }
    let path = "optionalContentUsage";
    let fields = object_fields(value, path)?;
    check_keys(
        fields,
        &[
            "viewState",
            "printState",
            "exportState",
            "creatorInfo",
            "language",
            "pageElement",
        ],
        path,
    )?;
    let creator_info = match field_value(fields, "creatorInfo") {
        None | Some(Value::Null) => None,
        Some(value) => Some(creator_info(value, &format!("{path}.creatorInfo"))?),
    };
    Ok(Some(OptionalContentUsage {
        view_state: usage_state(fields, "viewState", path)?,
        print_state: usage_state(fields, "printState", path)?,
        export_state: usage_state(fields, "exportState", path)?,
        creator_info,
        language: optional_string(fields, "language", path)?,
        page_element: optional_string(fields, "pageElement", path)?,
    }))
}

/// Convert a document organization JSON object.
pub(crate) fn organization(value: &Value) -> Result<OrganizationSpec, String> {
    let path = "documentOrganization";
    let fields = object_fields(value, path)?;
    check_keys(
        fields,
        &[
            "documentParts",
            "threads",
            "optionalContentGroups",
            "optionalContentConfigurations",
        ],
        path,
    )?;
    let mut spec = OrganizationSpec::default();
    if let Some(value) = field_value(fields, "documentParts") {
        spec.document_parts = Some(match value {
            Value::Null => None,
            _ => Some(parts_array(value, &format!("{path}.documentParts"))?),
        });
    }
    if let Some(value) = field_value(fields, "threads") {
        spec.threads = Some(match value {
            Value::Null => None,
            _ => Some(threads_array(value, &format!("{path}.threads"))?),
        });
    }
    if let Some(value) = field_value(fields, "optionalContentGroups") {
        spec.groups = Some(match value {
            Value::Null => None,
            _ => Some(group_ops(value, &format!("{path}.optionalContentGroups"))?),
        });
    }
    if let Some(value) = field_value(fields, "optionalContentConfigurations") {
        spec.configurations = Some(match value {
            Value::Null => None,
            _ => Some(configurations_spec(
                value,
                &format!("{path}.optionalContentConfigurations"),
            )?),
        });
    }
    Ok(spec)
}
