//! Image painting: sampling a decoded image across the destination canvas.

use super::Image;
use crate::canvas::{BYTE_VALUE, BlendMode, Canvas, ClipMask, component_to_byte};
use crate::geom::{Matrix, Point};

impl Image {
    /// [`Image::paint`], with the sampling rule overridden: `Some(true)` blends
    /// however `/Interpolate` reads, `None` keeps what the stream said.
    ///
    /// The cache uses this because its grid is capped rather than matched to the
    /// device box: painting a 2 048-pixel grid into 700 pixels by nearest sample
    /// throws away every other pixel of a scan and aliases it, where blending
    /// the neighbourhood is what the box-filtered decode used to do.
    pub(crate) fn paint_with(
        &self,
        canvas: &mut Canvas,
        mask: &ClipMask,
        ctm: Matrix,
        alpha: f64,
        mode: BlendMode,
        interpolate: Option<bool>,
    ) {
        let interpolate = interpolate.unwrap_or(self.interpolate);
        let Some(inverse) = ctm.invert() else {
            return;
        };
        let corners = [
            ctm.apply(Point::new(0.0, 0.0)),
            ctm.apply(Point::new(1.0, 0.0)),
            ctm.apply(Point::new(0.0, 1.0)),
            ctm.apply(Point::new(1.0, 1.0)),
        ];
        let min_x = corners
            .iter()
            .fold(f64::INFINITY, |min, point| min.min(point.x))
            .floor()
            .max(0.0);
        let max_x = corners
            .iter()
            .fold(f64::NEG_INFINITY, |max, point| max.max(point.x))
            .ceil()
            .min(f64::from(canvas.width()));
        let min_y = corners
            .iter()
            .fold(f64::INFINITY, |min, point| min.min(point.y))
            .floor()
            .max(0.0);
        let max_y = corners
            .iter()
            .fold(f64::NEG_INFINITY, |max, point| max.max(point.y))
            .ceil()
            .min(f64::from(canvas.height()));
        if inverse.b == 0.0
            && inverse.c == 0.0
            && self.alpha.is_none()
            && self.masked.is_none()
            && self.width > 0
            && self.height > 0
            && mode == BlendMode::Normal
            && alpha >= 1.0
            && mask.covers_all(canvas.width(), canvas.height())
        {
            if interpolate {
                self.paint_axis_aligned_interpolated(canvas, inverse, min_x, max_x, min_y, max_y);
            } else {
                self.paint_axis_aligned(canvas, inverse, min_x, max_x, min_y, max_y);
            }
            return;
        }
        if inverse.b == 0.0 && inverse.c == 0.0 && !interpolate && self.width > 0 && self.height > 0
        {
            self.paint_axis_aligned_nearest(
                canvas, mask, inverse, alpha, mode, min_x, max_x, min_y, max_y,
            );
            return;
        }
        let full_mask = mask.covers_all(canvas.width(), canvas.height());
        for y in min_y as u32..max_y as u32 {
            canvas.touch_row(y);
            for x in min_x as u32..max_x as u32 {
                let coverage = if full_mask { 1.0 } else { mask.alpha(x, y) };
                if coverage <= 0.0 {
                    continue;
                }
                let device = Point::new(f64::from(x) + 0.5, f64::from(y) + 0.5);
                let user = inverse.apply(device);
                if !(0.0..=1.0).contains(&user.x) || !(0.0..=1.0).contains(&user.y) {
                    continue;
                }
                // Image space has its origin at the bottom-left, but the first
                // sample row is the top one.
                let v = 1.0 - user.y;
                if self.is_masked(user.x, v) {
                    // "Samples in the image that fall within this range shall not
                    // be painted, allowing the existing background to show
                    // through" (8.9.6.4): skipped, not blended.
                    continue;
                }
                // An `/SMask` scales how much of the sample paints (8.9.5.3):
                // its luminosity is the sample's alpha, so a fully transparent
                // mask sample leaves the backdrop untouched.
                let mask_alpha = match &self.alpha {
                    Some(alpha) => {
                        let u = user.x.clamp(0.0, 1.0);
                        let vv = v.clamp(0.0, 1.0);
                        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                        let sx = (u * f64::from(self.width)) as u32;
                        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                        let sy = (vv * f64::from(self.height)) as u32;
                        let sx = sx.min(self.width - 1);
                        let sy = sy.min(self.height - 1);
                        BYTE_VALUE[usize::from(alpha[(sy * self.width + sx) as usize])]
                    }
                    None => 1.0,
                };
                let coverage = coverage * mask_alpha;
                if coverage <= 0.0 {
                    continue;
                }
                if interpolate {
                    let colour = self.sample_with(user.x, v, true);
                    canvas.blend_rgb_untouched(x, y, colour.to_bytes(), alpha * coverage, mode);
                } else {
                    let sample = self.nearest_rgb(user.x, v);
                    canvas.blend_rgb_untouched(x, y, sample, alpha * coverage, mode);
                }
            }
        }
    }

    /// Paint an axis-aligned, opaque, nearest-sampled image without the
    /// per-pixel inverse transform, mask lookup or blend checks.
    ///
    /// With `b` and `c` zero the source column depends only on `x` and the
    /// source row only on `y`, so both are sampled once outside the pixel loop
    /// and the destination rows are written straight through. The guards in
    /// [`Image::paint_with`] make every covered pixel write `[r, g, b, 255]`,
    /// exactly what the general path's normal opaque blend does.
    fn paint_axis_aligned(
        &self,
        canvas: &mut Canvas,
        inverse: Matrix,
        min_x: f64,
        max_x: f64,
        min_y: f64,
        max_y: f64,
    ) {
        let columns: Vec<u32> = (min_x as u32..max_x as u32)
            .map(|x| {
                let u = inverse.a * (f64::from(x) + 0.5) + inverse.e;
                if (0.0..=1.0).contains(&u) {
                    nearest_index(u, self.width)
                } else {
                    u32::MAX
                }
            })
            .collect();
        let rows: Vec<u32> = (min_y as u32..max_y as u32)
            .map(|y| {
                let user_y = inverse.d * (f64::from(y) + 0.5) + inverse.f;
                if (0.0..=1.0).contains(&user_y) {
                    nearest_index(1.0 - user_y, self.height)
                } else {
                    u32::MAX
                }
            })
            .collect();
        let width = self.width as usize;
        for (y, &row_index) in (min_y as u32..max_y as u32).zip(&rows) {
            canvas.touch_row(y);
            if row_index == u32::MAX || columns.is_empty() {
                continue;
            }
            let source = row_index as usize * width;
            let start = min_x as u32 as usize * 4;
            let end = start + columns.len() * 4;
            let row = canvas.row_mut(y);
            let destination = row[start..end].as_chunks_mut::<4>().0;
            for (pixel, &column) in destination.iter_mut().zip(&columns) {
                if column == u32::MAX {
                    continue;
                }
                let [r, g, b] = self.pixels[source + column as usize];
                *pixel = [r, g, b, 255];
            }
        }
    }

    /// Paint an axis-aligned, nearest-sampled image with any opacity, blend
    /// mode, clip mask or `/SMask`, without the per-pixel inverse transform,
    /// clamping and source index calculations.
    ///
    /// The guards in [`Image::paint_with`] make `b` and `c` zero, so the
    /// sampled column depends only on `x` and the row only on `y`. The sample
    /// indices, colour-key and `/SMask` indices, coverage arithmetic and blend
    /// call match the general path exactly.
    #[allow(clippy::too_many_arguments)]
    fn paint_axis_aligned_nearest(
        &self,
        canvas: &mut Canvas,
        mask: &ClipMask,
        inverse: Matrix,
        alpha: f64,
        mode: BlendMode,
        min_x: f64,
        max_x: f64,
        min_y: f64,
        max_y: f64,
    ) {
        let width = self.width as usize;
        let sample_width = f64::from(self.width);
        let sample_height = f64::from(self.height);
        let alpha_mask = self.alpha.as_deref();
        let masked = self.masked.as_deref();
        let columns: Vec<Option<(usize, usize)>> = (min_x as u32..max_x as u32)
            .map(|x| {
                let user_x = inverse.a * (f64::from(x) + 0.5) + inverse.e;
                if !(0.0..=1.0).contains(&user_x) {
                    return None;
                }
                let sample = (user_x.clamp(0.0, 1.0) * sample_width - 0.5)
                    .max(0.0)
                    .round() as u32;
                let sample = sample.min(self.width - 1) as usize;
                let u = user_x.clamp(0.0, 1.0);
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let mask_x = ((u * sample_width) as u32).min(self.width - 1) as usize;
                Some((sample, mask_x))
            })
            .collect();
        let full_mask = mask.covers_all(canvas.width(), canvas.height());
        // An opaque normal SMask image over a full canvas clip is the common
        // scanned-page case: write each row directly instead of calling the
        // per-pixel blend helper with its bounds, mode and group checks. The
        // arithmetic is the helper's own Normal path.
        if full_mask
            && mode == BlendMode::Normal
            && !canvas.is_group()
            && let Some(alpha_mask) = alpha_mask
        {
            let x0 = min_x as u32;
            let x1 = max_x as u32;
            if x0 >= x1 {
                return;
            }
            let x0 = x0 as usize * 4;
            let x1 = x1 as usize * 4;
            for y in min_y as u32..max_y as u32 {
                canvas.touch_row(y);
                let user_y = inverse.d * (f64::from(y) + 0.5) + inverse.f;
                if !(0.0..=1.0).contains(&user_y) {
                    continue;
                }
                let v = 1.0 - user_y;
                let sample_y = (v.clamp(0.0, 1.0) * sample_height - 0.5).max(0.0).round() as u32;
                let row = sample_y.min(self.height - 1) as usize * width;
                let vv = v.clamp(0.0, 1.0);
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let mask_y = ((vv * sample_height) as u32).min(self.height - 1) as usize;
                let mask_row = mask_y * width;
                let destination = canvas.row_mut(y);
                let pixels = destination[x0..x1].as_chunks_mut::<4>().0;
                for (pixel, &column) in pixels.iter_mut().zip(&columns) {
                    let Some((sample_x, mask_x)) = column else {
                        continue;
                    };
                    if masked.is_some_and(|m| m.get(mask_row + mask_x).copied().unwrap_or(false)) {
                        continue;
                    }
                    let coverage = (alpha * BYTE_VALUE[usize::from(alpha_mask[mask_row + mask_x])])
                        .clamp(0.0, 1.0);
                    if coverage <= 0.0 {
                        continue;
                    }
                    let [r, g, b] = self.pixels[row + sample_x];
                    if coverage >= 1.0 {
                        *pixel = [r, g, b, 255];
                    } else {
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
                        for channel in 0..3 {
                            pixel[channel] = component_to_byte(
                                source[channel] * coverage + backdrop[channel] * (1.0 - coverage),
                            );
                        }
                        pixel[3] = 255;
                    }
                }
            }
            return;
        }
        // The same row-wise path for every other blend mode or full-mask
        // image without an SMask: the destination row is borrowed once and the
        // per-pixel blend writes straight into its chunks, with the helper's
        // own non-group arithmetic and operation order.
        if full_mask && !canvas.is_group() {
            let x0 = min_x as u32;
            let x1 = max_x as u32;
            if x0 >= x1 {
                return;
            }
            let x0 = x0 as usize * 4;
            let x1 = x1 as usize * 4;
            for y in min_y as u32..max_y as u32 {
                canvas.touch_row(y);
                let user_y = inverse.d * (f64::from(y) + 0.5) + inverse.f;
                if !(0.0..=1.0).contains(&user_y) {
                    continue;
                }
                let v = 1.0 - user_y;
                let sample_y = (v.clamp(0.0, 1.0) * sample_height - 0.5).max(0.0).round() as u32;
                let row = sample_y.min(self.height - 1) as usize * width;
                let vv = v.clamp(0.0, 1.0);
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let mask_y = ((vv * sample_height) as u32).min(self.height - 1) as usize;
                let mask_row = mask_y * width;
                let destination = canvas.row_mut(y);
                let pixels = destination[x0..x1].as_chunks_mut::<4>().0;
                for (pixel, &column) in pixels.iter_mut().zip(&columns) {
                    let Some((sample_x, mask_x)) = column else {
                        continue;
                    };
                    if masked.is_some_and(|m| m.get(mask_row + mask_x).copied().unwrap_or(false)) {
                        continue;
                    }
                    let coverage = match alpha_mask {
                        Some(alpha_mask) => {
                            alpha * BYTE_VALUE[usize::from(alpha_mask[mask_row + mask_x])]
                        }
                        None => alpha,
                    };
                    if coverage <= 0.0 {
                        continue;
                    }
                    let sample = self.pixels[row + sample_x];
                    crate::canvas::blend_opaque_pixel(pixel, sample, coverage, mode);
                }
            }
            return;
        }
        for y in min_y as u32..max_y as u32 {
            canvas.touch_row(y);
            let user_y = inverse.d * (f64::from(y) + 0.5) + inverse.f;
            if !(0.0..=1.0).contains(&user_y) {
                continue;
            }
            let v = 1.0 - user_y;
            let sample_y = (v.clamp(0.0, 1.0) * sample_height - 0.5).max(0.0).round() as u32;
            let row = sample_y.min(self.height - 1) as usize * width;
            let vv = v.clamp(0.0, 1.0);
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let mask_y = ((vv * sample_height) as u32).min(self.height - 1) as usize;
            let mask_row = mask_y * width;
            for (x, &column) in (min_x as u32..max_x as u32).zip(&columns) {
                let coverage = if full_mask { 1.0 } else { mask.alpha(x, y) };
                if coverage <= 0.0 {
                    continue;
                }
                let Some((sample_x, mask_x)) = column else {
                    continue;
                };
                if masked.is_some_and(|m| m.get(mask_row + mask_x).copied().unwrap_or(false)) {
                    continue;
                }
                let mask_alpha = match alpha_mask {
                    Some(alpha_mask) => BYTE_VALUE[usize::from(alpha_mask[mask_row + mask_x])],
                    None => 1.0,
                };
                let coverage = coverage * mask_alpha;
                if coverage <= 0.0 {
                    continue;
                }
                let sample = self.pixels[row + sample_x];
                canvas.blend_rgb_untouched(x, y, sample, alpha * coverage, mode);
            }
        }
    }

    /// Paint an axis-aligned, opaque, bilinear-sampled image without the
    /// per-pixel inverse transform, mask lookup or blend checks.
    ///
    /// With `b` and `c` zero each device column samples the same source
    /// columns and each device row the same source rows, so both axis samples
    /// (indices and weights) are prepared once. The per-pixel arithmetic is
    /// the same as [`Image::sample_with`] and [`Color::to_bytes`] at
    /// [`BlendMode::Normal`] with full alpha; the guards in [`Image::paint_with`]
    /// make every covered pixel write one opaque pixel.
    fn paint_axis_aligned_interpolated(
        &self,
        canvas: &mut Canvas,
        inverse: Matrix,
        min_x: f64,
        max_x: f64,
        min_y: f64,
        max_y: f64,
    ) {
        let axes = |value: f64, size: u32| -> (u32, u32, f64, f64) {
            let scaled = (value.clamp(0.0, 1.0) * f64::from(size) - 0.5).max(0.0);
            let low = scaled.floor() as u32;
            let high = (low + 1).min(size - 1);
            let fraction = scaled - f64::from(low);
            (low, high, 1.0 - fraction, fraction)
        };
        let columns: Vec<(u32, u32, f64, f64)> = (min_x as u32..max_x as u32)
            .map(|x| {
                let u = inverse.a * (f64::from(x) + 0.5) + inverse.e;
                if (0.0..=1.0).contains(&u) {
                    axes(u, self.width)
                } else {
                    (u32::MAX, u32::MAX, 0.0, 0.0)
                }
            })
            .collect();
        let rows: Vec<(u32, u32, f64, f64)> = (min_y as u32..max_y as u32)
            .map(|y| {
                let user_y = inverse.d * (f64::from(y) + 0.5) + inverse.f;
                if (0.0..=1.0).contains(&user_y) {
                    axes(1.0 - user_y, self.height)
                } else {
                    (u32::MAX, u32::MAX, 0.0, 0.0)
                }
            })
            .collect();
        let width = self.width as usize;
        for (y, &(y0, y1, wy0, wy1)) in (min_y as u32..max_y as u32).zip(&rows) {
            canvas.touch_row(y);
            if y0 == u32::MAX || columns.is_empty() {
                continue;
            }
            let row0 = y0 as usize * width;
            let row1 = y1 as usize * width;
            let start = min_x as u32 as usize * 4;
            let end = start + columns.len() * 4;
            let row = canvas.row_mut(y);
            let destination = row[start..end].as_chunks_mut::<4>().0;
            for (pixel, &(x0, x1, wx0, wx1)) in destination.iter_mut().zip(&columns) {
                if x0 == u32::MAX {
                    continue;
                }
                let c00 = self.pixels[row0 + x0 as usize];
                let c10 = self.pixels[row0 + x1 as usize];
                let c01 = self.pixels[row1 + x0 as usize];
                let c11 = self.pixels[row1 + x1 as usize];
                let mut out = [0_u8; 3];
                for channel in 0..3 {
                    // `BYTE_VALUE[b]` is `f64::from(b) / 255.0`, computed once;
                    // the products and sums are unchanged, so the bytes match.
                    let top = BYTE_VALUE[usize::from(c00[channel])] * wx0
                        + BYTE_VALUE[usize::from(c10[channel])] * wx1;
                    let bottom = BYTE_VALUE[usize::from(c01[channel])] * wx0
                        + BYTE_VALUE[usize::from(c11[channel])] * wx1;
                    out[channel] = component_to_byte(top * wy0 + bottom * wy1);
                }
                *pixel = [out[0], out[1], out[2], 255];
            }
        }
    }
}

/// The source sample `value` (0–1 along one axis) selects, matching
/// [`Image::nearest_rgb`].
fn nearest_index(value: f64, size: u32) -> u32 {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let index = (value.clamp(0.0, 1.0) * f64::from(size) - 0.5)
        .max(0.0)
        .round() as u32;
    index.min(size - 1)
}
