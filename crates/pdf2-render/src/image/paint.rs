//! Image painting: sampling a decoded image across the destination canvas.

use super::Image;
use crate::canvas::{BlendMode, Canvas, ClipMask};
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
            && !interpolate
            && self.alpha.is_none()
            && self.masked.is_none()
            && self.width > 0
            && self.height > 0
            && mode == BlendMode::Normal
            && alpha >= 1.0
            && mask.covers_all(canvas.width(), canvas.height())
        {
            self.paint_axis_aligned(canvas, inverse, min_x, max_x, min_y, max_y);
            return;
        }
        for y in min_y as u32..max_y as u32 {
            canvas.touch_row(y);
            for x in min_x as u32..max_x as u32 {
                let coverage = mask.alpha(x, y);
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
                        f64::from(alpha[(sy * self.width + sx) as usize]) / 255.0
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
