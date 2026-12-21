//! Fast pixel-blend paths for the canvas.

use super::Canvas;

/// `byte / 255.0` for every coverage byte, computed once. Floating-point
/// division cannot be strength-reduced to a multiply without changing the last
/// bit, so the table replaces three divisions per antialiased glyph pixel.
#[allow(clippy::cast_precision_loss)]
pub(super) const BYTE_VALUE: [f64; 256] = {
    let mut table = [0.0; 256];
    let mut index = 0;
    while index < 256 {
        table[index] = index as f64 / 255.0;
        index += 1;
    }
    table
};

impl Canvas {
    /// Mutable row bytes for an opaque full-coverage writer that has already
    /// marked the row dirty and checked bounds.
    pub(crate) fn row_bytes_mut(&mut self, y: u32) -> &mut [u8] {
        let stride = self.width as usize * 4;
        &mut self.pixels[y as usize * stride..][..stride]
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
    #[inline]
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
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let value = ((source[channel] * alpha + backdrop[channel] * (1.0 - alpha))
                .clamp(0.0, 1.0)
                * 255.0)
                .round() as u8;
            self.pixels[index + channel] = value;
        }
        self.pixels[index + 3] = 255;
    }
}
