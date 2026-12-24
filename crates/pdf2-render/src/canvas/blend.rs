//! Fast pixel-blend paths for the canvas.

use super::{BlendMode, Canvas, component_to_byte};

#[path = "blend_run.rs"]
mod blend_run;
/// `B(Cb, Cs)` for the four non-separable modes.
#[inline(always)]
pub(super) fn non_separable(mode: BlendMode, backdrop: [f64; 3], source: [f64; 3]) -> [f64; 3] {
    match mode {
        BlendMode::Hue => super::set_luminance(
            super::set_saturation(source, super::saturation(backdrop)),
            super::luminance(backdrop),
        ),
        BlendMode::Saturation => super::set_luminance(
            super::set_saturation(backdrop, super::saturation(source)),
            super::luminance(backdrop),
        ),
        BlendMode::Color => super::set_luminance(source, super::luminance(backdrop)),
        _ => super::set_luminance(backdrop, super::luminance(source)),
    }
}

/// `B(Cb, Cs)` for all three channels of a separable mode, dispatching on the
/// mode once per pixel instead of once per channel.
#[inline(always)]
pub(super) fn separable_rgb(mode: BlendMode, backdrop: [f64; 3], source: [f64; 3]) -> [f64; 3] {
    match mode {
        BlendMode::Multiply => [
            backdrop[0] * source[0],
            backdrop[1] * source[1],
            backdrop[2] * source[2],
        ],
        BlendMode::Screen => [
            backdrop[0] + source[0] - backdrop[0] * source[0],
            backdrop[1] + source[1] - backdrop[1] * source[1],
            backdrop[2] + source[2] - backdrop[2] * source[2],
        ],
        BlendMode::Overlay => separable_rgb(BlendMode::HardLight, source, backdrop),
        BlendMode::Darken => [
            backdrop[0].min(source[0]),
            backdrop[1].min(source[1]),
            backdrop[2].min(source[2]),
        ],
        BlendMode::Lighten => [
            backdrop[0].max(source[0]),
            backdrop[1].max(source[1]),
            backdrop[2].max(source[2]),
        ],
        BlendMode::ColorDodge => [
            color_dodge(backdrop[0], source[0]),
            color_dodge(backdrop[1], source[1]),
            color_dodge(backdrop[2], source[2]),
        ],
        BlendMode::ColorBurn => [
            color_burn(backdrop[0], source[0]),
            color_burn(backdrop[1], source[1]),
            color_burn(backdrop[2], source[2]),
        ],
        BlendMode::HardLight => [
            hard_light(backdrop[0], source[0]),
            hard_light(backdrop[1], source[1]),
            hard_light(backdrop[2], source[2]),
        ],
        BlendMode::SoftLight => [
            soft_light(backdrop[0], source[0]),
            soft_light(backdrop[1], source[1]),
            soft_light(backdrop[2], source[2]),
        ],
        BlendMode::Difference => [
            (backdrop[0] - source[0]).abs(),
            (backdrop[1] - source[1]).abs(),
            (backdrop[2] - source[2]).abs(),
        ],
        BlendMode::Exclusion => [
            backdrop[0] + source[0] - 2.0 * backdrop[0] * source[0],
            backdrop[1] + source[1] - 2.0 * backdrop[1] * source[1],
            backdrop[2] + source[2] - 2.0 * backdrop[2] * source[2],
        ],
        _ => source,
    }
}

/// `(1 - ab)·Cs + ab·B(Cb, Cs)`: a transparent backdrop contributes no colour
/// to the blend, so the source shows straight through where `ab` is 0.
#[inline(always)]
pub(super) fn weight_backdrop(
    source: [f64; 3],
    combined: [f64; 3],
    backdrop_alpha: f64,
) -> [f64; 3] {
    if backdrop_alpha >= 1.0 {
        return combined;
    }
    let keep = 1.0 - backdrop_alpha;
    [
        source[0] * keep + combined[0] * backdrop_alpha,
        source[1] * keep + combined[1] * backdrop_alpha,
        source[2] * keep + combined[2] * backdrop_alpha,
    ]
}

#[inline(always)]
fn color_dodge(backdrop: f64, source: f64) -> f64 {
    if backdrop <= 0.0 {
        0.0
    } else if source >= 1.0 {
        1.0
    } else {
        (backdrop / (1.0 - source)).min(1.0)
    }
}

#[inline(always)]
fn color_burn(backdrop: f64, source: f64) -> f64 {
    if backdrop >= 1.0 {
        1.0
    } else if source <= 0.0 {
        0.0
    } else {
        1.0 - ((1.0 - backdrop) / source).min(1.0)
    }
}

#[inline(always)]
fn hard_light(backdrop: f64, source: f64) -> f64 {
    if source <= 0.5 {
        backdrop * (2.0 * source)
    } else {
        let source = 2.0 * source - 1.0;
        backdrop + source - backdrop * source
    }
}

#[inline(always)]
fn soft_light(backdrop: f64, source: f64) -> f64 {
    if source <= 0.5 {
        backdrop - (1.0 - 2.0 * source) * backdrop * (1.0 - backdrop)
    } else {
        let d = if backdrop <= 0.25 {
            ((16.0 * backdrop - 12.0) * backdrop + 4.0) * backdrop
        } else {
            backdrop.sqrt()
        };
        backdrop + (2.0 * source - 1.0) * (d - backdrop)
    }
}

/// `byte / 255.0` for every coverage byte, computed once. Floating-point
/// division cannot be strength-reduced to a multiply without changing the last
/// bit, so the table replaces three divisions per antialiased glyph pixel.
#[allow(clippy::cast_precision_loss)]
pub(crate) const BYTE_VALUE: [f64; 256] = {
    let mut table = [0.0; 256];
    let mut index = 0;
    while index < 256 {
        table[index] = index as f64 / 255.0;
        index += 1;
    }
    table
};

/// Per-channel byte table for normal source-over blending at one source and
/// alpha, built from the exact arithmetic of [`Canvas::blend_normal_untouched`].
///
/// A translucent fill that covers a whole row interior would otherwise repeat
/// the three lookup-table loads, multiplies and roundings per pixel; the table
/// turns each channel into one indexed byte load with bit-identical output.
/// The cached table remembers the source and alpha it was built for, so a
/// caller can reuse it across rows and fills.
pub(crate) struct NormalByteLut {
    source: [u64; 3],
    alpha: u64,
    channels: [[u8; 256]; 3],
}

impl NormalByteLut {
    /// Build the table for `source` (components already divided by 255) at the
    /// clamped `alpha`.
    pub(crate) fn build(source: [f64; 3], alpha: f64) -> Self {
        let inverse = 1.0 - alpha;
        let channels = [0, 1, 2].map(|channel| {
            let mut table = [0_u8; 256];
            for (backdrop, slot) in table.iter_mut().enumerate() {
                *slot = component_to_byte(source[channel] * alpha + BYTE_VALUE[backdrop] * inverse);
            }
            table
        });
        Self {
            source: source.map(f64::to_bits),
            alpha: alpha.to_bits(),
            channels,
        }
    }

    pub(crate) fn matches(&self, source: [f64; 3], alpha: f64) -> bool {
        self.source == source.map(f64::to_bits) && self.alpha == alpha.to_bits()
    }

    /// Rewrite a run of RGBA pixels (four bytes each) in place.
    pub(crate) fn apply(&self, pixels: &mut [u8]) {
        for pixel in pixels.as_chunks_mut::<4>().0 {
            pixel[0] = self.channels[0][usize::from(pixel[0])];
            pixel[1] = self.channels[1][usize::from(pixel[1])];
            pixel[2] = self.channels[2][usize::from(pixel[2])];
            pixel[3] = 255;
        }
    }
}

impl Canvas {
    /// Write `pixels` consecutive opaque pixels starting at byte offset
    /// `byte_start`, filling the run through pixel chunks.
    ///
    /// The caller has already marked the row dirty and checked bounds. Every
    /// pixel becomes exactly `[r, g, b, 255]`, matching the alpha-one normal
    /// blend path for a fully covered run. Chunk writes let the compiler emit
    /// wide stores instead of a chain of overlapping `copy_within` calls whose
    /// doubling count grows with the row width.
    #[inline]
    pub(crate) fn write_opaque_pixels(
        &mut self,
        byte_start: usize,
        pixels: usize,
        [r, g, b]: [u8; 3],
    ) {
        if pixels == 0 {
            return;
        }
        if self.uniform.is_some() {
            self.uniform = None;
        }
        let length = pixels * 4;
        let slice = &mut self.pixels[byte_start..byte_start + length];
        for pixel in slice.as_chunks_mut::<4>().0 {
            *pixel = [r, g, b, 255];
        }
    }

    /// Mutable row bytes for an opaque full-coverage writer that has already
    /// marked the row dirty and checked bounds.
    pub(crate) fn row_bytes_mut(&mut self, y: u32) -> &mut [u8] {
        self.uniform = None;
        let stride = self.width as usize * 4;
        &mut self.pixels[y as usize * stride..][..stride]
    }

    /// Write an opaque pixel whose index is already in bounds and whose
    /// uniform cache has been cleared by the caller.
    #[inline]
    pub(crate) fn write_opaque_untouched(&mut self, index: usize, [r, g, b]: [u8; 3]) {
        self.pixels[index..index + 4].copy_from_slice(&[r, g, b, 255]);
    }

    /// Normal-mode source-over on an opaque canvas for a run of consecutive
    /// pixels at one `alpha`, matching [`Canvas::blend_rgb_untouched`]'s
    /// non-group Normal arithmetic exactly. The row must already be marked
    /// dirty and the run checked to be inside the canvas row.
    pub(crate) fn blend_normal_run(
        &mut self,
        y: u32,
        left: usize,
        colours: &[[u8; 3]],
        alpha: f64,
    ) {
        if colours.is_empty() || alpha <= 0.0 {
            return;
        }
        self.uniform = None;
        let alpha = alpha.clamp(0.0, 1.0);
        let row_base = y as usize * self.width as usize * 4;
        let pixels = &mut self.pixels[row_base + left * 4..][..colours.len() * 4];
        if alpha >= 1.0 {
            for (pixel, &[r, g, b]) in pixels.as_chunks_mut::<4>().0.iter_mut().zip(colours) {
                *pixel = [r, g, b, 255];
            }
            return;
        }
        let inverse = 1.0 - alpha;
        for (pixel, &[r, g, b]) in pixels.as_chunks_mut::<4>().0.iter_mut().zip(colours) {
            let backdrop = [
                BYTE_VALUE[usize::from(pixel[0])],
                BYTE_VALUE[usize::from(pixel[1])],
                BYTE_VALUE[usize::from(pixel[2])],
            ];
            let source = [
                BYTE_VALUE[usize::from(r)],
                BYTE_VALUE[usize::from(g)],
                BYTE_VALUE[usize::from(b)],
            ];
            pixel[0] = component_to_byte(source[0] * alpha + backdrop[0] * inverse);
            pixel[1] = component_to_byte(source[1] * alpha + backdrop[1] * inverse);
            pixel[2] = component_to_byte(source[2] * alpha + backdrop[2] * inverse);
            pixel[3] = 255;
        }
    }

    /// Paint one row's coverage over a canvas the mask covers completely, in
    /// normal mode at `alpha`. Fully opaque pixels take the direct write; a
    /// translucent full-coverage run converts each channel through a 256-entry
    /// table of the same arithmetic instead of per-pixel math, and anti-aliased
    /// edges go through the normal source-over blend.
    #[inline]
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn paint_coverage_normal(
        &mut self,
        y: u32,
        low_x: usize,
        coverage: &[f64],
        [r, g, b]: [u8; 3],
        source: [f64; 3],
        alpha: f64,
        subrows: f64,
        lut: &mut Option<NormalByteLut>,
    ) {
        self.uniform = None;
        let row_base = y as usize * self.width as usize * 4;
        let mut index = 0;
        while index < coverage.len() {
            let covered = coverage[index];
            if covered <= 0.0 {
                index += 1;
                continue;
            }
            let fraction = (covered / subrows).min(1.0);
            let pixel_alpha = alpha * fraction;
            let offset = row_base + (low_x + index) * 4;
            if pixel_alpha >= 1.0 {
                self.write_opaque_untouched(offset, [r, g, b]);
                index += 1;
                continue;
            }
            if fraction < 1.0 || pixel_alpha <= 0.0 {
                if pixel_alpha > 0.0 {
                    self.blend_normal_untouched(offset, [r, g, b], source, pixel_alpha);
                }
                index += 1;
                continue;
            }
            let start = index;
            index += 1;
            while index < coverage.len() && coverage[index] >= subrows {
                index += 1;
            }
            let count = index - start;
            let ready = lut
                .as_ref()
                .is_some_and(|table| table.matches(source, pixel_alpha));
            if ready || count >= 64 {
                let table = if ready {
                    lut.as_ref().expect("checked above")
                } else {
                    lut.insert(NormalByteLut::build(source, pixel_alpha))
                };
                let run_base = row_base + (low_x + start) * 4;
                let run = &mut self.pixels[run_base..run_base + count * 4];
                table.apply(run);
            } else {
                for slot in start..index {
                    let offset = row_base + (low_x + slot) * 4;
                    self.blend_normal_untouched(offset, [r, g, b], source, pixel_alpha);
                }
            }
        }
    }

    /// Blend a full-coverage run of pixels in row `y` with `rgb` at `alpha`
    /// and `mode` on this opaque, non-group canvas. The row is marked and the
    /// run checked to be inside it by the caller.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn blend_opaque_run(
        &mut self,
        y: u32,
        low_x: usize,
        count: usize,
        rgb: [u8; 3],
        alpha: f64,
        mode: BlendMode,
    ) {
        if count == 0 || alpha <= 0.0 {
            return;
        }
        self.uniform = None;
        let alpha = alpha.clamp(0.0, 1.0);
        let row_base = y as usize * self.width as usize * 4;
        let start = row_base + low_x * 4;
        blend_run::blend_run(&mut self.pixels[start..start + count * 4], rgb, alpha, mode);
    }

    /// Whether this canvas keeps alpha (a transparency group buffer).
    #[inline]
    pub(crate) fn is_group(&self) -> bool {
        self.group
    }

    /// Normal-mode source-over on an opaque canvas, for a pixel whose index is
    /// already in bounds and whose row was marked dirty.
    ///
    /// `source` holds the fill colour's components already divided by 255, so
    /// a fill that paints a whole glyph does not repeat those divisions per
    /// covered pixel. The arithmetic and its order are the same as
    /// [`Canvas::blend_rgb_untouched`], so the output bytes are identical.
    #[cfg_attr(not(target_arch = "wasm32"), inline(always))]
    #[cfg_attr(target_arch = "wasm32", inline)]
    pub(crate) fn blend_normal_untouched(
        &mut self,
        index: usize,
        [r, g, b]: [u8; 3],
        source: [f64; 3],
        alpha: f64,
    ) {
        if alpha <= 0.0 {
            return;
        }
        if self.uniform.is_some() {
            self.uniform = None;
        }
        let alpha = alpha.clamp(0.0, 1.0);
        if alpha >= 1.0 {
            self.pixels[index..index + 4].copy_from_slice(&[r, g, b, 255]);
            return;
        }
        let backdrop = [
            BYTE_VALUE[usize::from(self.pixels[index])],
            BYTE_VALUE[usize::from(self.pixels[index + 1])],
            BYTE_VALUE[usize::from(self.pixels[index + 2])],
        ];
        for channel in 0..3 {
            self.pixels[index + channel] =
                component_to_byte(source[channel] * alpha + backdrop[channel] * (1.0 - alpha));
        }
        self.pixels[index + 3] = 255;
    }
}

/// Blend one opaque, non-group pixel in place with `rgb` at `alpha` and `mode`.
///
/// This is the non-group branch of [`Canvas::blend_rgb_untouched`] with the
/// bounds, index and group work already done by a row-wise caller. The
/// arithmetic and operation order are the helper's own, so bytes are identical.
#[inline(always)]
pub(crate) fn blend_opaque_pixel(
    pixel: &mut [u8; 4],
    [r, g, b]: [u8; 3],
    alpha: f64,
    mode: BlendMode,
) {
    if alpha <= 0.0 {
        return;
    }
    let alpha = alpha.clamp(0.0, 1.0);
    if mode == BlendMode::Normal && alpha >= 1.0 {
        *pixel = [r, g, b, 255];
        return;
    }
    let backdrop = [
        BYTE_VALUE[usize::from(pixel[0])],
        BYTE_VALUE[usize::from(pixel[1])],
        BYTE_VALUE[usize::from(pixel[2])],
    ];
    let source = [
        BYTE_VALUE[usize::from(r)],
        BYTE_VALUE[usize::from(g)],
        BYTE_VALUE[usize::from(b)],
    ];
    if mode == BlendMode::Normal {
        let inverse = 1.0 - alpha;
        for channel in 0..3 {
            pixel[channel] =
                component_to_byte(source[channel] * alpha + backdrop[channel] * inverse);
        }
        pixel[3] = 255;
        return;
    }
    let blended = if matches!(
        mode,
        BlendMode::Hue | BlendMode::Saturation | BlendMode::Color | BlendMode::Luminosity
    ) {
        non_separable(mode, backdrop, source)
    } else {
        separable_rgb(mode, backdrop, source)
    };
    if alpha >= 1.0 {
        for channel in 0..3 {
            pixel[channel] = component_to_byte(blended[channel]);
        }
        pixel[3] = 255;
        return;
    }
    for channel in 0..3 {
        pixel[channel] =
            component_to_byte(blended[channel] * alpha + backdrop[channel] * (1.0 - alpha));
    }
    pixel[3] = 255;
}
