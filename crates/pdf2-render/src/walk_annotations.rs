//! Annotation appearance streams (`12.5.5`): `/Annots → /AP → /N`, plus
//! deterministic defaults for graphic annotations without a usable normal appearance.
//!
//! Split from `walk.rs` so the annotation path has its own file: placement maps
//! the transformed `/BBox` onto `/Rect`, `/AS` chooses a state dictionary and
//! the annotation's own `/CA` opacity and `/BM` blend mode apply to the whole
//! appearance through an offscreen buffer.

use super::*;

#[path = "walk_annotation_default_content.rs"]
mod default_content;
#[path = "walk_annotation_default_misc.rs"]
mod default_misc;
#[path = "walk_annotation_default_read.rs"]
mod default_read;
#[path = "walk_annotation_defaults.rs"]
mod defaults;

/// The result of selecting an explicit normal appearance. A non-empty state
/// dictionary is explicit even when `/AS` selects nothing; only a
/// missing/unusable `/N` definition is eligible for reader-side synthesis.
enum NormalAppearance {
    Stream(pdf2::Stream),
    Missing,
    ExplicitEmpty,
}

impl Walker<'_> {
    /// Draw every annotation appearance, generating deterministic defaults for
    /// supported graphic annotations without a usable `/N` (12.5.5, 12.5.6).
    ///
    /// `/Rect` is the area the annotation occupies in page user space;
    /// `/AP /N` is the normal appearance, either a form stream or a dictionary
    /// of them keyed by `/AS`. Annotations flagged invisible, hidden or
    /// no-view are skipped, which is what a viewer does with them. The
    /// annotation's `/CA` opacity and `/BM` blend mode apply to the whole
    /// appearance (Table 164), composited through an offscreen buffer.
    pub(super) fn draw_annotations(&mut self, page: &Page) -> crate::Result<()> {
        let Some(id) = page.id else {
            return Ok(());
        };
        let annotations = match self.document.get_object(id)? {
            Object::Dictionary(dict) => match dict.get(b"Annots") {
                Some(value) => resolve(self.document, Some(value))?,
                None => return Ok(()),
            },
            _ => return Ok(()),
        };
        let Object::Array(annotations) = annotations else {
            return Ok(());
        };
        if annotations.len() > 4096 {
            return Err(Error::TooMany {
                what: "page annotation entries",
                limit: 4096,
            });
        }
        for annotation in annotations {
            let annotation = resolve(self.document, Some(&annotation))?;
            let Object::Dictionary(dict) = annotation else {
                continue;
            };
            if annotation_is_hidden(self.document, &dict)
                || self
                    .oc
                    .as_ref()
                    .is_some_and(|oc| !oc.allows_annotation(self.document, &dict))
            {
                continue;
            }
            let rect_of_resolved =
                |value: &Object| resolve_ref(self.document, value).as_ref().and_then(rect_of);
            let Some(rect) = dict.get(b"Rect").and_then(rect_of_resolved) else {
                continue;
            };
            if rect.width() <= 0.0 || rect.height() <= 0.0 {
                continue;
            }
            let appearance = match self.normal_appearance(&dict)? {
                NormalAppearance::Stream(appearance) => appearance,
                NormalAppearance::Missing => {
                    let Some(appearance) = self.default_appearance(&dict, rect)? else {
                        continue;
                    };
                    appearance
                }
                // Explicit streams and non-empty state dictionaries always
                // win; an `/AS` miss still draws nothing (12.5.5).
                NormalAppearance::ExplicitEmpty => continue,
            };
            let Some(bbox) = appearance.dict().get(b"BBox").and_then(rect_of_resolved) else {
                continue;
            };
            let matrix = resolved_matrix(self.document, appearance.dict());
            // The appearance's box, after its own matrix, is what gets mapped
            // onto `/Rect`.
            let corners = [
                Point::new(bbox.x0, bbox.y0),
                Point::new(bbox.x1, bbox.y0),
                Point::new(bbox.x1, bbox.y1),
                Point::new(bbox.x0, bbox.y1),
            ]
            .map(|point| matrix.apply(point));
            let (min_x, max_x) = corners
                .iter()
                .fold((f64::MAX, f64::MIN), |(low, high), point| {
                    (low.min(point.x), high.max(point.x))
                });
            let (min_y, max_y) = corners
                .iter()
                .fold((f64::MAX, f64::MIN), |(low, high), point| {
                    (low.min(point.y), high.max(point.y))
                });
            let width = max_x - min_x;
            let height = max_y - min_y;
            if width <= 0.0 || height <= 0.0 {
                continue;
            }
            let scale_x = rect.width() / width;
            let scale_y = rect.height() / height;
            let place = Matrix::new(
                scale_x,
                0.0,
                0.0,
                scale_y,
                rect.x0 - min_x * scale_x,
                rect.y0 - min_y * scale_y,
            );
            let opacity = match dict.get(b"CA") {
                Some(value) => resolve_ref(self.document, value)
                    .and_then(|value| value.as_real())
                    .filter(|value| value.is_finite())
                    .map_or(1.0, |value| value.clamp(0.0, 1.0)),
                None => 1.0,
            };
            let blend = match dict.get(b"BM") {
                Some(value) => {
                    let resolved = resolve_ref(self.document, value);
                    // An array names its preferred modes in order: the first
                    // one recognized is used (11.6.3), not merely the first.
                    let mode = match resolved.as_ref() {
                        Some(Object::Name(name)) => BlendMode::from_name(name),
                        Some(Object::Array(items)) => items
                            .iter()
                            .filter_map(|item| resolve_ref(self.document, item))
                            .filter_map(|item| item.as_name().and_then(BlendMode::from_name))
                            .next(),
                        _ => None,
                    };
                    match mode {
                        Some(mode) => mode,
                        None => {
                            self.report.note(b"BM");
                            BlendMode::Normal
                        }
                    }
                }
                None => BlendMode::Normal,
            };
            if opacity >= 1.0 && blend == BlendMode::Normal {
                self.run_form_nested(&appearance, place)?;
            } else {
                self.draw_appearance_group(&appearance, place, opacity, blend)?;
            }
        }
        Ok(())
    }

    /// Render one annotation appearance into an offscreen buffer and composite
    /// it with the annotation's `/CA` opacity and `/BM` blend mode.
    fn draw_appearance_group(
        &mut self,
        appearance: &pdf2::Stream,
        place: Matrix,
        opacity: f64,
        blend: BlendMode,
    ) -> crate::Result<()> {
        if opacity <= 0.0 {
            return Ok(());
        }
        let width = self.canvas.width();
        let height = self.canvas.height();
        let Some(_offscreen) = super::reserve_offscreen(&self.offscreen_budget, width, height)
        else {
            self.report.note(b"AP");
            return Ok(());
        };
        let mut buffer = Canvas::transparent(width, height);
        let mut group_report = Report::default();
        let mut walker = Walker {
            canvas: &mut buffer,
            report: &mut group_report,
            document: self.document,
            resources: self.resources.clone(),
            state: self.state.clone(),
            stack: Vec::new(),
            path: ContentPath::new(),
            pending_clip: None,
            mask: ClipMask::all(width, height),
            form_depth: self.form_depth,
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
        walker.run_form_nested(appearance, place)?;
        let annotation_glyphs = core::mem::take(&mut walker.glyphs);
        drop(walker);
        if self.trace_glyphs
            && self.glyphs.len().saturating_add(annotation_glyphs.len()) > super::MAX_TRACED_GLYPHS
        {
            return Err(Error::TooMany {
                what: "traced glyphs",
                limit: super::MAX_TRACED_GLYPHS,
            });
        }
        self.glyphs.extend(annotation_glyphs);
        for (name, count) in &group_report.unsupported {
            for _ in 0..*count {
                self.report.note(name.as_bytes());
            }
        }
        for y in 0..height {
            self.canvas.touch_row(y);
            for x in 0..width {
                let Some([r, g, b, a]) = buffer.pixel(x, y) else {
                    continue;
                };
                if a == 0 {
                    continue;
                }
                let alpha = f64::from(a) / 255.0 * opacity;
                self.canvas
                    .blend_rgb_untouched(x, y, [r, g, b], alpha, blend);
            }
        }
        Ok(())
    }

    /// The annotation's normal appearance: a form stream, the `/AS` entry of
    /// a dictionary of them, or whether synthesis is permitted.
    fn normal_appearance(&self, dict: &Dictionary) -> crate::Result<NormalAppearance> {
        let Some(ap) = dict.get(b"AP") else {
            return Ok(NormalAppearance::Missing);
        };
        let Object::Dictionary(ap) = resolve(self.document, Some(ap))? else {
            return Ok(NormalAppearance::Missing);
        };
        let Some(normal) = ap.get(b"N") else {
            return Ok(NormalAppearance::Missing);
        };
        let normal = resolve(self.document, Some(normal))?;
        match normal {
            Object::Stream(stream) => Ok(NormalAppearance::Stream(stream)),
            Object::Dictionary(states) => {
                if states.iter().next().is_none() {
                    return Ok(NormalAppearance::Missing);
                }
                // `/AS` names the state a viewer shows; without it the first
                // entry is the only thing to go on. If `/AS` names a state the
                // dictionary does not define, nothing is drawn (12.5.5).
                let state_name = dict
                    .get(b"AS")
                    .and_then(|value| resolve_ref(self.document, value))
                    .and_then(|value| value.as_name().map(<[u8]>::to_vec));
                let state = match state_name {
                    Some(name) => states.get(name.as_slice()).cloned(),
                    None => states.iter().next().map(|(_, value)| value.clone()),
                };
                match state {
                    Some(value) => match resolve(self.document, Some(&value))? {
                        Object::Stream(stream) => Ok(NormalAppearance::Stream(stream)),
                        _ => Ok(NormalAppearance::ExplicitEmpty),
                    },
                    None => Ok(NormalAppearance::ExplicitEmpty),
                }
            }
            _ => Ok(NormalAppearance::Missing),
        }
    }
}
