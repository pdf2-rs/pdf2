//! Optional content membership `/OCGs` and `/P` policy authoring
//! (§8.11.2.2, Table 97).

use alloc::vec::Vec;

use crate::document::ObjectSource;
use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId};
use crate::oc_membership::{MAX_OC_MEMBERSHIP_ENTRIES, OptionalContentMembershipPolicy};

/// Most indirect references followed while resolving one optional-content
/// value through the edit overlay.
const MAX_OC_REFERENCE_DEPTH: usize = 32;

fn resolve(edit: &MutableDocument, object: &Object) -> Result<(Object, Option<ObjectId>)> {
    let mut current = object.clone();
    let mut path: Vec<u32> = Vec::new();
    let mut last = None;
    for _ in 0..MAX_OC_REFERENCE_DEPTH {
        let Object::Reference(raw_id) = current else {
            return Ok((current, last));
        };
        let id = edit.canonical_id(raw_id);
        if path.contains(&id.number) {
            return Err(Error::malformed(
                "optional content membership reference cycle",
            ));
        }
        path.push(id.number);
        last = Some(id);
        current = edit.get_object(id)?;
    }
    Err(Error::malformed(
        "optional content reference chain is too deep",
    ))
}

fn validate_membership_type(edit: &MutableDocument, dict: &Dictionary) -> Result<()> {
    if let Some(kind) = dict.get(b"Type") {
        let (resolved, _) = resolve(edit, kind)?;
        match resolved {
            Object::Name(name) if name.as_slice() == b"OCMD" => {}
            _ => {
                return Err(Error::malformed(
                    "an optional content membership dictionary /Type must be OCMD",
                ));
            }
        }
    }
    Ok(())
}

fn validate_group(edit: &MutableDocument, id: ObjectId) -> Result<()> {
    let (resolved, _) = resolve(edit, &Object::Reference(id))?;
    let Object::Dictionary(dict) = resolved else {
        return Err(Error::form(alloc::format!(
            "optional content group {} in a membership dictionary is not a dictionary",
            id.number
        )));
    };
    if let Some(kind) = dict.get(b"Type") {
        let (resolved, _) = resolve(edit, kind)?;
        match resolved {
            Object::Name(name) if name.as_slice() == b"OCG" => {}
            _ => {
                return Err(Error::form(alloc::format!(
                    "optional content {} in a membership dictionary is not an OCG",
                    id.number
                )));
            }
        }
    }
    Ok(())
}

fn validate_groups(edit: &MutableDocument, groups: &[ObjectId]) -> Result<()> {
    if groups.len() > MAX_OC_MEMBERSHIP_ENTRIES {
        return Err(Error::TooMany {
            what: "an optional content membership /OCGs array",
            limit: MAX_OC_MEMBERSHIP_ENTRIES,
        });
    }
    for group in groups {
        validate_group(edit, *group)?;
    }
    Ok(())
}

impl MutableDocument {
    /// Set or clear the `/P` policy of an optional content membership
    /// dictionary (§8.11.2.2, Table 97).
    ///
    /// `id` must name a dictionary whose `/Type`, when present, is `/OCMD`;
    /// every other key of the dictionary, including `/OCGs` and `/VE`, is
    /// preserved. `Some(policy)` writes `/AllOn`, `/AnyOn`, `/AnyOff` or
    /// `/AllOff`; `None` removes `/P`, restoring the default `/AnyOn` policy.
    /// Refusals leave the document unchanged.
    pub fn set_optional_content_membership_policy(
        &mut self,
        id: ObjectId,
        policy: Option<OptionalContentMembershipPolicy>,
    ) -> Result<()> {
        self.atomic(|edit| {
            let (resolved, target) = resolve(edit, &Object::Reference(id))?;
            let target = edit.canonical_id(target.unwrap_or(id));
            let Object::Dictionary(mut dict) = resolved else {
                return Err(Error::malformed(
                    "an optional content membership dictionary must be a dictionary",
                ));
            };
            validate_membership_type(edit, &dict)?;
            match policy {
                Some(policy) => {
                    dict.insert("P", Object::name(policy.as_name()));
                }
                None => {
                    dict.remove(b"P");
                }
            }
            edit.set_object(target, Object::Dictionary(dict));
            Ok(())
        })
    }

    /// Set or clear the `/OCGs` groups of an optional content membership
    /// dictionary (§8.11.2.2, Table 97).
    ///
    /// `id` must name a dictionary whose `/Type`, when present, is `/OCMD`;
    /// every other key of the dictionary, including `/P` and `/VE`, is
    /// preserved. `Some(groups)` writes the groups as an array of indirect
    /// references; `None` removes `/OCGs`. Every group must resolve to a
    /// dictionary whose `/Type`, when present, is `/OCG`; reference alias
    /// cycles, chains deeper than 32, more than
    /// [`MAX_OC_MEMBERSHIP_ENTRIES`] groups and refusals leave the document
    /// unchanged.
    pub fn set_optional_content_membership_groups(
        &mut self,
        id: ObjectId,
        groups: Option<&[ObjectId]>,
    ) -> Result<()> {
        self.atomic(|edit| {
            let (resolved, target) = resolve(edit, &Object::Reference(id))?;
            let target = edit.canonical_id(target.unwrap_or(id));
            let Object::Dictionary(mut dict) = resolved else {
                return Err(Error::malformed(
                    "an optional content membership dictionary must be a dictionary",
                ));
            };
            validate_membership_type(edit, &dict)?;
            match groups {
                Some(groups) => {
                    validate_groups(edit, groups)?;
                    let entries: Vec<Object> = groups
                        .iter()
                        .map(|group| Object::Reference(edit.canonical_id(*group)))
                        .collect();
                    dict.insert("OCGs", Object::Array(entries));
                }
                None => {
                    dict.remove(b"OCGs");
                }
            }
            edit.set_object(target, Object::Dictionary(dict));
            Ok(())
        })
    }
}
