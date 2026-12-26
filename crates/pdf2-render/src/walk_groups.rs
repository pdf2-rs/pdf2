//! Transparency groups: marked-content groups and Form XObject groups, plus
//! the soft-mask group's `/Matrix`/`/BBox` placement.
//!
//! Kept out of `walk.rs` so the content walker stays within the file-length
//! gate; the methods extend the same [`Walker`] type.

use super::*;

/// The mask group's coordinate system is its form `/Matrix` concatenated with
/// the CTM at `gs` (11.6.5.1), and its shape is clipped to `/BBox`.
pub(super) fn soft_mask_placement(
    document: &Document,
    stream: &pdf2::Stream,
    ctm: Matrix,
    width: u32,
    height: u32,
) -> (Matrix, ClipMask) {
    let matrix = crate::matrix_util::resolved_matrix(document, stream.dict());
    let group_ctm = matrix.multiply(ctm);
    let mut group_mask = ClipMask::all(width, height);
    if let Some(bbox) = stream
        .dict()
        .get(b"BBox")
        .and_then(|value| resolve_ref(document, value))
        .as_ref()
        .and_then(rect_of)
    {
        let corners = [
            Point::new(bbox.x0, bbox.y0),
            Point::new(bbox.x1, bbox.y0),
            Point::new(bbox.x1, bbox.y1),
            Point::new(bbox.x0, bbox.y1),
        ]
        .map(|point| group_ctm.apply(point));
        crate::raster_clip::clip_mask_in_place(
            &mut group_mask,
            width,
            height,
            &[corners.to_vec()],
            false,
        );
    }
    (group_ctm, group_mask)
}

impl Walker<'_> {
    /// Render a transparency group (`11.6.6`): the content between `BDC`/`BMC`
    /// and its matching `EMC` is drawn into an offscreen buffer that keeps its
    /// own per-pixel alpha, then poured onto the page by source-over. The
    /// group's `/ca` scales the whole group; knockout (`/K`) is drawn
    /// source-over, matching poppler.
    pub(super) fn render_transparency_group(
        &mut self,
        content: &[u8],
        _attrs: Option<&Dictionary>,
    ) -> crate::Result<()> {
        // A group that knocks out (`/K true`) would have its shapes erase one
        // another inside the group, but poppler renders it source-over anyway —
        // `/K true` and `/K false` paint identically on every page tested, even
        // with a translucent shape — so the group is drawn like any other rather
        // than dropped. Dropping it would blank content the oracle paints.
        let Some(_offscreen) = reserve_offscreen(
            &self.offscreen_budget,
            self.canvas.width(),
            self.canvas.height(),
        ) else {
            self.report.note(b"BDC");
            return Ok(());
        };
        let mut buffer = Canvas::transparent(self.canvas.width(), self.canvas.height());
        let mut group_report = Report::default();
        let resources = self.resources.clone();
        let state = State {
            ctm: self.state.ctm,
            // The group starts from the current graphics state's colour and
            // alpha, but a clean clip and path.
            ..State::new(self.state.ctm)
        };
        let mut walker = Walker {
            canvas: &mut buffer,
            report: &mut group_report,
            document: self.document,
            resources,
            state,
            stack: Vec::new(),
            path: ContentPath::new(),
            pending_clip: None,
            mask: ClipMask::all(self.canvas.width(), self.canvas.height()),
            form_depth: self.form_depth,
            tile_budget: Rc::clone(&self.tile_budget),
            offscreen_budget: Rc::clone(&self.offscreen_budget),
            soft_mask_depth: self.soft_mask_depth,
            stream_starts: Vec::new(),
            uncoloured_cell: false,
            compat: false,
            glyphs: Vec::new(),
            // A transparency group inherits the page's optional-content
            // configuration and the enclosing sequences' gating, so a group
            // drawn inside a hidden `/OC` sequence stays hidden.
            oc: self.oc.clone(),
            oc_stack: self.oc_stack.clone(),
            image_cache: self.image_cache.clone(),
            image_interpolation: self.image_interpolation,
            #[cfg(feature = "icc")]
            output_intents: Rc::clone(&self.output_intents),
            small_images: self.small_images.clone(),
            fonts: BTreeMap::new(),
            fill: FillScratch::default(),
            glyph_polygons: Vec::new(),
            pattern_run: None,
            pattern_scratch: glyph_pattern::Scratch::default(),
            rect_coverage: Vec::new(),
            trace_glyphs: false,
        };
        walker.run(content)?;
        for (name, count) in &group_report.unsupported {
            for _ in 0..*count {
                self.report.note(name.as_bytes());
            }
        }
        // The group composites onto the backdrop at its own accumulated alpha:
        // the content's paint alpha is already in the buffer, so the pour is at
        // full opacity. A `/Group` dictionary's `/ca`/`/CA` is *not* the group's
        // opacity onto the page — verified against poppler, which renders a
        // `/ca 0.5` group identically to one with no `/ca` — so it is not read
        // here; the group's transparency is what its shapes painted.
        self.canvas.composite_group(&buffer, 1.0);
        Ok(())
    }

    /// Run an isolated transparency group XObject (`11.6.6`): its content is
    /// composited into a transparent buffer with initial blend Normal and
    /// alpha 1, then the result is painted into the parent with the parent's
    /// blend, alpha, soft mask and `/BBox` clip.
    pub(super) fn run_isolated_form(
        &mut self,
        content: &[u8],
        resources: Option<Rc<Dictionary>>,
        bbox: pdf2::Rect,
        matrix: Matrix,
        outer: Matrix,
    ) -> crate::Result<()> {
        let width = self.canvas.width();
        let height = self.canvas.height();
        let Some(_offscreen) = reserve_offscreen(&self.offscreen_budget, width, height) else {
            self.report.note(b"Do");
            return Ok(());
        };
        let mut buffer = Canvas::transparent(width, height);
        let mut group_report = Report::default();
        let ctm = matrix.multiply(outer).multiply(self.state.ctm);
        let mut state = self.state.clone();
        state.ctm = ctm;
        state.blend = BlendMode::Normal;
        state.fill_alpha = 1.0;
        state.stroke_alpha = 1.0;
        let mut walker = Walker {
            canvas: &mut buffer,
            report: &mut group_report,
            document: self.document,
            resources,
            state,
            stack: Vec::new(),
            path: ContentPath::new(),
            pending_clip: None,
            mask: ClipMask::all(width, height),
            form_depth: self.form_depth + 1,
            tile_budget: Rc::clone(&self.tile_budget),
            offscreen_budget: Rc::clone(&self.offscreen_budget),
            soft_mask_depth: self.soft_mask_depth,
            stream_starts: Vec::new(),
            uncoloured_cell: false,
            compat: false,
            glyphs: Vec::new(),
            oc: self.oc.clone(),
            oc_stack: self.oc_stack.clone(),
            image_cache: self.image_cache.clone(),
            image_interpolation: self.image_interpolation,
            #[cfg(feature = "icc")]
            output_intents: Rc::clone(&self.output_intents),
            small_images: self.small_images.clone(),
            fonts: BTreeMap::new(),
            fill: FillScratch::default(),
            glyph_polygons: Vec::new(),
            pattern_run: None,
            pattern_scratch: glyph_pattern::Scratch::default(),
            rect_coverage: Vec::new(),
            trace_glyphs: self.trace_glyphs,
        };
        let result = walker.run(content);
        let group_glyphs = core::mem::take(&mut walker.glyphs);
        drop(walker);
        result?;
        if self.trace_glyphs
            && self.glyphs.len().saturating_add(group_glyphs.len()) > MAX_TRACED_GLYPHS
        {
            return Err(Error::TooMany {
                what: "traced glyphs",
                limit: MAX_TRACED_GLYPHS,
            });
        }
        self.glyphs.extend(group_glyphs);
        for (name, count) in &group_report.unsupported {
            for _ in 0..*count {
                self.report.note(name.as_bytes());
            }
        }
        let corners = [
            Point::new(bbox.x0, bbox.y0),
            Point::new(bbox.x1, bbox.y0),
            Point::new(bbox.x1, bbox.y1),
            Point::new(bbox.x0, bbox.y1),
        ]
        .map(|point| ctm.apply(point));
        let mut mask = self.mask.clone();
        crate::raster_clip::clip_mask_in_place(
            &mut mask,
            width,
            height,
            &[corners.to_vec()],
            false,
        );
        let alpha_constant = self.state.fill_alpha;
        let blend = self.state.blend;
        for y in buffer.dirty_rows() {
            self.canvas.touch_row(y);
            let row = mask.row(y);
            for (x, &coverage) in row.iter().enumerate() {
                if coverage == 0 {
                    continue;
                }
                let Ok(x32) = u32::try_from(x) else {
                    continue;
                };
                let Some([r, g, b, a]) = buffer.pixel(x32, y) else {
                    continue;
                };
                if a == 0 {
                    continue;
                }
                let alpha = crate::canvas::BYTE_VALUE[usize::from(a)]
                    * crate::canvas::BYTE_VALUE[usize::from(coverage)]
                    * alpha_constant;
                self.canvas
                    .blend_rgb_untouched(x32, y, [r, g, b], alpha, blend);
            }
        }
        Ok(())
    }
}
