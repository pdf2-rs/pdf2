//! Optional-content gating for the content walker (§8.11).
//!
//! Visibility comes from the document's default configuration through
//! [`pdf2::Document::optional_content`], optionally adjusted by an explicit
//! [`OptionalContentOverride`]. Marked-content property lists (inline or named
//! in `/Resources /Properties`), `/OC` on Form and image XObjects, annotation
//! `/OC`, direct OCG dictionaries and optional content membership dictionaries
//! (`/OCMD`) are all reduced to a single boolean. Missing references and
//! malformed declarations never hide content.

use std::collections::BTreeMap;

use pdf2::{
    Dictionary, Document, Object, ObjectId, OptionalContentBaseState, OptionalContentGroup,
};

/// Most indirect references followed while resolving one optional-content
/// value.
const MAX_OC_DEPTH: usize = 32;
/// How deep a `/Properties` name lookup may recurse.
const MAX_PROPERTY_DEPTH: usize = 16;

/// Explicit optional-content layer visibility changes, applied on top of the
/// document's default configuration (8.11).
///
/// Build the selection from group object ids or display names and pass it to
/// [`render_page_with_override`](crate::render_page_with_override) or
/// [`render_page_number_with_override`](crate::render_page_number_with_override).
/// Groups not named by an override keep their visibility under `/D`.
///
/// Object ids match the declared group with that object number. Names match
/// every declared group carrying that `/Name` and every direct OCG dictionary
/// in content with the same `/Name`. Overrides apply to the effective group
/// states, so `/OC` arrays, `/OCMD` membership policies and XObject/annotation
/// `/OC` entries all see the same answer. Rules apply in the order they were
/// added; the last matching rule wins. References that resolve to no object
/// remain visible regardless of the override. A document that declares no
/// optional-content groups in `/OCProperties` is never gated, as before.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OptionalContentOverride {
    rules: Vec<OverrideRule>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum OverrideRule {
    Group { number: u32, visible: bool },
    Name { name: String, visible: bool },
}

impl OptionalContentOverride {
    /// An empty override: every group keeps the document's default state.
    pub fn new() -> Self {
        Self::default()
    }

    /// Show the declared group with object number `id`.
    pub fn show_group(mut self, id: ObjectId) -> Self {
        self.rules.push(OverrideRule::Group {
            number: id.number,
            visible: true,
        });
        self
    }

    /// Hide the declared group with object number `id`.
    pub fn hide_group(mut self, id: ObjectId) -> Self {
        self.rules.push(OverrideRule::Group {
            number: id.number,
            visible: false,
        });
        self
    }

    /// Show every declared group (and direct OCG dictionary) named `name`.
    pub fn show_name(mut self, name: impl Into<String>) -> Self {
        self.rules.push(OverrideRule::Name {
            name: name.into(),
            visible: true,
        });
        self
    }

    /// Hide every declared group (and direct OCG dictionary) named `name`.
    pub fn hide_name(mut self, name: impl Into<String>) -> Self {
        self.rules.push(OverrideRule::Name {
            name: name.into(),
            visible: false,
        });
        self
    }
}

/// The document's effective optional-content visibility (8.11.4).
#[derive(Debug, Clone)]
pub(crate) struct OcState {
    /// Visibility of every declared OCG, by object number.
    groups: BTreeMap<u32, bool>,
    /// Declared group visibility by display name; `None` marks a name two
    /// groups share with different states, so it cannot identify a group.
    names: BTreeMap<String, Option<bool>>,
    /// `/BaseState`, applied to a direct OCG dictionary that matches no group.
    base_visible: bool,
    /// The ordered override rules, for direct OCG dictionaries whose name is
    /// not a declared group.
    rules: Vec<OverrideRule>,
}

impl OcState {
    /// Read the default configuration and apply any layer overrides; `None`
    /// when the document declares no optional content, in which case nothing
    /// is ever gated.
    pub(crate) fn from_document(
        document: &Document,
        overrides: Option<&OptionalContentOverride>,
    ) -> Option<Self> {
        let content = document.optional_content().ok().flatten()?;
        if content.groups.is_empty() {
            return None;
        }
        let base_visible = !matches!(content.base_state, OptionalContentBaseState::Off);
        let mut groups = BTreeMap::new();
        let mut names: BTreeMap<String, Option<bool>> = BTreeMap::new();
        for group in &content.groups {
            let visible = effective_visibility(group, overrides);
            groups.insert(group.id.number, visible);
            if let Some(name) = &group.name {
                let slot = names.entry(name.clone());
                match slot {
                    std::collections::btree_map::Entry::Vacant(entry) => {
                        entry.insert(Some(visible));
                    }
                    std::collections::btree_map::Entry::Occupied(mut entry) => {
                        if *entry.get() != Some(visible) {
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
            rules: overrides
                .map(|value| value.rules.clone())
                .unwrap_or_default(),
        })
    }

    /// Whether a `BDC`/`BMC` sequence is visible under the effective state.
    pub(crate) fn allows_marked_content(
        &self,
        document: &Document,
        resources: Option<&Dictionary>,
        operands: &[Object],
    ) -> bool {
        let Some(dict) = property_dictionary(document, resources, operands) else {
            return true;
        };
        self.allows_property_dict(document, resources, &dict, 0)
    }

    /// Whether an XObject carrying `/OC` is visible under the effective state.
    pub(crate) fn allows_xobject(
        &self,
        document: &Document,
        resources: Option<&Dictionary>,
        dict: &Dictionary,
    ) -> bool {
        dict.get(b"OC")
            .is_none_or(|oc| self.allows_value(document, resources, oc, 0))
    }

    /// Whether an annotation carrying `/OC` is visible under the effective
    /// state (12.5.2); a hidden annotation is skipped as if absent.
    pub(crate) fn allows_annotation(&self, document: &Document, dict: &Dictionary) -> bool {
        dict.get(b"OC")
            .is_none_or(|oc| self.allows_value(document, None, oc, 0))
    }

    fn allows_property_dict(
        &self,
        document: &Document,
        resources: Option<&Dictionary>,
        dict: &Dictionary,
        depth: usize,
    ) -> bool {
        if let Some(oc) = dict.get(b"OC") {
            return self.allows_value(document, resources, oc, depth + 1);
        }
        if is_oc_dictionary(document, dict) {
            return self.allows_dictionary(document, resources, dict, None, depth);
        }
        true
    }

    /// The `/OC` operand: reference, direct dictionary, array or name.
    fn allows_value(
        &self,
        document: &Document,
        resources: Option<&Dictionary>,
        value: &Object,
        depth: usize,
    ) -> bool {
        if depth > MAX_PROPERTY_DEPTH {
            return true;
        }
        match value {
            Object::Array(items) => items
                .iter()
                .all(|item| self.allows_value(document, resources, item, depth + 1)),
            Object::Name(name) => match property_resource(document, resources, name) {
                Some(Object::Dictionary(dict)) => {
                    self.allows_property_dict(document, resources, &dict, depth + 1)
                }
                _ => true,
            },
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
                        self.allows_dictionary(document, resources, &dict, Some(*id), depth)
                    }
                    Object::Array(items) => items
                        .iter()
                        .all(|item| self.allows_value(document, resources, item, depth + 1)),
                    _ => true,
                }
            }
            Object::Dictionary(dict) => {
                self.allows_dictionary(document, resources, dict, None, depth)
            }
            _ => true,
        }
    }

    fn allows_dictionary(
        &self,
        document: &Document,
        resources: Option<&Dictionary>,
        dict: &Dictionary,
        id: Option<ObjectId>,
        depth: usize,
    ) -> bool {
        if crate::oc_usage::hides_view(document, dict) {
            return false;
        }
        if let Some(oc) = dict.get(b"OC") {
            return self.allows_value(document, resources, oc, depth + 1);
        }
        if dict.get(b"OCGs").is_some() || dict.get(b"VE").is_some() {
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

    /// `/Type /OCMD`: `/VE` visibility expression when present (it takes
    /// precedence over `/OCGs` and `/P`, 8.11.2.2), else `/OCGs` (an array or a
    /// single group dictionary) combined by the `/P` policy.
    fn allows_membership(&self, document: &Document, dict: &Dictionary, depth: usize) -> bool {
        if let Some(expression) = dict.get(b"VE") {
            return self.allows_visibility_expression(document, expression, depth + 1);
        }
        let Some(value) = dict.get(b"OCGs") else {
            return true;
        };
        let items: Vec<Object> = match resolve_chain(document, value) {
            Some(Object::Array(items)) => items,
            Some(Object::Dictionary(_)) => vec![value.clone()],
            _ => return true,
        };
        let states: Vec<bool> = items
            .iter()
            .map(|item| self.allows_value(document, None, item, depth + 1))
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

    /// A `/VE` visibility expression (8.11.2.2): `[/And ...]`, `[/Or ...]` or
    /// `[/Not expr]`, whose operands are optional content groups or nested
    /// expressions. Malformed and over-deep expressions stay visible rather
    /// than hiding content, matching the rest of the optional-content reader.
    fn allows_visibility_expression(
        &self,
        document: &Document,
        value: &Object,
        depth: usize,
    ) -> bool {
        if depth > MAX_PROPERTY_DEPTH {
            return true;
        }
        let Some(Object::Array(items)) = resolve_chain(document, value) else {
            return true;
        };
        let Some(operator) = items.first().and_then(Object::as_name) else {
            return true;
        };
        let operands = &items[1..];
        let evaluate = |item: &Object| -> bool {
            let resolved = resolve_chain(document, item);
            match resolved {
                Some(Object::Array(_)) => {
                    self.allows_visibility_expression(document, item, depth + 1)
                }
                _ => self.allows_value(document, None, item, depth + 1),
            }
        };
        match operator {
            b"And" if !operands.is_empty() => operands.iter().all(evaluate),
            b"Or" if !operands.is_empty() => operands.iter().any(evaluate),
            b"Not" if operands.len() == 1 => !evaluate(&operands[0]),
            _ => true,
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
            let mut visible = self.base_visible;
            for rule in &self.rules {
                if let OverrideRule::Name {
                    name: rule_name,
                    visible: value,
                } = rule
                    && *rule_name == name
                {
                    visible = *value;
                }
            }
            return visible;
        }
        self.base_visible
    }
}

/// Apply the ordered override rules to one declared group.
fn effective_visibility(
    group: &OptionalContentGroup,
    overrides: Option<&OptionalContentOverride>,
) -> bool {
    let mut visible = group.visible_by_default;
    if let Some(overrides) = overrides {
        for rule in &overrides.rules {
            match rule {
                OverrideRule::Group {
                    number,
                    visible: value,
                } if *number == group.id.number => {
                    visible = *value;
                }
                OverrideRule::Name {
                    name,
                    visible: value,
                } if group.name.as_deref() == Some(name.as_str()) => {
                    visible = *value;
                }
                _ => {}
            }
        }
    }
    visible
}

/// The property list a `BDC` carries: `BDC tag props`, where `props` is an
/// inline dictionary or a name in `/Resources /Properties`.
pub(crate) fn property_dictionary(
    document: &Document,
    resources: Option<&Dictionary>,
    operands: &[Object],
) -> Option<Dictionary> {
    if operands.len() < 2 {
        return None;
    }
    match operands.last()? {
        Object::Dictionary(dict) => Some(dict.clone()),
        Object::Name(name) => match property_resource(document, resources, name)? {
            Object::Dictionary(dict) => Some(dict),
            _ => None,
        },
        _ => None,
    }
}

/// Look `name` up in the resource dictionary's `/Properties` dictionary.
fn property_resource(
    document: &Document,
    resources: Option<&Dictionary>,
    name: &[u8],
) -> Option<Object> {
    let properties = resolve_chain(document, resources?.get(b"Properties")?)?;
    let Object::Dictionary(properties) = properties else {
        return None;
    };
    resolve_chain(document, properties.get(name)?)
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

fn is_oc_dictionary(document: &Document, dict: &Dictionary) -> bool {
    is_ocg_dictionary(document, dict)
        || dict.get(b"OCGs").is_some()
        || matches!(
            dict.get(b"Type")
                .and_then(|value| resolve_chain(document, value))
                .as_ref()
                .and_then(Object::as_name),
            Some(b"OCMD")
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
