//! Annex F linearized output for [`DocumentBuilder`](super::DocumentBuilder).

mod hints;
mod plan;

#[cfg(test)]
mod tests;

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::vec;
use alloc::vec::Vec;

use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, Stream};

use super::DocumentBuilder;
use plan::{Plan, indirect, prepare};

const HEADER: &[u8] = b"%PDF-2.0\n%\xE2\xE3\xCF\xD3\n";
const NUMBER_WIDTH: usize = 20;

impl DocumentBuilder {
    /// Serialize as a classic-xref, Annex F linearized PDF 2.0 file.
    ///
    /// Every object and reference is renumbered, the page selected by a page
    /// `/OpenAction` is placed first, and the page-offset and shared-object hint
    /// tables are written. Encrypted and empty builders, OpenAction targets that
    /// do not resolve to one of the builder's pages, and documents requiring
    /// conditional hint tables (thumbnails, outlines, article threads, named
    /// destinations, interactive forms, document information, logical structures,
    /// page labels, renditions, or embedded files) return [`Error::Unsupported`]
    /// rather than being emitted with incomplete hint streams. Indirect
    /// `/Contents` arrays, shared content streams, multi-level shared resources,
    /// shared annotation/appearance objects, and external references into the
    /// initial nonshared group are also refused as unrepresentable.
    pub fn save_linearized(&self) -> Result<Vec<u8>> {
        let plan = prepare(self)?;
        let layout = layout(&plan)?;
        emit(plan, layout)
    }
}

struct Layout {
    offsets: BTreeMap<u32, usize>,
    hint_at: usize,
    first_end: usize,
    main_at: usize,
    total: usize,
    first_xref: usize,
    linearization_len: usize,
    first_xref_len: usize,
    main_len: usize,
    main_header_len: usize,
}

pub(super) struct HintPage {
    pub offset: usize,
    pub length: usize,
    pub objects: usize,
    pub content_offset: usize,
    pub content_length: usize,
    pub shared: Vec<u32>,
}

pub(super) struct HintGroup {
    pub length: usize,
    pub objects: usize,
}

pub(super) struct HintData {
    pub pages: Vec<HintPage>,
    pub groups: Vec<HintGroup>,
    pub first_groups: usize,
    pub first_shared_number: u32,
    pub first_shared_offset: usize,
}

fn checked_add(left: usize, right: usize) -> Result<usize> {
    left.checked_add(right).ok_or(Error::Unsupported {
        what: "linearized output exceeds addressable offsets",
    })
}

fn serialized_len(plan: &Plan, order: &[u32]) -> Result<usize> {
    order.iter().try_fold(0usize, |total, id| {
        checked_add(total, plan.serialized[id].len())
    })
}

fn layout(plan: &Plan) -> Result<Layout> {
    let linearization_len = linearization(plan, [0; 5]).len();
    let first_xref = checked_add(HEADER.len(), linearization_len)?;
    let first_xref_len = first_xref_table(plan, 0, &|_| 0).len();
    let mut offsets = BTreeMap::new();
    let mut at = checked_add(first_xref, first_xref_len)?;
    let mut place = |order: &[u32], at: &mut usize| -> Result<()> {
        for id in order {
            offsets.insert(*id, *at);
            *at = checked_add(*at, plan.serialized[id].len())?;
        }
        Ok(())
    };
    place(&plan.open, &mut at)?;
    let hint_at = at;
    place(&plan.first_page, &mut at)?;
    let first_end = at;
    for order in &plan.remaining {
        place(order, &mut at)?;
    }
    place(&plan.shared, &mut at)?;
    place(&plan.other, &mut at)?;
    let main_at = at;
    let main_header_len = format!("xref\n0 {}\n", plan.linearization).len();
    let main_len = main_xref_table(plan, first_xref, &|_| 0).len();
    Ok(Layout {
        offsets,
        hint_at,
        first_end,
        main_at,
        total: checked_add(main_at, main_len)?,
        first_xref,
        linearization_len,
        first_xref_len,
        main_len,
        main_header_len,
    })
}

fn hint_data(plan: &Plan, layout: &Layout) -> Result<HintData> {
    let (initial, first_shared) = plan.first_page.split_at(plan.initial_objects);
    let mut indices = BTreeMap::new();
    let mut groups = Vec::new();
    for id in initial {
        indices.insert(*id, 0);
    }
    groups.push(HintGroup {
        length: serialized_len(plan, initial)?,
        objects: initial.len(),
    });
    for id in first_shared.iter().chain(&plan.shared) {
        indices.insert(*id, groups.len() as u32);
        groups.push(HintGroup {
            length: plan.serialized[id].len(),
            objects: 1,
        });
    }

    let lengths: Vec<usize> = plan
        .pages
        .iter()
        .enumerate()
        .map(|(index, _)| {
            let order = if index == plan.first {
                &plan.first_page
            } else {
                &plan.remaining[index]
            };
            serialized_len(plan, order)
        })
        .collect::<Result<Vec<_>>>()?;
    let physical: Vec<usize> = core::iter::once(plan.first)
        .chain((0..plan.pages.len()).filter(|index| *index != plan.first))
        .collect();
    let mut pages = Vec::with_capacity(physical.len());
    let mut next_offset = layout.first_end;
    for index in physical {
        let page = plan.pages[index];
        let order = if index == plan.first {
            &plan.first_page
        } else {
            &plan.remaining[index]
        };
        let offset = if index == plan.first {
            layout.offsets[&page]
        } else {
            let current = next_offset;
            next_offset = checked_add(next_offset, lengths[index])?;
            current
        };
        let (content_offset, content_length) = content_hint(plan, layout, page, offset, order)?;
        let mut shared: Vec<u32> = if index == plan.first {
            Vec::new()
        } else {
            plan.uses[index]
                .iter()
                .filter_map(|id| indices.get(id).copied())
                .collect()
        };
        shared.sort_unstable();
        shared.dedup();
        pages.push(HintPage {
            offset,
            length: lengths[index],
            objects: order.len(),
            content_offset,
            content_length,
            shared,
        });
    }
    Ok(HintData {
        pages,
        groups,
        first_groups: checked_add(1, first_shared.len())?,
        first_shared_number: plan.shared.first().map_or(0, |id| plan.numbers[id]),
        first_shared_offset: plan.shared.first().map_or(0, |id| layout.offsets[id]),
    })
}

fn content_hint(
    plan: &Plan,
    layout: &Layout,
    page: u32,
    page_offset: usize,
    order: &[u32],
) -> Result<(usize, usize)> {
    let Some(Object::Dictionary(dict)) = plan.objects.get(&page) else {
        return Ok((0, 0));
    };
    let Some(contents) = dict.get(b"Contents") else {
        return Ok((0, 0));
    };
    let ids: Vec<u32> = match contents {
        Object::Reference(id) => vec![id.number],
        Object::Array(items) => items
            .iter()
            .filter_map(Object::as_reference)
            .map(|id| id.number)
            .collect(),
        _ => Vec::new(),
    };
    if ids.len() > 1 {
        // A conservative whole-page span is valid even when resources separate
        // the streams; summing only stream lengths would omit those resources.
        return Ok((0, serialized_len(plan, order)?));
    }
    let mut found: Vec<(usize, usize)> = ids
        .iter()
        .filter(|id| order.contains(id))
        .map(|id| {
            let relative = layout.offsets[id]
                .checked_sub(page_offset)
                .ok_or_else(|| Error::malformed("a content stream precedes its page object"))?;
            Ok((relative, plan.serialized[id].len()))
        })
        .collect::<Result<Vec<_>>>()?;
    found.sort_by_key(|item| item.0);
    let offset = found.first().map_or(0, |item| item.0);
    let length = found.iter().map(|item| item.1).sum();
    Ok((offset, length))
}

fn linearization(plan: &Plan, values: [usize; 5]) -> Vec<u8> {
    let [length, hint_at, hint_len, first_end, main_t] = values;
    let first_page = plan.numbers[&plan.pages[plan.first]];
    let page = if plan.first == 0 {
        alloc::string::String::new()
    } else {
        format!(" /P {}", plan.first)
    };
    format!(
        "{} 0 obj\n<< /Linearized 1 /L {length:<NUMBER_WIDTH$} /H [{hint_at:<NUMBER_WIDTH$} {hint_len:<NUMBER_WIDTH$}] /O {first_page} /E {first_end:<NUMBER_WIDTH$} /N {}{page} /T {main_t:<NUMBER_WIDTH$} >>\nendobj\n",
        plan.linearization,
        plan.pages.len(),
    )
    .into_bytes()
}

fn first_xref_table(plan: &Plan, main_at: usize, offset: &dyn Fn(u32) -> usize) -> Vec<u8> {
    let count = plan.hint - plan.linearization + 1;
    let mut out = format!("xref\n{} {count}\n", plan.linearization).into_bytes();
    for number in plan.linearization..=plan.hint {
        out.extend_from_slice(format!("{:010} 00000 n\r\n", offset(number)).as_bytes());
    }
    let info = plan.info.map_or_else(alloc::string::String::new, |number| {
        format!(" /Info {number} 0 R")
    });
    out.extend_from_slice(
        format!(
            "trailer\n<< /Size {} /Root {} 0 R{info} /Prev {main_at:<NUMBER_WIDTH$} >>\nstartxref\n0\n%%EOF\n",
            plan.size, plan.numbers[&plan.catalog]
        )
        .as_bytes(),
    );
    out
}

fn main_xref_table(plan: &Plan, first_xref: usize, offset: &dyn Fn(u32) -> usize) -> Vec<u8> {
    let mut out = format!("xref\n0 {}\n", plan.linearization).into_bytes();
    out.extend_from_slice(b"0000000000 65535 f\r\n");
    for number in 1..plan.linearization {
        out.extend_from_slice(format!("{:010} 00000 n\r\n", offset(number)).as_bytes());
    }
    out.extend_from_slice(
        format!(
            "trailer\n<< /Size {} >>\nstartxref\n{first_xref:<NUMBER_WIDTH$}\n%%EOF\n",
            plan.linearization
        )
        .as_bytes(),
    );
    out
}

fn emit(plan: Plan, layout: Layout) -> Result<Vec<u8>> {
    let data = hint_data(&plan, &layout)?;
    let (table, shared_at) = hints::build(&data)?;
    let mut hint_dict = Dictionary::new();
    hint_dict.insert("S", Object::Integer(shared_at as i64));
    let hint = indirect(plan.hint, &Object::Stream(Stream::new(hint_dict, table)));
    // Every shifted object lies at or before main_at, so these checked sums
    // prove that the closure below cannot overflow.
    let main_at = checked_add(layout.main_at, hint.len())?;
    let first_end = checked_add(layout.first_end, hint.len())?;
    let file_length = checked_add(layout.total, hint.len())?;
    let main_t = checked_add(main_at, layout.main_header_len - 1)?;
    let shift = |offset: usize| {
        if offset >= layout.hint_at {
            offset + hint.len()
        } else {
            offset
        }
    };
    let offset = |number: u32| match number {
        number if number == plan.linearization => HEADER.len(),
        number if number == plan.hint => layout.hint_at,
        number => shift(layout.offsets[&plan.reverse[&number]]),
    };
    let values = [file_length, layout.hint_at, hint.len(), first_end, main_t];
    let linearization = linearization(&plan, values);
    let first_table = first_xref_table(&plan, main_at, &offset);
    let main_table = main_xref_table(&plan, layout.first_xref, &offset);
    if linearization.len() != layout.linearization_len
        || first_table.len() != layout.first_xref_len
        || main_table.len() != layout.main_len
    {
        return Err(Error::malformed("the linearized layout changed size"));
    }
    let mut out = Vec::new();
    out.try_reserve_exact(values[0])
        .map_err(|_| Error::Unsupported {
            what: "linearized output exceeds addressable offsets",
        })?;
    out.extend_from_slice(HEADER);
    out.extend_from_slice(&linearization);
    out.extend_from_slice(&first_table);
    for id in plan
        .open
        .iter()
        .chain(&plan.first_page)
        .chain(plan.remaining.iter().flatten())
        .chain(&plan.shared)
        .chain(&plan.other)
    {
        if out.len() == layout.hint_at {
            out.extend_from_slice(&hint);
        }
        out.extend_from_slice(&plan.serialized[id]);
    }
    if out.len() == layout.hint_at {
        out.extend_from_slice(&hint);
    }
    out.extend_from_slice(&main_table);
    if out.len() != values[0] {
        return Err(Error::malformed("the linearized file length changed"));
    }
    Ok(out)
}
