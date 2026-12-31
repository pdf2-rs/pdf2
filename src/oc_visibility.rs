//! Optional-content membership `/VE` visibility expressions (§8.11.2.2,
//! Table 99).
//!
//! A `/VE` entry of an optional content membership dictionary (`/Type /OCMD`)
//! is an array whose first element names the operator `/And`, `/Or` or `/Not`.
//! The remaining elements are indirect references to optional content groups
//! (`/Type /OCG`) or nested visibility expressions. Rendering gives `/VE`
//! precedence over `/OCGs` and `/P`; this module reads and authors the tree
//! with bounded depth, entry count and reference cycles.

use alloc::boxed::Box;
use alloc::vec::Vec;

use crate::document::Document;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId};

/// Most nesting levels an optional-content `/VE` visibility expression may
/// reach.
pub const MAX_OC_VISIBILITY_DEPTH: usize = 32;
/// Most expression nodes and operands one `/VE` visibility expression may
/// contain together.
pub const MAX_OC_VISIBILITY_ENTRIES: usize = 4096;
/// Most indirect references followed while resolving one `/VE` value.
const MAX_OC_REFERENCE_DEPTH: usize = 32;

/// A `/VE` visibility expression of an optional content membership dictionary
/// (§8.11.2.2).
///
/// The root of a document's expression is always an [`And`](Self::And),
/// [`Or`](Self::Or) or [`Not`](Self::Not); [`Group`](Self::Group) references
/// appear as operands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OptionalContentVisibilityExpression {
    /// An indirect reference to an optional content group (`OCG`).
    Group(ObjectId),
    /// `/And`: every operand must be visible.
    And(Vec<OptionalContentVisibilityExpression>),
    /// `/Or`: at least one operand must be visible.
    Or(Vec<OptionalContentVisibilityExpression>),
    /// `/Not`: the single operand is inverted.
    Not(Box<OptionalContentVisibilityExpression>),
}

impl Document {
    /// Read an optional content membership dictionary's `/VE` visibility
    /// expression (§8.11.2.2, Table 99).
    ///
    /// `id` must name a dictionary whose `/Type`, when present, is `/OCMD`.
    /// Returns `None` when the dictionary carries no `/VE` or its value is
    /// null; otherwise the expression tree is returned with `/And`, `/Or` and
    /// `/Not` operators and indirect OCG references as operands. `/VE` takes
    /// precedence over `/OCGs` and `/P` when rendering.
    ///
    /// Malformed expressions — a non-array value, a missing or non-name
    /// operator, an unknown operator, an `/And` or `/Or` without operands, a
    /// `/Not` without exactly one operand, a direct operand that is not an
    /// indirect reference, or an operand that resolves to something other than
    /// an OCG dictionary or nested expression — are refused. Reference cycles,
    /// chains deeper than 32, expression nesting deeper than
    /// [`MAX_OC_VISIBILITY_DEPTH`] and more than [`MAX_OC_VISIBILITY_ENTRIES`]
    /// nodes are refused.
    pub fn optional_content_membership_visibility(
        &self,
        id: ObjectId,
    ) -> Result<Option<OptionalContentVisibilityExpression>> {
        let (resolved, _) = resolve_chain(self, &Object::Reference(id), &[])?;
        let Object::Dictionary(dict) = resolved else {
            return Err(Error::malformed(
                "an optional content membership dictionary must be a dictionary",
            ));
        };
        validate_membership_type(self, &dict)?;
        let Some(value) = dict.get(b"VE") else {
            return Ok(None);
        };
        if matches!(self.resolve_oc(value)?, Object::Null) {
            return Ok(None);
        }
        parse_visibility_expression(self, value).map(Some)
    }
}

/// Parse one `/VE` value into its bounded expression tree.
pub(crate) fn parse_visibility_expression(
    document: &Document,
    value: &Object,
) -> Result<OptionalContentVisibilityExpression> {
    let mut budget = MAX_OC_VISIBILITY_ENTRIES;
    let mut path = Vec::new();
    parse_expression(document, value, 1, &mut budget, &mut path)
}

fn parse_expression(
    document: &Document,
    value: &Object,
    depth: usize,
    budget: &mut usize,
    path: &mut Vec<u32>,
) -> Result<OptionalContentVisibilityExpression> {
    if depth > MAX_OC_VISIBILITY_DEPTH {
        return Err(Error::malformed(
            "the optional content visibility expression is nested too deeply",
        ));
    }
    let (resolved, chain) = resolve_chain(document, value, path)?;
    let mark = path.len();
    path.extend(chain.iter().map(|id| id.number));
    let result = parse_expression_array(document, &resolved, depth, budget, path);
    path.truncate(mark);
    result
}

fn parse_expression_array(
    document: &Document,
    resolved: &Object,
    depth: usize,
    budget: &mut usize,
    path: &mut Vec<u32>,
) -> Result<OptionalContentVisibilityExpression> {
    let Object::Array(items) = resolved else {
        return Err(Error::malformed(
            "an optional content visibility expression must be an array",
        ));
    };
    take_entry(budget)?;
    let Some(first) = items.first() else {
        return Err(Error::malformed(
            "an optional content visibility expression needs an operator",
        ));
    };
    let operator = match document.resolve_oc(first)? {
        Object::Name(name) => name,
        _ => {
            return Err(Error::malformed(
                "an optional content visibility expression operator must be a name",
            ));
        }
    };
    let operands = &items[1..];
    match operator.as_slice() {
        b"And" | b"Or" => {
            if operands.is_empty() {
                return Err(Error::malformed(
                    "an optional content /And or /Or visibility expression needs at least one operand",
                ));
            }
            let mut parsed = Vec::new();
            for item in operands {
                parsed.push(parse_operand(document, item, depth + 1, budget, path)?);
            }
            if operator.as_slice() == b"And" {
                Ok(OptionalContentVisibilityExpression::And(parsed))
            } else {
                Ok(OptionalContentVisibilityExpression::Or(parsed))
            }
        }
        b"Not" => {
            if operands.len() != 1 {
                return Err(Error::malformed(
                    "an optional content /Not visibility expression needs exactly one operand",
                ));
            }
            let operand = parse_operand(document, &operands[0], depth + 1, budget, path)?;
            Ok(OptionalContentVisibilityExpression::Not(Box::new(operand)))
        }
        _ => Err(Error::malformed(
            "an optional content visibility expression operator must be And, Or or Not",
        )),
    }
}

fn parse_operand(
    document: &Document,
    item: &Object,
    depth: usize,
    budget: &mut usize,
    path: &mut Vec<u32>,
) -> Result<OptionalContentVisibilityExpression> {
    let (resolved, chain) = resolve_chain(document, item, path)?;
    match resolved {
        Object::Array(_) => parse_expression(document, item, depth, budget, path),
        Object::Dictionary(dict) => {
            let Object::Reference(id) = item else {
                return Err(Error::malformed(
                    "an optional content visibility expression operand must be an indirect reference to an OCG or a visibility expression",
                ));
            };
            validate_ocg_operand(document, &dict)?;
            take_entry(budget)?;
            Ok(OptionalContentVisibilityExpression::Group(
                chain.last().copied().unwrap_or(*id),
            ))
        }
        _ => Err(Error::malformed(
            "an optional content visibility expression operand must be an indirect reference to an OCG or a visibility expression",
        )),
    }
}

fn validate_membership_type(document: &Document, dict: &Dictionary) -> Result<()> {
    if let Some(kind) = dict.get(b"Type") {
        let (resolved, _) = resolve_chain(document, kind, &[])?;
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

fn validate_ocg_operand(document: &Document, dict: &Dictionary) -> Result<()> {
    if let Some(kind) = dict.get(b"Type") {
        let (resolved, _) = resolve_chain(document, kind, &[])?;
        match resolved {
            Object::Name(name) if name.as_slice() == b"OCG" => {}
            _ => {
                return Err(Error::malformed(
                    "an optional content visibility expression operand must reference an OCG",
                ));
            }
        }
    }
    Ok(())
}

/// Follow indirect references with cycle and depth guards, also refusing an id
/// already being parsed on the enclosing expression path.
fn resolve_chain(
    document: &Document,
    value: &Object,
    path: &[u32],
) -> Result<(Object, Vec<ObjectId>)> {
    let mut current = value.clone();
    let mut chain: Vec<ObjectId> = Vec::new();
    for _ in 0..MAX_OC_REFERENCE_DEPTH {
        match current {
            Object::Reference(id) => {
                if path.contains(&id.number) || chain.iter().any(|seen| seen.number == id.number) {
                    return Err(Error::malformed(
                        "optional content visibility expression reference cycle",
                    ));
                }
                chain.push(id);
                current = document.get_object(id)?;
            }
            other => return Ok((other, chain)),
        }
    }
    Err(Error::malformed(
        "optional content reference chain is too deep",
    ))
}

fn take_entry(budget: &mut usize) -> Result<()> {
    if *budget == 0 {
        return Err(Error::TooMany {
            what: "optional content visibility expression entries",
            limit: MAX_OC_VISIBILITY_ENTRIES,
        });
    }
    *budget -= 1;
    Ok(())
}

/// Validate an authored expression tree and encode it as a `/VE` value.
pub(crate) fn visibility_expression_object(
    expression: &OptionalContentVisibilityExpression,
) -> Result<Object> {
    if matches!(expression, OptionalContentVisibilityExpression::Group(_)) {
        return Err(Error::form(
            "an optional content visibility expression must start with /And, /Or or /Not",
        ));
    }
    let mut budget = MAX_OC_VISIBILITY_ENTRIES;
    build_expression(expression, 1, &mut budget)
}

fn build_expression(
    expression: &OptionalContentVisibilityExpression,
    depth: usize,
    budget: &mut usize,
) -> Result<Object> {
    if !matches!(expression, OptionalContentVisibilityExpression::Group(_))
        && depth > MAX_OC_VISIBILITY_DEPTH
    {
        return Err(Error::malformed(
            "the optional content visibility expression is nested too deeply",
        ));
    }
    take_entry(budget)?;
    match expression {
        OptionalContentVisibilityExpression::Group(id) => Ok(Object::Reference(*id)),
        OptionalContentVisibilityExpression::And(items)
        | OptionalContentVisibilityExpression::Or(items) => {
            if items.is_empty() {
                return Err(Error::form(
                    "an optional content /And or /Or visibility expression needs at least one operand",
                ));
            }
            let name = if matches!(expression, OptionalContentVisibilityExpression::And(_)) {
                "And"
            } else {
                "Or"
            };
            let mut array = Vec::with_capacity(items.len() + 1);
            array.push(Object::name(name));
            for item in items {
                array.push(build_expression(item, depth + 1, budget)?);
            }
            Ok(Object::Array(array))
        }
        OptionalContentVisibilityExpression::Not(item) => Ok(Object::Array(alloc::vec![
            Object::name("Not"),
            build_expression(item, depth + 1, budget)?,
        ])),
    }
}

/// Visit every OCG reference in an already-validated expression tree.
pub(crate) fn visit_visibility_groups(
    expression: &OptionalContentVisibilityExpression,
    visit: &mut impl FnMut(ObjectId) -> Result<()>,
) -> Result<()> {
    match expression {
        OptionalContentVisibilityExpression::Group(id) => visit(*id),
        OptionalContentVisibilityExpression::And(items)
        | OptionalContentVisibilityExpression::Or(items) => {
            for item in items {
                visit_visibility_groups(item, visit)?;
            }
            Ok(())
        }
        OptionalContentVisibilityExpression::Not(item) => visit_visibility_groups(item, visit),
    }
}
