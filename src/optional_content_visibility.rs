//! Default-configuration optional-content visibility for annotation `/OC`
//! (12.5.2, 8.11), matching the renderer's gating so flattening skips the same
//! annotations it does not draw.

use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::vec::Vec;

use crate::document::Document;
use crate::object::{Dictionary, Object};
use crate::optional_content::OptionalContentBaseState;

/// Most indirect references followed while resolving one optional-content
/// value.
const MAX_OC_DEPTH: usize = 32;
/// How deep an `/OC` value may recurse through nested dictionaries and arrays.
const MAX_PROPERTY_DEPTH: usize = 16;

/// The document's default optional-content visibility (8.11.4), used to gate
/// annotation `/OC` entries without layer overrides.
pub(crate) struct OcVisibility {
    /// Visibility of every declared OCG, by object number.
    groups: BTreeMap<u32, bool>,
    /// Declared group visibility by display name; `None` marks a name two
    /// groups share with different states, so it cannot identify a group.
    names: BTreeMap<String, Option<bool>>,
    /// `/BaseState`, applied to a direct OCG dictionary that matches no group.
    base_visible: bool,
}

impl OcVisibility {
    /// Read the default configuration; `None` when the document declares no
    /// optional-content groups, in which case nothing is gated.
    pub(crate) fn from_document(document: &Document) -> Option<Self> {
        let content = document.optional_content().ok().flatten()?;
        if content.groups.is_empty() {
            return None;
        }
        let base_visible = !matches!(content.base_state, OptionalContentBaseState::Off);
        let mut groups = BTreeMap::new();
        let mut names: BTreeMap<String, Option<bool>> = BTreeMap::new();
        for group in &content.groups {
            groups.insert(group.id.number, group.visible_by_default);
            if let Some(name) = &group.name {
                match names.entry(name.clone()) {
                    alloc::collections::btree_map::Entry::Vacant(entry) => {
                        entry.insert(Some(group.visible_by_default));
                    }
                    alloc::collections::btree_map::Entry::Occupied(mut entry) => {
                        if *entry.get() != Some(group.visible_by_default) {
                            entry.insert(None);
                        }
                    }
                }
            }
        }
        Some(Self {
            groups,
            names,
            base_visible,
        })
    }

    /// Whether an annotation carrying `/OC` is visible under the default
    /// configuration; a hidden annotation is skipped as if absent.
    pub(crate) fn allows_annotation(&self, document: &Document, dict: &Dictionary) -> bool {
        dict.get(b"OC")
            .is_none_or(|value| self.allows_value(document, value, 0))
    }

    fn allows_value(&self, document: &Document, value: &Object, depth: usize) -> bool {
        if depth > MAX_PROPERTY_DEPTH {
            return true;
        }
        match value {
            Object::Array(items) => items
                .iter()
                .all(|item| self.allows_value(document, item, depth + 1)),
            Object::Name(_) => true,
            Object::Reference(id) => {
                if let Some(visible) = self.groups.get(&id.number) {
                    return *visible;
                }
                let Some(resolved) = resolve_chain(document, value) else {
                    // A missing reference names no hidden group.
                    return true;
                };
                match resolved {
                    Object::Dictionary(dict) => {
                        self.allows_dictionary(document, &dict, Some(*id), depth)
                    }
                    Object::Array(items) => items
                        .iter()
                        .all(|item| self.allows_value(document, item, depth + 1)),
                    _ => true,
                }
            }
            Object::Dictionary(dict) => self.allows_dictionary(document, dict, None, depth),
            _ => true,
        }
    }

    fn allows_dictionary(
        &self,
        document: &Document,
        dict: &Dictionary,
        id: Option<crate::object::ObjectId>,
        depth: usize,
    ) -> bool {
        if usage_hides_view(document, dict) {
            return false;
        }
        if let Some(oc) = dict.get(b"OC") {
            return self.allows_value(document, oc, depth + 1);
        }
        if dict.get(b"OCGs").is_some() {
            return self.allows_membership(document, dict, depth);
        }
        if let Some(id) = id {
            return self.groups.get(&id.number).copied().unwrap_or(true);
        }
        if is_ocg_dictionary(document, dict) {
            return self.direct_group_visible(document, dict);
        }
        true
    }

    /// `/Type /OCMD`: `/OCGs` members combined by the `/P` policy.
    fn allows_membership(&self, document: &Document, dict: &Dictionary, depth: usize) -> bool {
        let Some(value) = dict.get(b"OCGs") else {
            return true;
        };
        let Some(Object::Array(items)) = resolve_chain(document, value) else {
            return true;
        };
        let states: Vec<bool> = items
            .iter()
            .map(|item| self.allows_value(document, item, depth + 1))
            .collect();
        let policy = dict
            .get(b"P")
            .and_then(|value| resolve_chain(document, value))
            .and_then(|value| value.as_name().map(<[u8]>::to_vec));
        match policy.as_deref() {
            Some(b"AllOn") => states.iter().all(|visible| *visible),
            Some(b"AllOff") => states.iter().all(|visible| !*visible),
            Some(b"AnyOff") => states.iter().any(|visible| !*visible),
            // `/AnyOn` is the standard's default policy.
            _ => states.iter().any(|visible| *visible),
        }
    }

    /// A direct OCG dictionary cannot be named by `/ON` or `/OFF`; match its
    /// display name to a declared group when possible, else use `/BaseState`.
    fn direct_group_visible(&self, document: &Document, dict: &Dictionary) -> bool {
        if let Some(name) = dict.get(b"Name")
            && let Some(Object::String(name)) = resolve_chain(document, name)
        {
            let name = name.text_value();
            if let Some(visibility) = self.names.get(&name) {
                return visibility.unwrap_or(self.base_visible);
            }
        }
        self.base_visible
    }
}

/// Whether a direct OCG/OCMD dictionary states `/Usage /View /ViewState /OFF`
/// (`8.11.4.4`); declared groups carry this in `visible_by_default`.
fn usage_hides_view(document: &Document, dict: &Dictionary) -> bool {
    let Some(Object::Dictionary(usage)) = dict
        .get(b"Usage")
        .and_then(|value| resolve_chain(document, value))
    else {
        return false;
    };
    let Some(Object::Dictionary(view)) = usage
        .get(b"View")
        .and_then(|value| resolve_chain(document, value))
    else {
        return false;
    };
    matches!(
        view.get(b"ViewState")
            .and_then(|value| resolve_chain(document, value)),
        Some(Object::Name(name)) if name.as_slice() == b"OFF"
    )
}

fn is_ocg_dictionary(document: &Document, dict: &Dictionary) -> bool {
    matches!(
        dict.get(b"Type")
            .and_then(|value| resolve_chain(document, value))
            .as_ref()
            .and_then(Object::as_name),
        Some(b"OCG")
    )
}

/// Follow indirect references with a bounded depth, returning `None` on a
/// cycle, excessive depth or a missing object.
fn resolve_chain(document: &Document, object: &Object) -> Option<Object> {
    let mut current = object.clone();
    let mut seen: Vec<u32> = Vec::new();
    for _ in 0..MAX_OC_DEPTH {
        match current {
            Object::Reference(id) => {
                if seen.contains(&id.number) {
                    return None;
                }
                seen.push(id.number);
                current = document.get_object(id).ok()?;
            }
            other => return Some(other),
        }
    }
    None
}
