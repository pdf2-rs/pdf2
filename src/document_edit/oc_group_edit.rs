//! Optional content group authoring on [`MutableDocument`] (§8.11.2).

use alloc::string::String;
use alloc::vec::Vec;

use super::oc_properties::{
    OcProperties, config_group_ids, group_ids, load, load_or_create, remove_config_group, save,
    update_default, write_config_group_ids,
};
use crate::document::ObjectSource;
use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::named_destination_write::text_string;
use crate::object::{Dictionary, Object, ObjectId};
use crate::oc_config::OptionalContentGroupSpec;

fn validate_spec(spec: &OptionalContentGroupSpec) -> Result<()> {
    if spec.name.is_empty() {
        return Err(Error::form(
            "an optional content group name must not be empty",
        ));
    }
    crate::caps::check_text(&spec.name)?;
    let mut intents: Vec<&str> = Vec::with_capacity(spec.intent.len());
    for intent in &spec.intent {
        if intent.is_empty() {
            return Err(Error::form(
                "an optional content intent name must not be empty",
            ));
        }
        crate::caps::check_text(intent)?;
        if intents.contains(&intent.as_str()) {
            return Err(Error::form(
                "an optional content group lists an intent twice",
            ));
        }
        intents.push(intent);
    }
    Ok(())
}

fn group_dictionary(spec: &OptionalContentGroupSpec) -> Result<Dictionary> {
    validate_spec(spec)?;
    let mut dict = Dictionary::new();
    dict.insert("Type", Object::name("OCG"));
    dict.insert("Name", text_string(&spec.name)?);
    match spec.intent.len() {
        0 => {}
        1 => {
            dict.insert("Intent", Object::name(spec.intent[0].as_bytes()));
        }
        _ => {
            let names = spec
                .intent
                .iter()
                .map(|intent| Object::name(intent.as_bytes()))
                .collect();
            dict.insert("Intent", Object::Array(names));
        }
    }
    Ok(dict)
}

fn group_name(edit: &MutableDocument, id: ObjectId) -> Result<Option<String>> {
    let dict = edit
        .get_object(id)?
        .as_dict()
        .cloned()
        .ok_or_else(|| Error::form("an optional content group must be a dictionary"))?;
    match dict.get(b"Name") {
        Some(Object::String(string)) => Ok(Some(string.text_value())),
        Some(Object::Null) | None => Ok(None),
        _ => Err(Error::malformed(
            "an optional content group /Name must be a string",
        )),
    }
}

fn check_unique_name(
    edit: &MutableDocument,
    groups: &[ObjectId],
    name: &str,
    except: Option<ObjectId>,
) -> Result<()> {
    for id in groups {
        if except.is_some_and(|except| except.number == id.number) {
            continue;
        }
        if group_name(edit, *id)?.as_deref() == Some(name) {
            return Err(Error::form(
                "an optional content group with that name already exists",
            ));
        }
    }
    Ok(())
}

pub(super) fn find_group(groups: &[ObjectId], id: ObjectId) -> Result<ObjectId> {
    groups
        .iter()
        .copied()
        .find(|group| group.number == id.number)
        .ok_or_else(|| Error::form("the optional content group is not declared"))
}

fn set_default_visibility(
    edit: &MutableDocument,
    config: &mut Dictionary,
    id: ObjectId,
    visible: bool,
) -> Result<()> {
    let mut on = config_group_ids(edit, config, b"ON")?;
    let mut off = config_group_ids(edit, config, b"OFF")?;
    on.retain(|other| other.number != id.number);
    off.retain(|other| other.number != id.number);
    if visible {
        on.push(id);
    } else {
        off.push(id);
    }
    write_config_group_ids(config, b"ON", &on);
    write_config_group_ids(config, b"OFF", &off);
    Ok(())
}

fn strip_group_from_configs(
    edit: &mut MutableDocument,
    state: &mut OcProperties,
    id: ObjectId,
) -> Result<()> {
    let Some(value) = state.properties.get(b"Configs").cloned() else {
        return Ok(());
    };
    let Object::Array(mut configs) = edit.resolve(Some(&value))?.unwrap_or(Object::Null) else {
        return Err(Error::malformed("/OCProperties /Configs must be an array"));
    };
    for entry in &mut configs {
        match entry.clone() {
            Object::Dictionary(mut dict) => {
                remove_config_group(edit, &mut dict, id)?;
                *entry = Object::Dictionary(dict);
            }
            Object::Reference(config_id) => {
                let mut dict = edit
                    .get_object(config_id)?
                    .as_dict()
                    .cloned()
                    .ok_or_else(|| {
                        Error::malformed("an optional content configuration must be a dictionary")
                    })?;
                remove_config_group(edit, &mut dict, id)?;
                edit.set_object(config_id, Object::Dictionary(dict));
            }
            _ => {
                return Err(Error::malformed(
                    "an optional content configuration must be a dictionary",
                ));
            }
        }
    }
    state.properties.insert("Configs", Object::Array(configs));
    Ok(())
}

fn annotation_uses_group(edit: &MutableDocument, id: ObjectId) -> Result<bool> {
    let pages = edit.pages()?;
    for page in pages {
        let Some(page_id) = page.id else {
            continue;
        };
        let page_dict = edit
            .get_object(page_id)?
            .as_dict()
            .cloned()
            .ok_or_else(|| Error::malformed("the page object is not a dictionary"))?;
        let Some(annots) = page_dict.get(b"Annots") else {
            continue;
        };
        let entries = match edit.resolve(Some(annots))? {
            Some(Object::Array(entries)) => entries,
            Some(Object::Null) | None => continue,
            _ => return Err(Error::malformed("/Annots must be an array")),
        };
        for entry in entries {
            let Some(dict) = edit
                .resolve(Some(&entry))?
                .and_then(|value| value.as_dict().cloned())
            else {
                continue;
            };
            if let Some(Object::Reference(other)) = dict.get(b"OC")
                && other.number == id.number
            {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

impl MutableDocument {
    /// Create an optional content group in `/OCProperties /OCGs` (§8.11.2).
    ///
    /// The group is written as `/Type /OCG` with `/Name` and an optional
    /// `/Intent` (a name when one is given, an array otherwise) and added to
    /// the default configuration's `/ON` or `/OFF` list according to
    /// `visible_by_default`. A missing `/OCProperties` dictionary is created.
    /// Empty or duplicate names, empty or duplicate intents, text past the
    /// 4096-byte cap and more than 4096 groups are refused before anything
    /// changes.
    pub fn add_optional_content_group(
        &mut self,
        spec: &OptionalContentGroupSpec,
    ) -> Result<ObjectId> {
        let group = group_dictionary(spec)?;
        self.atomic(|edit| {
            let mut state = load_or_create(edit)?;
            let ids = group_ids(edit, &state.properties)?;
            if ids.len() >= 4096 {
                return Err(Error::TooMany {
                    what: "optional content groups",
                    limit: 4096,
                });
            }
            check_unique_name(edit, &ids, &spec.name, None)?;
            let id = edit.try_add_object(Object::Dictionary(group.clone()))?;
            let mut entries = ids.into_iter().map(Object::Reference).collect::<Vec<_>>();
            entries.push(Object::Reference(id));
            state.properties.insert("OCGs", Object::Array(entries));
            let visible = spec.visible_by_default;
            update_default(edit, &mut state.properties, |read, config| {
                set_default_visibility(read, config, id, visible)
            })?;
            save(edit, state)?;
            Ok(id)
        })
    }

    /// Update an optional content group's name, intents and default
    /// visibility (§8.11.2).
    ///
    /// Unrelated entries of the group dictionary (such as `/Usage`) are
    /// preserved. An undeclared group id, a duplicate name, empty intents and
    /// invalid values are refused before anything changes.
    pub fn update_optional_content_group(
        &mut self,
        id: ObjectId,
        spec: &OptionalContentGroupSpec,
    ) -> Result<()> {
        let replacement = group_dictionary(spec)?;
        self.atomic(|edit| {
            let Some(mut state) = load(edit)? else {
                return Err(Error::form(
                    "the catalog declares no optional content groups",
                ));
            };
            let ids = group_ids(edit, &state.properties)?;
            let canonical = find_group(&ids, id)?;
            check_unique_name(edit, &ids, &spec.name, Some(canonical))?;
            let mut dict = edit
                .get_object(canonical)?
                .as_dict()
                .cloned()
                .ok_or_else(|| Error::form("an optional content group must be a dictionary"))?;
            dict.insert("Type", Object::name("OCG"));
            if let Some(name) = replacement.get(b"Name") {
                dict.insert("Name", name.clone());
            }
            match replacement.get(b"Intent") {
                Some(intent) => {
                    dict.insert("Intent", intent.clone());
                }
                None => {
                    dict.remove(b"Intent");
                }
            }
            edit.set_object(canonical, Object::Dictionary(dict));
            let visible = spec.visible_by_default;
            update_default(edit, &mut state.properties, |read, config| {
                set_default_visibility(read, config, canonical, visible)
            })?;
            save(edit, state)
        })
    }

    /// Remove an optional content group from `/OCProperties` (§8.11.2).
    ///
    /// Removes the group from `/OCGs`, the default configuration and every
    /// entry of `/Configs`, and deletes the group object. A group still named
    /// by an annotation's `/OC` is refused so no dangling reference is left
    /// behind; an undeclared group id is refused as well.
    pub fn remove_optional_content_group(&mut self, id: ObjectId) -> Result<()> {
        self.atomic(|edit| {
            let Some(mut state) = load(edit)? else {
                return Err(Error::form(
                    "the catalog declares no optional content groups",
                ));
            };
            let ids = group_ids(edit, &state.properties)?;
            let canonical = find_group(&ids, id)?;
            if annotation_uses_group(edit, canonical)? {
                return Err(Error::form(
                    "the optional content group is referenced by an annotation",
                ));
            }
            let entries: Vec<Object> = ids
                .into_iter()
                .filter(|group| group.number != canonical.number)
                .map(Object::Reference)
                .collect();
            if entries.is_empty() {
                state.properties.remove(b"OCGs");
            } else {
                state.properties.insert("OCGs", Object::Array(entries));
            }
            update_default(edit, &mut state.properties, |read, config| {
                remove_config_group(read, config, canonical)
            })?;
            strip_group_from_configs(edit, &mut state, canonical)?;
            save(edit, state)?;
            edit.delete_object(canonical);
            Ok(())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::MutableDocument;
    use crate::document::Document;
    use crate::object::{Object, ObjectId};
    use crate::oc_config_layout::OcOrderEntry;
    use alloc::format;
    use alloc::string::String;
    use alloc::vec::Vec;

    fn build_pdf(objects: &[String]) -> Vec<u8> {
        let mut out = b"%PDF-2.0\n".to_vec();
        let mut offsets = Vec::with_capacity(objects.len());
        for (index, body) in objects.iter().enumerate() {
            offsets.push(out.len());
            out.extend_from_slice(format!("{} 0 obj\n{body}\nendobj\n", index + 1).as_bytes());
        }
        let xref = out.len();
        out.extend_from_slice(
            format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).as_bytes(),
        );
        for offset in offsets {
            out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
        }
        out.extend_from_slice(
            format!(
                "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
                objects.len() + 1
            )
            .as_bytes(),
        );
        out
    }

    fn layout_fixture() -> Vec<u8> {
        build_pdf(&[
            "<< /Type /Catalog /Pages 2 0 R /OCProperties 7 0 R >>".into(),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] >>".into(),
            "<< /Type /OCG /Name (Keep) >>".into(),
            "<< /Type /OCG /Name (Remove) >>".into(),
            "<< /Type /OCG /Name (AlsoKeep) >>".into(),
            "<< /OCGs [4 0 R 5 0 R 6 0 R] /D 8 0 R /Configs [9 0 R] >>".into(),
            "<< /BaseState /ON /ON [5 0 R] /OFF [6 0 R] \
             /Order [4 0 R [5 0 R] [5 0 R 6 0 R]] \
             /RBGroups [[5 0 R] [4 0 R 5 0 R]] /Locked [5 0 R 6 0 R] >>"
                .into(),
            "<< /Name (Light) /BaseState /ON /ON [5 0 R] /OFF [6 0 R] /Creator (Keep) \
             /Order [4 0 R [5 0 R [6 0 R]]] \
             /RBGroups [[5 0 R 6 0 R]] /Locked [5 0 R] >>"
                .into(),
        ])
    }

    fn contains_id(entries: &[OcOrderEntry], id: ObjectId) -> bool {
        entries.iter().any(|entry| match entry {
            OcOrderEntry::Group(group) => group.number == id.number,
            OcOrderEntry::Array(nested) => contains_id(nested, id),
        })
    }

    #[test]
    fn removing_a_group_prunes_configuration_layouts() {
        let mut edit = MutableDocument::new(Document::open(&layout_fixture()[..]).expect("opens"));
        let removed = ObjectId::new(5, 0);
        edit.remove_optional_content_group(removed)
            .expect("removes group");
        let saved = edit.save_incremental().expect("saves");
        let reopened = Document::open(&saved[..]).expect("reopens");

        let default = reopened
            .optional_content_default_layout()
            .expect("default layout");
        assert_eq!(
            default.order,
            vec![
                OcOrderEntry::Group(ObjectId::new(4, 0)),
                OcOrderEntry::Array(vec![OcOrderEntry::Group(ObjectId::new(6, 0))]),
            ]
        );
        assert_eq!(default.rbgroups, vec![vec![ObjectId::new(4, 0)]]);
        assert_eq!(default.locked, vec![ObjectId::new(6, 0)]);
        assert!(!contains_id(&default.order, removed));

        let named = reopened
            .optional_content_configuration_layout("Light")
            .expect("named layout");
        assert_eq!(
            named.order,
            vec![
                OcOrderEntry::Group(ObjectId::new(4, 0)),
                OcOrderEntry::Array(vec![OcOrderEntry::Array(vec![OcOrderEntry::Group(
                    ObjectId::new(6, 0)
                )])]),
            ]
        );
        assert_eq!(named.rbgroups, vec![vec![ObjectId::new(6, 0)]]);
        assert!(named.locked.is_empty());
        assert!(!contains_id(&named.order, removed));

        let groups = reopened.optional_content_groups().expect("groups");
        assert_eq!(groups.len(), 2);
        assert!(
            groups
                .iter()
                .all(|group| group.name.as_deref() != Some("Remove"))
        );
        let Object::Dictionary(named_config) = reopened
            .get_object(ObjectId::new(9, 0))
            .expect("named config object")
        else {
            panic!("named config is a dictionary");
        };
        assert!(named_config.get(b"Creator").is_some());
    }

    #[test]
    fn removing_a_group_without_layout_succeeds() {
        let pdf = build_pdf(&[
            "<< /Type /Catalog /Pages 2 0 R /OCProperties 6 0 R >>".into(),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] >>".into(),
            "<< /Type /OCG /Name (Keep) >>".into(),
            "<< /Type /OCG /Name (Remove) >>".into(),
            "<< /OCGs [4 0 R 5 0 R] /D << /BaseState /ON /ON [5 0 R] >> >>".into(),
        ]);
        let mut edit = MutableDocument::new(Document::open(&pdf[..]).expect("opens"));
        edit.remove_optional_content_group(ObjectId::new(5, 0))
            .expect("removes group");
        let saved = edit.save_incremental().expect("saves");
        let reopened = Document::open(&saved[..]).expect("reopens");
        let groups = reopened.optional_content_groups().expect("groups");
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].name.as_deref(), Some("Keep"));
        let layout = reopened
            .optional_content_default_layout()
            .expect("default layout");
        assert!(layout.order.is_empty());
        assert!(layout.rbgroups.is_empty());
        assert!(layout.locked.is_empty());
    }
}
