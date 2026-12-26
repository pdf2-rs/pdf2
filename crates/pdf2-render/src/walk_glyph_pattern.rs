//! Pattern-painted outline glyphs. Glyph geometry comes from the text matrix;
//! paint goes through `Walker::paint_pattern` with the content CTM, as for paths.

use super::pattern_bounds::{Bounds, include_bounds, tile_cells};
use super::{PatternFill, Walker};
use crate::canvas::{BlendMode, ClipMask, Color};
use crate::font::Glyph;
use crate::geom::{Matrix, Point};
use crate::path::stroke_outline;
use crate::raster::{
    AA_SUBROWS, Edge, accumulate_span, edges_of_into, fill_polygons_with, span_pixels,
    spans_row_into,
};
use crate::shading::Space;
use std::rc::Rc;

/// One fill or stroke batch from a `Tj` string. Fill+stroke and clipping stay
/// per glyph to preserve paint order and clips, bounded by `tile_budget`.
pub(super) struct PatternRun {
    pattern: PatternFill,
    ctm: Matrix,
    clip: ClipMask,
    mask: ClipMask,
    width: u32,
    height: u32,
    alpha: f64,
    blend: BlendMode,
    /// Raw union used only for the tiling lattice.
    bounds: Option<Bounds>,
    /// Expanded union used to prove that batched glyphs share no device pixel.
    footprint: Option<Bounds>,
}

/// Reused geometry for pattern glyphs. Solid glyphs never touch this scratch.
#[derive(Default)]
pub(super) struct Scratch {
    polygons: Vec<Vec<Point>>,
    edges: Vec<Edge>,
    crossings: [Vec<(f64, i32)>; AA_SUBROWS],
    spans: [Vec<(f64, f64)>; AA_SUBROWS],
    coverage: Vec<f64>,
}

/// Constant unrestricted axial paint uses the solid route; `/BBox` and
/// `/Background` retain the normal pattern painter's clipping semantics.
fn constant_color(pattern: &PatternFill) -> Option<Color> {
    let PatternFill::Shading(shading, _) = pattern else {
        return None;
    };
    shading.constant_pattern_color()
}

impl Walker<'_> {
    /// Wrap the established text walker so every return path flushes a batch.
    pub(super) fn show_text(&mut self, bytes: &[u8]) -> crate::Result<()> {
        self.begin_pattern_run();
        let result = self.show_text_inner(bytes);
        if result.is_err() {
            self.pattern_run = None;
            return result;
        }
        self.flush_pattern_run()
    }

    fn begin_pattern_run(&mut self) {
        // Type 3 char procedures keep their existing nested-walk inheritance.
        if self.state.type3.is_some() || (self.state.font.is_none() && self.state.cid.is_none()) {
            return;
        }
        let stroke = match self.state.text_mode {
            0 => false,
            1 => true,
            _ => return,
        };
        let pattern = if stroke {
            self.state.stroke_pattern.clone()
        } else {
            self.state.pattern.clone()
        };
        let Some(pattern) = pattern else {
            return;
        };
        let alpha = if stroke {
            self.state.stroke_alpha
        } else {
            self.state.fill_alpha
        };
        // Translucent and blended runs stay per glyph to composite in order.
        if constant_color(&pattern).is_some()
            || alpha < 1.0
            || self.state.blend != BlendMode::Normal
        {
            return;
        }
        let (width, height) = (self.canvas.width(), self.canvas.height());
        self.pattern_run = Some(PatternRun {
            pattern,
            ctm: self.state.ctm,
            clip: self.mask.clone(),
            mask: ClipMask::none(width, height),
            width,
            height,
            alpha,
            blend: self.state.blend,
            bounds: None,
            footprint: None,
        });
    }

    fn flush_pattern_run(&mut self) -> crate::Result<()> {
        let Some(run) = self.pattern_run.take() else {
            return Ok(());
        };
        let Some(bounds) = run.bounds else {
            return Ok(());
        };
        let polylines = bounds.polygon();
        self.paint_pattern(
            &run.pattern,
            &polylines,
            &run.mask,
            run.ctm,
            run.alpha,
            run.blend,
        )
    }

    /// Mode-0 solid edge-cache colour; `None` selects pattern masks or no ink.
    pub(super) fn edge_fill_color(&self, mode: i64) -> Option<Color> {
        if mode != 0 {
            return None;
        }
        match &self.state.pattern {
            Some(pattern) => constant_color(pattern),
            None if matches!(self.state.space, Some(Space::Pattern)) => None,
            None => Some(self.state.fill),
        }
    }

    /// Whether either painted half uses pattern state, including an empty space.
    pub(super) fn pattern_text_active(&self, mode: i64) -> bool {
        let filled = matches!(mode, 0 | 2 | 4 | 6)
            && (self.state.pattern.is_some() || matches!(self.state.space, Some(Space::Pattern)));
        let stroked = matches!(mode, 1 | 2 | 5 | 6)
            && (self.state.stroke_pattern.is_some()
                || matches!(self.state.stroke_space, Some(Space::Pattern)));
        filled || stroked
    }

    /// Transform and paint one outline without borrowing the solid glyph buffer.
    pub(super) fn place_pattern_glyph(
        &mut self,
        glyph: &Rc<Glyph>,
        transform: Matrix,
        mode: i64,
    ) -> crate::Result<()> {
        let mut scratch = core::mem::take(&mut self.pattern_scratch);
        let mut polygons = core::mem::take(&mut scratch.polygons);
        let count = glyph.contours.len();
        if polygons.len() < count {
            polygons.resize_with(count, Vec::new);
        }
        for (polygon, contour) in polygons.iter_mut().zip(glyph.contours.iter()) {
            polygon.clear();
            polygon.extend(contour.iter().map(|point| transform.apply(*point)));
        }
        let result = self.place_pattern_polygons(&polygons[..count], mode, &mut scratch);
        scratch.polygons = polygons;
        self.pattern_scratch = scratch;
        result
    }

    fn place_pattern_polygons(
        &mut self,
        polygons: &[Vec<Point>],
        mode: i64,
        scratch: &mut Scratch,
    ) -> crate::Result<()> {
        // Keep the established text-clipping order for modes 4–7.
        if matches!(mode, 4..=7) {
            crate::raster_clip::clip_mask_in_place(
                &mut self.mask,
                self.canvas.width(),
                self.canvas.height(),
                polygons,
                false,
            );
        }
        if mode == 7 {
            return Ok(());
        }
        let filled = matches!(mode, 0 | 2 | 4 | 6);
        let stroked = matches!(mode, 1 | 2 | 5 | 6);
        let mut outline = Vec::new();
        if stroked {
            // Solid glyph stroke construction; line width follows the content CTM.
            let width = if self.state.line_width == 0.0 {
                1.0
            } else {
                self.state.line_width * super::determinant_scale(self.state.ctm)
            };
            for polygon in polygons {
                let mut closed = polygon.clone();
                if let Some(first) = closed.first().copied() {
                    closed.push(first);
                }
                outline.extend(stroke_outline(
                    &[closed],
                    width,
                    self.state.cap,
                    self.state.join,
                    self.state.miter_limit,
                ));
            }
        }
        if let Some(mut run) = self.pattern_run.take() {
            let painted_polygons: &[Vec<Point>] = if mode == 1 { &outline } else { polygons };
            let mut current_bounds = None;
            include_bounds(&mut current_bounds, painted_polygons);
            let current_footprint = current_bounds.map(Bounds::expanded);
            if let (Some(previous), Some(current)) = (run.footprint, current_footprint)
                && previous.intersects(current)
            {
                // Expanded footprints prove whether source-over order matters.
                self.pattern_run = Some(run);
                self.flush_pattern_run()?;
                return self.paint_pattern_polygons(painted_polygons, mode == 1, scratch);
            }
            let over_budget = run.bounds.is_some()
                && current_bounds.is_some_and(|current| {
                    let union = run
                        .bounds
                        .map_or(current, |previous| previous.union(current));
                    tile_cells(&run.pattern, run.ctm, union).is_some_and(|cells| {
                        cells > super::MAX_TILE_CELLS || cells > self.tile_budget.get()
                    })
                });
            if over_budget {
                // Empty union gaps must not suppress valid separate glyphs.
                // Flush the old run and retry this glyph in a fresh batch. An
                // empty batch is never split, so one large glyph can still report.
                self.pattern_run = Some(run);
                self.flush_pattern_run()?;
                self.begin_pattern_run();
                return self.place_pattern_polygons(polygons, mode, scratch);
            }
            let painted = rasterize_into(
                &run.clip,
                run.width,
                run.height,
                painted_polygons,
                &mut run.mask,
                true,
                scratch,
            );
            if painted && let Some(current) = current_bounds {
                run.bounds = Some(
                    run.bounds
                        .map_or(current, |previous| previous.union(current)),
                );
            }
            if painted && let Some(current) = current_footprint {
                run.footprint = Some(
                    run.footprint
                        .map_or(current, |previous| previous.union(current)),
                );
            }
            self.pattern_run = Some(run);
            return Ok(());
        }
        if filled {
            self.paint_pattern_polygons(polygons, false, scratch)?;
        }
        if stroked && !outline.is_empty() {
            self.paint_pattern_polygons(&outline, true, scratch)?;
        }
        Ok(())
    }

    fn paint_pattern_polygons(
        &mut self,
        polylines: &[Vec<Point>],
        stroke: bool,
        scratch: &mut Scratch,
    ) -> crate::Result<()> {
        let pattern = if stroke {
            self.state.stroke_pattern.clone()
        } else {
            self.state.pattern.clone()
        };
        let alpha = if stroke {
            self.state.stroke_alpha
        } else {
            self.state.fill_alpha
        };
        if let Some(pattern) = pattern {
            if let Some(color) = constant_color(&pattern) {
                self.paint_solid_glyph(polylines, color, alpha);
                return Ok(());
            }
            let (width, height) = (self.canvas.width(), self.canvas.height());
            let mut mask = ClipMask::none(width, height);
            if !rasterize_into(
                &self.mask, width, height, polylines, &mut mask, false, scratch,
            ) {
                return Ok(());
            }
            // Coverage uses the glyph transform; paint uses only the content CTM.
            return self.paint_pattern(
                &pattern,
                polylines,
                &mask,
                self.state.ctm,
                alpha,
                self.state.blend,
            );
        }
        let empty = if stroke {
            matches!(self.state.stroke_space, Some(Space::Pattern))
        } else {
            matches!(self.state.space, Some(Space::Pattern))
        };
        if empty {
            return Ok(());
        }
        let color = if stroke {
            self.state.stroke
        } else {
            self.state.fill
        };
        self.paint_solid_glyph(polylines, color, alpha);
        Ok(())
    }

    fn paint_solid_glyph(&mut self, polylines: &[Vec<Point>], color: Color, alpha: f64) {
        fill_polygons_with(
            self.canvas,
            &self.mask,
            polylines,
            color,
            false,
            alpha,
            self.state.blend,
            &mut self.fill,
        );
    }
}

/// Solid-equivalent sub-scanlines and horizontal fractions in a byte mask,
/// multiplied by the parent clip. Expanded footprints keep batched glyphs from
/// sharing a device pixel, so `union` never composites two coverages with `max`.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss
)]
fn rasterize_into(
    parent: &ClipMask,
    width: u32,
    height: u32,
    polygons: &[Vec<Point>],
    out: &mut ClipMask,
    union: bool,
    scratch: &mut Scratch,
) -> bool {
    let Scratch {
        edges,
        crossings,
        spans,
        coverage,
        ..
    } = scratch;
    edges_of_into(polygons, edges);
    if edges.is_empty() {
        return false;
    }
    let (low, high) = edges
        .iter()
        .fold((f64::MAX, f64::MIN), |(low, high), edge| {
            (low.min(edge.low), high.max(edge.high))
        });
    if high <= low {
        return false;
    }
    let first_row = ((low - 0.5).ceil().max(0.0) as u32).min(height);
    let past_last = ((high - 0.5).ceil().max(0.0) as u32).min(height);
    let output = out.coverage_mut();
    let row_width = width as usize;
    let mut painted = false;
    for y in first_row..past_last {
        spans_row_into(edges, None, f64::from(y), false, crossings, spans);
        let mut low_x = i64::MAX;
        let mut high_x = i64::MIN;
        for row in spans.iter() {
            for (start, end) in row {
                let (first, past) = span_pixels(*start, *end);
                low_x = low_x.min(first);
                high_x = high_x.max(past);
            }
        }
        let canvas_width = i64::from(width);
        let low_x = low_x.clamp(0, canvas_width);
        let high_x = high_x.clamp(0, canvas_width);
        if low_x >= high_x {
            continue;
        }
        coverage.clear();
        coverage.resize(usize::try_from(high_x - low_x).unwrap_or(0), 0.0);
        for row in spans.iter() {
            for (start, end) in row {
                accumulate_span(*start, *end, low_x, high_x, coverage);
            }
        }
        let low_x = usize::try_from(low_x).unwrap_or(0);
        let parent_row = parent.row(y);
        for (index, covered) in coverage.iter().enumerate() {
            if *covered <= 0.0 {
                continue;
            }
            let Some(parent_coverage) = parent_row.get(low_x + index).copied() else {
                continue;
            };
            if parent_coverage == 0 {
                continue;
            }
            let fraction = (*covered / AA_SUBROWS as f64).min(1.0);
            let byte = crate::canvas::convert::round_byte(fraction * f64::from(parent_coverage));
            if byte == 0 {
                continue;
            }
            let output_index = y as usize * row_width + low_x + index;
            if union {
                output[output_index] = output[output_index].max(byte);
            } else {
                output[output_index] = byte;
            }
            painted = true;
        }
    }
    painted
}
