//! Optional content membership visibility expression authoring (§8.11.2.2,
//! Table 99).

use alloc::format;
use alloc::vec::Vec;

use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId};
use crate::oc_visibility::{
    OptionalContentVisibilityExpression, visibility_expression_object, visit_visibility_groups,
};

/// Most indirect references followed while resolving one optional-content
/// value through the edit overlay.
const MAX_OC_REFERENCE_DEPTH: usize = 32;

fn resolve(edit: &MutableDocument, object: &Object) -> Result<(Object, Option<ObjectId>)> {
    let mut current = object.clone();
    let mut path: Vec<u32> = Vec::new();
    let mut last = None;
    for _ in 0..MAX_OC_REFERENCE_DEPTH {
        let Object::Reference(id) = current else {
            return Ok((current, last));
        };
        if path.contains(&id.number) {
            return Err(Error::malformed("optional content reference cycle"));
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
        return Err(Error::form(format!(
            "optional content group {} in a visibility expression is not a dictionary",
            id.number
        )));
    };
    if let Some(kind) = dict.get(b"Type") {
        let (resolved, _) = resolve(edit, kind)?;
        match resolved {
            Object::Name(name) if name.as_slice() == b"OCG" => {}
            _ => {
                return Err(Error::form(format!(
                    "optional content {} in a visibility expression is not an OCG",
                    id.number
                )));
            }
        }
    }
    Ok(())
}

impl MutableDocument {
    /// Set or clear the `/VE` visibility expression of an optional content
    /// membership dictionary (§8.11.2.2, Table 99).
    ///
    /// `id` must name a dictionary whose `/Type`, when present, is `/OCMD`;
    /// every other key of the dictionary is preserved. `Some(expression)`
    /// writes the tree as `/And`, `/Or` and `/Not` arrays whose operands are
    /// indirect OCG references or nested expressions; `None` removes `/VE`.
    /// `/VE` takes precedence over `/OCGs` and `/P` when rendering.
    ///
    /// The expression must start with `/And`, `/Or` or `/Not`, `/And` and
    /// `/Or` need at least one operand, nesting may not exceed
    /// [`crate::MAX_OC_VISIBILITY_DEPTH`], expressions may not exceed
    /// [`crate::MAX_OC_VISIBILITY_ENTRIES`] nodes, and every referenced
    /// operand must resolve to an OCG dictionary; refusals leave the document
    /// unchanged.
    pub fn set_optional_content_membership_visibility(
        &mut self,
        id: ObjectId,
        expression: Option<&OptionalContentVisibilityExpression>,
    ) -> Result<()> {
        let encoded = match expression {
            Some(expression) => Some(visibility_expression_object(expression)?),
            None => None,
        };
        self.atomic(|edit| {
            let (resolved, target) = resolve(edit, &Object::Reference(id))?;
            let target = target.unwrap_or(id);
            let Object::Dictionary(mut dict) = resolved else {
                return Err(Error::malformed(
                    "an optional content membership dictionary must be a dictionary",
                ));
            };
            validate_membership_type(edit, &dict)?;
            if let Some(expression) = expression {
                let document: &MutableDocument = edit;
                visit_visibility_groups(expression, &mut |group| validate_group(document, group))?;
            }
            match encoded {
                Some(encoded) => {
                    dict.insert("VE", encoded);
                }
                None => {
                    dict.remove(b"VE");
                }
            }
            edit.set_object(target, Object::Dictionary(dict));
            Ok(())
        })
    }
}
