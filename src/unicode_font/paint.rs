//! PDF text operators for shaped OpenType runs.
//!
//! HarfRust's visual glyph order is preserved. Offset dots and marks are
//! emitted as artifacts outside an ActualText span, so the span starts at the
//! base glyph's pen position instead of acquiring a spurious word-space box.
//! Pen-only TJ adjustments join the pieces without changing the painted glyphs.

use alloc::format;
use alloc::vec::Vec;

use super::cid::OpenTypeFont;
use super::glyphs::EM_UNITS;
use super::run::OpenTypeRun;
use crate::object::{Object, PdfString};

/// Begin an ActualText marked-content sequence with a PDF text string.
pub(crate) fn begin_actual_text(content: &mut Vec<u8>, text: &str) {
    content.extend_from_slice(b"/Span << /ActualText ");
    let mut string = PdfString::hex(Vec::new());
    string.set_text_value(text);
    Object::String(string).write_to(content);
    content.extend_from_slice(b" >> BDC\n");
}

/// Paint one run and return its advance in the shared 1024-unit pen space.
pub(crate) fn emit_open_type_run(
    content: &mut Vec<u8>,
    font: &OpenTypeFont,
    run: &OpenTypeRun,
    x: f64,
    y: f64,
    size: f64,
    pen: f64,
) -> f64 {
    if run.glyphs.is_empty() {
        return 0.0;
    }
    let upem = f64::from(run.upem);
    let origin_x = x + pen * size / EM_UNITS as f64;
    content.extend_from_slice(b"/");
    content.extend_from_slice(&font.name);
    content.extend_from_slice(format!(" {size:.4} Tf\n").as_bytes());
    content.extend_from_slice(format!("1 0 0 1 {origin_x:.4} {y:.4} Tm\n").as_bytes());

    let mut original_pen = 0.0;
    let mut content_pen = 0.0;
    let mut origins = Vec::with_capacity(run.glyphs.len());
    let mut start = 0;
    while start < run.glyphs.len() {
        let cluster = run.glyphs[start].cluster;
        let mut end = start + 1;
        while end < run.glyphs.len() && run.glyphs[end].cluster == cluster {
            end += 1;
        }
        for glyph in &run.glyphs[start..end] {
            origins.push(original_pen + f64::from(glyph.x_offset));
            original_pen += f64::from(glyph.advance);
        }
        let cluster_end = original_pen * 1000.0 / upem;
        let source = run.source(start);
        let glyph_count = end - start;
        let actual_text = !source.is_empty();
        let indices: Vec<usize> = (start..end).collect();

        if actual_text && glyph_count > 1 {
            emit_split_cluster(
                content,
                run,
                &indices,
                &origins,
                source,
                upem,
                cluster_end,
                &mut content_pen,
            );
        } else {
            if actual_text {
                begin_actual_text(content, source);
            }
            emit_array(
                content,
                run,
                &indices,
                &origins,
                upem,
                cluster_end,
                &mut content_pen,
            );
            if actual_text {
                content.extend_from_slice(b"EMC\n");
            }
        }
        start = end;
    }
    original_pen * EM_UNITS as f64 / upem
}

#[allow(clippy::too_many_arguments)]
fn emit_split_cluster(
    content: &mut Vec<u8>,
    run: &OpenTypeRun,
    indices: &[usize],
    origins: &[f64],
    source: &str,
    upem: f64,
    cluster_end: f64,
    content_pen: &mut f64,
) {
    let first_base = indices
        .iter()
        .position(|&index| run.glyphs[index].advance != 0);
    let Some(first_base) = first_base else {
        emit_artifact(content, run, indices, origins, upem, cluster_end, content_pen);
        return;
    };
    let last_base = indices
        .iter()
        .rposition(|&index| run.glyphs[index].advance != 0)
        .unwrap_or(first_base);
    let first_base_index = indices[first_base];
    let last_base_index = indices[last_base];
    let first_origin = origins[first_base_index] * 1000.0 / upem;
    let last_origin = origins[last_base_index] * 1000.0 / upem;
    let last_advance = f64::from(run.glyphs[last_base_index].advance) * 1000.0 / upem;

    let leading = &indices[..first_base];
    if leading.is_empty() {
        emit_adjustment(content, first_origin, content_pen);
    } else {
        emit_artifact(content, run, leading, origins, upem, first_origin, content_pen);
    }

    begin_actual_text(content, source);
    let base = &indices[first_base..=last_base];
    emit_array(
        content,
        run,
        base,
        origins,
        upem,
        last_origin + last_advance,
        content_pen,
    );
    content.extend_from_slice(b"EMC\n");

    let trailing = &indices[last_base + 1..];
    if trailing.is_empty() {
        emit_adjustment(content, cluster_end, content_pen);
    } else {
        emit_artifact(content, run, trailing, origins, upem, cluster_end, content_pen);
    }
}

#[allow(clippy::too_many_arguments)]
fn emit_artifact(
    content: &mut Vec<u8>,
    run: &OpenTypeRun,
    indices: &[usize],
    origins: &[f64],
    upem: f64,
    target: f64,
    content_pen: &mut f64,
) {
    if indices.is_empty() {
        emit_adjustment(content, target, content_pen);
        return;
    }
    content.extend_from_slice(b"/Span << /ActualText <> >> BDC\n");
    emit_array(content, run, indices, origins, upem, target, content_pen);
    content.extend_from_slice(b"EMC\n");
}

fn emit_adjustment(content: &mut Vec<u8>, target: f64, content_pen: &mut f64) {
    let adjustment = *content_pen - target;
    if adjustment.abs() > 0.00005 {
        content.extend_from_slice(format!("[{adjustment:.4}] TJ\n").as_bytes());
    }
    *content_pen = target;
}

fn emit_array(
    content: &mut Vec<u8>,
    run: &OpenTypeRun,
    indices: &[usize],
    origins: &[f64],
    upem: f64,
    target: f64,
    content_pen: &mut f64,
) {
    content.extend_from_slice(b"[");
    for &index in indices {
        let glyph = &run.glyphs[index];
        let origin = origins[index] * 1000.0 / upem;
        let advance = f64::from(glyph.advance) * 1000.0 / upem;
        let width = (f64::from(glyph.width) * 1000.0 / upem).round();
        let before = *content_pen - origin;
        let after = width - advance;
        content.extend_from_slice(
            format!("{before:.4} <{:04X}> {after:.4} ", glyph.gid).as_bytes(),
        );
        *content_pen = origin + advance;
    }
    let adjustment = *content_pen - target;
    if adjustment.abs() > 0.00005 {
        content.extend_from_slice(format!("{adjustment:.4} ").as_bytes());
    }
    *content_pen = target;
    content.extend_from_slice(b"] TJ\n");
}
