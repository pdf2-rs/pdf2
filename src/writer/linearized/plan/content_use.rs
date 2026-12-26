//! Determine whether shared objects are actually used by page content operators.

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::vec;
use alloc::vec::Vec;

use crate::error::{Error, Result};
use crate::filter::{FilterSpec, decode_chain};
use crate::lexer::Token;
use crate::lexer::reference::ContentItem;
use crate::object::{Dictionary, Object};
use crate::parser::Parser;

use super::{reach, references, unsupported};

fn analysis() -> Error {
    unsupported("linearized output with shared objects whose content positions cannot be analyzed")
}

fn noncontent() -> Error {
    unsupported(
        "linearized output with a shared object whose first reference is not in page content",
    )
}

pub(crate) fn content_ids(objects: &BTreeMap<u32, Object>, page: u32) -> Result<Vec<u32>> {
    let Some(Object::Dictionary(dict)) = objects.get(&page) else {
        return Ok(Vec::new());
    };
    let Some(contents) = dict.get(b"Contents") else {
        return Ok(Vec::new());
    };
    if contents.is_null() {
        return Ok(Vec::new());
    }
    match contents {
        Object::Reference(id) => match objects.get(&id.number) {
            Some(Object::Stream(_)) => Ok(vec![id.number]),
            Some(Object::Array(_)) => Err(unsupported(
                "linearized output with an indirect /Contents array",
            )),
            Some(Object::Null) => Ok(Vec::new()),
            _ => Err(unsupported(
                "linearized output with an invalid /Contents entry",
            )),
        },
        Object::Array(items) => items
            .iter()
            .map(|item| {
                let Object::Reference(id) = item else {
                    return Err(unsupported(
                        "linearized output with an invalid /Contents entry",
                    ));
                };
                match objects.get(&id.number) {
                    Some(Object::Stream(_)) => Ok(id.number),
                    Some(Object::Array(_)) => Err(unsupported(
                        "linearized output with an indirect /Contents array",
                    )),
                    _ => Err(unsupported(
                        "linearized output with an invalid /Contents entry",
                    )),
                }
            })
            .collect(),
        _ => Err(unsupported(
            "linearized output with an invalid /Contents entry",
        )),
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn refuse_noncontent(
    objects: &BTreeMap<u32, Object>,
    pages: &[u32],
    uses: &[Vec<u32>],
    first: usize,
    page_set: &BTreeSet<u32>,
    tree_set: &BTreeSet<u32>,
    catalog: u32,
    first_shared: &BTreeSet<u32>,
    shared: &[u32],
) -> Result<()> {
    let shared: BTreeSet<u32> = first_shared.iter().chain(shared).copied().collect();
    for (index, page) in pages.iter().enumerate() {
        if index == first {
            continue; // The linearized first page has no shared references in its entry.
        }
        let needed: BTreeSet<u32> = uses[index]
            .iter()
            .filter(|id| shared.contains(*id))
            .copied()
            .collect();
        if needed.is_empty() {
            continue;
        }
        let content_used = content_used(objects, *page, page_set, tree_set, catalog)?;
        if !needed.is_subset(&content_used) {
            return Err(noncontent());
        }
    }
    Ok(())
}

struct ResourceUse {
    name: Vec<u8>,
    operators: &'static [&'static [u8]],
    targets: BTreeSet<u32>,
}

fn content_used(
    objects: &BTreeMap<u32, Object>,
    page: u32,
    page_set: &BTreeSet<u32>,
    tree_set: &BTreeSet<u32>,
    catalog: u32,
) -> Result<BTreeSet<u32>> {
    let Some(Object::Dictionary(page_dict)) = objects.get(&page) else {
        return Ok(BTreeSet::new());
    };
    let resource_uses = resource_uses(objects, page_dict, page_set, tree_set, catalog)?;
    let mut used = BTreeSet::new();
    for id in content_ids(objects, page)? {
        let Some(Object::Stream(stream)) = objects.get(&id) else {
            continue;
        };
        let chain = FilterSpec::from_dict(stream.dict()).map_err(|_| analysis())?;
        let data = decode_chain(stream.data(), &chain).map_err(|_| analysis())?;
        parse_content(&data, &resource_uses, &mut used)?;
    }
    Ok(used)
}

fn resolve_dict<'a>(
    objects: &'a BTreeMap<u32, Object>,
    mut value: &'a Object,
) -> Result<&'a Dictionary> {
    let mut visited = BTreeSet::new();
    for _ in 0..64 {
        match value {
            Object::Dictionary(dict) => return Ok(dict),
            Object::Reference(id) => {
                if !visited.insert(id.number) {
                    return Err(analysis());
                }
                value = objects.get(&id.number).ok_or_else(analysis)?;
            }
            _ => return Err(analysis()),
        }
    }
    Err(analysis())
}

fn operators(category: &[u8]) -> Option<&'static [&'static [u8]]> {
    match category {
        b"Font" => Some(&[b"Tf"]),
        b"XObject" => Some(&[b"Do"]),
        b"ExtGState" => Some(&[b"gs"]),
        b"ColorSpace" => Some(&[b"cs", b"CS", b"sc", b"SC", b"scn", b"SCN"]),
        b"Pattern" => Some(&[b"sc", b"SC", b"scn", b"SCN"]),
        b"Shading" => Some(&[b"sh"]),
        b"Properties" => Some(&[b"BDC", b"DP"]),
        _ => None,
    }
}

fn resource_uses(
    objects: &BTreeMap<u32, Object>,
    page: &Dictionary,
    page_set: &BTreeSet<u32>,
    tree_set: &BTreeSet<u32>,
    catalog: u32,
) -> Result<Vec<ResourceUse>> {
    let Some(resources) = page.get(b"Resources").filter(|value| !value.is_null()) else {
        return Ok(Vec::new());
    };
    let resources = resolve_dict(objects, resources)?;
    let mut uses = Vec::new();
    for (category, value) in resources.iter() {
        let Some(operators) = operators(category) else {
            continue;
        };
        if value.is_null() {
            continue;
        }
        let category = resolve_dict(objects, value)?;
        for (name, value) in category.iter() {
            let mut targets = BTreeSet::new();
            if let Object::Reference(id) = value {
                targets.insert(id.number);
                targets.extend(reach(objects, &[id.number], page_set, tree_set, catalog)?);
            } else {
                for id in references(value, false) {
                    targets.extend(reach(objects, &[id], page_set, tree_set, catalog)?);
                }
            }
            uses.push(ResourceUse {
                name: name.to_vec(),
                operators,
                targets,
            });
        }
    }
    Ok(uses)
}

fn parse_content(data: &[u8], resources: &[ResourceUse], used: &mut BTreeSet<u32>) -> Result<()> {
    let mut parser = Parser::new(data);
    let mut operands = Vec::with_capacity(8);
    loop {
        match parser.next_content_item().map_err(|_| analysis())? {
            ContentItem::Eof => break,
            ContentItem::Operator(operator) => {
                mark_operator(operator, &operands, resources, used);
                operands.clear();
                continue;
            }
            ContentItem::Buffered => match parser.peek_token().map_err(|_| analysis())? {
                Token::Eof => break,
                Token::Keyword(_) => {
                    let operator = match parser.next_token().map_err(|_| analysis())? {
                        Token::Keyword(keyword) => keyword,
                        _ => return Err(analysis()),
                    };
                    mark_operator(&operator, &operands, resources, used);
                    operands.clear();
                    continue;
                }
                _ => {}
            },
            ContentItem::Operand => {}
        }
        if operands.len() >= 64 {
            return Err(analysis());
        }
        operands.push(parser.parse_object().map_err(|_| analysis())?);
    }
    Ok(())
}

fn mark_operator(
    operator: &[u8],
    operands: &[Object],
    resources: &[ResourceUse],
    used: &mut BTreeSet<u32>,
) {
    for resource in resources {
        if resource.operators.contains(&operator)
            && operands
                .iter()
                .any(|operand| matches!(operand, Object::Name(name) if name == &resource.name))
        {
            used.extend(resource.targets.iter().copied());
        }
    }
}
