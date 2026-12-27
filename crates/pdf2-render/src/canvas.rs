//! The RGBA8 canvas and the clip mask that goes with it.

use std::rc::Rc;

/// Device-gray luminosity of a pixel as a rounded byte (11.5.3).
fn luminosity_byte(pixel: [u8; 4]) -> u8 {
    let luminance =
        0.3 * f64::from(pixel[0]) + 0.59 * f64::from(pixel[1]) + 0.11 * f64::from(pixel[2]);
    convert::round_byte(luminance)
}

mod blend;
pub(crate) mod convert;
mod dirty;
mod pool;
mod soft_mask;

pub(crate) use blend::{BYTE_VALUE, NormalByteLut, blend_opaque_pixel};
pub(crate) use convert::{bounded_dims, component_to_byte};

/// A colour with straight (non-premultiplied) components.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Color {
    /// Red, 0–1.
    pub r: f64,
    /// Green, 0–1.
    pub g: f64,
    /// Blue, 0–1.
    pub b: f64,
}

impl Color {
    /// Black.
    pub const BLACK: Self = Self::rgb(0.0, 0.0, 0.0);
    /// White.
    pub const WHITE: Self = Self::rgb(1.0, 1.0, 1.0);

    /// A colour from three components in 0–1.
    pub const fn rgb(r: f64, g: f64, b: f64) -> Self {
        Self { r, g, b }
    }

    /// A colour from three bytes.
    pub fn from_bytes(r: u8, g: u8, b: u8) -> Self {
        Self::rgb(
            f64::from(r) / 255.0,
            f64::from(g) / 255.0,
            f64::from(b) / 255.0,
        )
    }

    /// The colour as three bytes, clamped.
    pub fn to_bytes(self) -> [u8; 3] {
        [
            component_to_byte(self.r),
            component_to_byte(self.g),
            component_to_byte(self.b),
        ]
    }

    /// CMYK to RGB, the naive conversion PDF's `/DeviceCMYK` implies.
    pub fn from_cmyk(c: f64, m: f64, y: f64, k: f64) -> Self {
        let c = c.clamp(0.0, 1.0);
        let m = m.clamp(0.0, 1.0);
        let y = y.clamp(0.0, 1.0);
        let k = k.clamp(0.0, 1.0);
        Self::rgb(
            (1.0 - c) * (1.0 - k),
            (1.0 - m) * (1.0 - k),
            (1.0 - y) * (1.0 - k),
        )
    }
}

/// An RGBA8 raster.
#[derive(Debug, Clone)]
pub struct Canvas {
    width: u32,
    height: u32,
    pixels: Vec<u8>,
    /// The pixel value a blank canvas holds, as RGBA bytes.
    background: [u8; 4],
    /// A transparency group buffer keeps alpha instead of forcing pixels opaque.
    group: bool,
    /// Rows `dirty_first..dirty_past` may differ from the background; rows
    /// outside that range were never written.
    dirty_first: u32,
    dirty_past: u32,
    /// The colour every pixel currently holds, when known.
    uniform: Option<[u8; 4]>,
}

impl PartialEq for Canvas {
    fn eq(&self, other: &Self) -> bool {
        self.width == other.width
            && self.height == other.height
            && self.pixels == other.pixels
            && self.background == other.background
            && self.group == other.group
    }
}

impl Canvas {
    /// A canvas filled with `background`, bounded to 16384 px/side and 64 MiB.
    pub fn new(width: u32, height: u32, background: Color) -> Self {
        let [r, g, b] = background.to_bytes();
        let background = [r, g, b, 255];
        let (width, height, len) = bounded_dims(width, height);
        let pixels =
            pool::take(width, height, background).unwrap_or_else(|| pool::filled(len, background));
        Self {
            width,
            height,
            pixels,
            background,
            group: false,
            dirty_first: u32::MAX,
            dirty_past: 0,
            uniform: Some(background),
        }
    }

    /// A fully transparent canvas, the starting buffer of a group (11.6.6).
    pub fn transparent(width: u32, height: u32) -> Self {
        let (width, height, len) = bounded_dims(width, height);
        let pixels = pool::take(width, height, [0, 0, 0, 0]).unwrap_or_else(|| vec![0_u8; len]);
        Self {
            width,
            height,
            pixels,
            background: [0, 0, 0, 0],
            group: true,
            dirty_first: u32::MAX,
            dirty_past: 0,
            uniform: Some([0, 0, 0, 0]),
        }
    }

    /// Composite a finished transparency group onto this backdrop (11.6.6).
    ///
    /// Both rasters have the same shape, so each row is walked as two slices
    /// instead of indexing pixels through `blend_rgb_untouched`; the arithmetic
    /// per pixel is that helper's Normal path in the same order.
    pub fn composite_group(&mut self, group: &Canvas, group_alpha: f64) {
        if group.width != self.width || group.height != self.height {
            return;
        }
        let group_alpha = group_alpha.clamp(0.0, 1.0);
        if group_alpha <= 0.0 {
            return;
        }
        let is_group = self.group;
        let row_bytes = self.width as usize * 4;
        self.uniform = None;
        let rows = if group.background[3] == 0 {
            group.dirty_rows()
        } else {
            0..self.height
        };
        for y in rows {
            self.touch_row(y);
            let base = y as usize * row_bytes;
            let source_row = &group.pixels[base..base + row_bytes];
            let destination_row = &mut self.pixels[base..base + row_bytes];
            for (pixel, source) in destination_row
                .as_chunks_mut::<4>()
                .0
                .iter_mut()
                .zip(source_row.as_chunks::<4>().0)
            {
                let [r, g, b, a] = *source;
                if a == 0 {
                    continue;
                }
                let alpha = blend::BYTE_VALUE[usize::from(a)] * group_alpha;
                if alpha >= 1.0 {
                    *pixel = [r, g, b, 255];
                    continue;
                }
                let backdrop = [
                    blend::BYTE_VALUE[usize::from(pixel[0])],
                    blend::BYTE_VALUE[usize::from(pixel[1])],
                    blend::BYTE_VALUE[usize::from(pixel[2])],
                ];
                let source = [
                    blend::BYTE_VALUE[usize::from(r)],
                    blend::BYTE_VALUE[usize::from(g)],
                    blend::BYTE_VALUE[usize::from(b)],
                ];
                if !is_group {
                    let inverse = 1.0 - alpha;
                    for channel in 0..3 {
                        pixel[channel] = component_to_byte(
                            source[channel] * alpha + backdrop[channel] * inverse,
                        );
                    }
                    pixel[3] = 255;
                    continue;
                }
                let backdrop_alpha = blend::BYTE_VALUE[usize::from(pixel[3])];
                let blended = blend::weight_backdrop(source, source, backdrop_alpha);
                let out_alpha = alpha + backdrop_alpha * (1.0 - alpha);
                for channel in 0..3 {
                    let premultiplied = blended[channel] * alpha
                        + backdrop[channel] * backdrop_alpha * (1.0 - alpha);
                    pixel[channel] = component_to_byte(premultiplied / out_alpha.max(f64::EPSILON));
                }
                pixel[3] = component_to_byte(out_alpha);
            }
        }
    }

    /// Width in pixels.
    pub fn width(&self) -> u32 {
        self.width
    }

    /// Height in pixels.
    pub fn height(&self) -> u32 {
        self.height
    }

    /// The raw RGBA8 pixels, row-major from the top.
    pub fn pixels(&self) -> &[u8] {
        &self.pixels
    }

    /// The RGBA value at `(x, y)`, or `None` outside the canvas.
    pub fn pixel(&self, x: u32, y: u32) -> Option<[u8; 4]> {
        if x >= self.width || y >= self.height {
            return None;
        }
        let index = ((y as usize) * (self.width as usize) + (x as usize)) * 4;
        let slice = &self.pixels[index..index + 4];
        Some([slice[0], slice[1], slice[2], slice[3]])
    }

    /// Whether every pixel is the background colour (`drew-nothing` test).
    pub fn is_blank(&self) -> bool {
        if self.dirty_first >= self.dirty_past {
            return true;
        }
        let row_bytes = self.width as usize * 4;
        let first = self.dirty_first as usize;
        let past = self.dirty_past.min(self.height) as usize;
        let background = self.background;
        self.pixels[first * row_bytes..past * row_bytes]
            .as_chunks::<4>()
            .0
            .iter()
            .all(|pixel| *pixel == background)
    }

    /// Paint one pixel with `color` at `alpha`, source-over.
    pub fn blend(&mut self, x: u32, y: u32, color: Color, alpha: f64) {
        self.blend_with(x, y, color, alpha, BlendMode::Normal);
    }

    pub(crate) fn fill_mask_solid(
        &mut self,
        mask: &ClipMask,
        color: Color,
        alpha: f64,
        mode: BlendMode,
    ) {
        let [r, g, b] = color.to_bytes();
        let opaque = mode == BlendMode::Normal && alpha >= 1.0;
        if opaque && mask.full && mask.width == self.width && mask.height == self.height {
            let pixel = [r, g, b, 255];
            if self.uniform == Some(pixel) {
                return;
            }
            let len = self.pixels.len();
            if len >= 4 {
                self.pixels[..4].copy_from_slice(&pixel);
                let mut filled = 4;
                while filled < len {
                    let take = filled.min(len - filled);
                    self.pixels.copy_within(0..take, filled);
                    filled += take;
                }
            }
            self.uniform = Some(pixel);
            self.dirty_first = 0;
            self.dirty_past = self.height;
            return;
        }
        self.uniform = None;
        for y in 0..self.height {
            let row = mask.row(y);
            let mut base = y as usize * self.width as usize * 4;
            self.touch_row(y);
            for (x, &coverage) in row.iter().enumerate() {
                if coverage == 255 && opaque {
                    self.pixels[base] = r;
                    self.pixels[base + 1] = g;
                    self.pixels[base + 2] = b;
                    self.pixels[base + 3] = 255;
                } else if coverage != 0 {
                    let x = u32::try_from(x).unwrap_or(0);
                    let alpha = alpha * blend::BYTE_VALUE[usize::from(coverage)];
                    self.blend_rgb_untouched(x, y, [r, g, b], alpha, mode);
                }
                base += 4;
            }
        }
    }

    /// Paint one pixel through a blend mode (11.3.5).
    pub fn blend_with(&mut self, x: u32, y: u32, color: Color, alpha: f64, mode: BlendMode) {
        let [r, g, b] = color.to_bytes();
        self.blend_rgb_with(x, y, [r, g, b], alpha, mode);
    }
    /// Mark a row as possibly differing from the background.
    #[inline]
    pub(crate) fn touch_row(&mut self, y: u32) {
        if y < self.dirty_first {
            self.dirty_first = y;
        }
        let past = y + 1;
        if past > self.dirty_past {
            self.dirty_past = past;
        }
    }
    pub(crate) fn row_mut(&mut self, y: u32) -> &mut [u8] {
        self.uniform = None;
        let start = y as usize * self.width as usize * 4;
        &mut self.pixels[start..start + self.width as usize * 4]
    }
    /// Paint one opaque pixel on the normal blend path, skipping mode and alpha tests.
    /// The caller marks the row; pixels outside the canvas are ignored.
    pub(crate) fn write_rgb_untouched(&mut self, x: u32, y: u32, [r, g, b]: [u8; 3]) {
        if x < self.width && y < self.height {
            self.uniform = None;
            let index = ((y as usize) * (self.width as usize) + (x as usize)) * 4;
            self.pixels[index..index + 4].copy_from_slice(&[r, g, b, 255]);
        }
    }
    /// [`Canvas::blend_with`] for a source already in bytes, skipping `Color` round trips.
    pub(crate) fn blend_rgb_with(
        &mut self,
        x: u32,
        y: u32,
        rgb: [u8; 3],
        alpha: f64,
        mode: BlendMode,
    ) {
        if x < self.width && y < self.height && alpha > 0.0 {
            self.touch_row(y);
        }
        self.blend_rgb_untouched(x, y, rgb, alpha, mode);
    }
    /// [`Canvas::blend_rgb_with`] for a caller that already marked the row.
    pub(crate) fn blend_rgb_untouched(
        &mut self,
        x: u32,
        y: u32,
        [r, g, b]: [u8; 3],
        alpha: f64,
        mode: BlendMode,
    ) {
        if x >= self.width || y >= self.height || alpha <= 0.0 {
            return;
        }
        self.uniform = None;
        let alpha = alpha.clamp(0.0, 1.0);
        let index = ((y as usize) * (self.width as usize) + (x as usize)) * 4;
        if mode == BlendMode::Normal && alpha >= 1.0 {
            self.pixels[index] = r;
            self.pixels[index + 1] = g;
            self.pixels[index + 2] = b;
            self.pixels[index + 3] = 255;
            return;
        }
        if mode == BlendMode::Normal && !self.group {
            let inverse = 1.0 - alpha;
            let backdrop = [
                blend::BYTE_VALUE[usize::from(self.pixels[index])],
                blend::BYTE_VALUE[usize::from(self.pixels[index + 1])],
                blend::BYTE_VALUE[usize::from(self.pixels[index + 2])],
            ];
            let source = [
                blend::BYTE_VALUE[usize::from(r)],
                blend::BYTE_VALUE[usize::from(g)],
                blend::BYTE_VALUE[usize::from(b)],
            ];
            let out = [
                component_to_byte(source[0] * alpha + backdrop[0] * inverse),
                component_to_byte(source[1] * alpha + backdrop[1] * inverse),
                component_to_byte(source[2] * alpha + backdrop[2] * inverse),
            ];
            self.pixels[index..index + 4].copy_from_slice(&[out[0], out[1], out[2], 255]);
            return;
        }
        let backdrop = [
            blend::BYTE_VALUE[usize::from(self.pixels[index])],
            blend::BYTE_VALUE[usize::from(self.pixels[index + 1])],
            blend::BYTE_VALUE[usize::from(self.pixels[index + 2])],
        ];
        let source = [
            blend::BYTE_VALUE[usize::from(r)],
            blend::BYTE_VALUE[usize::from(g)],
            blend::BYTE_VALUE[usize::from(b)],
        ];
        let combined = if mode == BlendMode::Normal {
            source
        } else if mode.is_non_separable() {
            blend::non_separable(mode, backdrop, source)
        } else {
            blend::separable_rgb(mode, backdrop, source)
        };
        let backdrop_alpha = if self.group {
            blend::BYTE_VALUE[usize::from(self.pixels[index + 3])]
        } else {
            1.0
        };
        let blended = blend::weight_backdrop(source, combined, backdrop_alpha);
        let mut out = [0_u8; 4];
        if alpha >= 1.0 {
            for (slot, blended) in out.iter_mut().zip(blended) {
                *slot = component_to_byte(blended);
            }
            out[3] = 255;
            self.pixels[index..index + 4].copy_from_slice(&out);
            return;
        }
        if self.group {
            let out_alpha = alpha + backdrop_alpha * (1.0 - alpha);
            for (slot, (backdrop, blended)) in out.iter_mut().zip(backdrop.iter().zip(blended)) {
                let premultiplied = blended * alpha + backdrop * backdrop_alpha * (1.0 - alpha);
                *slot = component_to_byte(premultiplied / out_alpha.max(f64::EPSILON));
            }
            out[3] = component_to_byte(out_alpha);
        } else {
            for (slot, (backdrop, blended)) in out.iter_mut().zip(backdrop.iter().zip(blended)) {
                *slot = component_to_byte(blended * alpha + backdrop * (1.0 - alpha));
            }
            out[3] = 255;
        }
        self.pixels[index..index + 4].copy_from_slice(&out);
    }
}

/// A `/BM` blend mode (11.3.5, Table 136) following CSS compositing formulae.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BlendMode {
    /// `/Normal`: source over destination.
    #[default]
    Normal,
    /// `/Multiply`.
    Multiply,
    /// `/Screen`.
    Screen,
    /// `/Overlay`.
    Overlay,
    /// `/Darken`.
    Darken,
    /// `/Lighten`.
    Lighten,
    /// `/ColorDodge`.
    ColorDodge,
    /// `/ColorBurn`.
    ColorBurn,
    /// `/HardLight`.
    HardLight,
    /// `/SoftLight`.
    SoftLight,
    /// `/Difference`.
    Difference,
    /// `/Exclusion`.
    Exclusion,
    /// `/Hue`.
    Hue,
    /// `/Saturation`.
    Saturation,
    /// `/Color`.
    Color,
    /// `/Luminosity`.
    Luminosity,
}

impl BlendMode {
    /// The mode a `/BM` name stands for, when it is one of the sixteen.
    pub fn from_name(name: &[u8]) -> Option<Self> {
        Some(match name {
            b"Normal" | b"Compatible" => Self::Normal,
            b"Multiply" => Self::Multiply,
            b"Screen" => Self::Screen,
            b"Overlay" => Self::Overlay,
            b"Darken" => Self::Darken,
            b"Lighten" => Self::Lighten,
            b"ColorDodge" => Self::ColorDodge,
            b"ColorBurn" => Self::ColorBurn,
            b"HardLight" => Self::HardLight,
            b"SoftLight" => Self::SoftLight,
            b"Difference" => Self::Difference,
            b"Exclusion" => Self::Exclusion,
            b"Hue" => Self::Hue,
            b"Saturation" => Self::Saturation,
            b"Color" => Self::Color,
            b"Luminosity" => Self::Luminosity,
            _ => return None,
        })
    }

    /// Whether the mode is one of the four that work on the triplet as a whole.
    fn is_non_separable(self) -> bool {
        matches!(
            self,
            Self::Hue | Self::Saturation | Self::Color | Self::Luminosity
        )
    }
}

/// CSS luminance, the weight the non-separable modes use.
#[inline(always)]
fn luminance(colour: [f64; 3]) -> f64 {
    0.3 * colour[0] + 0.59 * colour[1] + 0.11 * colour[2]
}

#[inline(always)]
fn clip_colour(colour: [f64; 3]) -> [f64; 3] {
    let l = luminance(colour);
    let low = colour.iter().copied().fold(f64::MAX, f64::min);
    let high = colour.iter().copied().fold(f64::MIN, f64::max);
    if low < 0.0 {
        let scale = l / (l - low);
        colour.map(|value| l + (value - l) * scale)
    } else if high > 1.0 {
        let scale = (1.0 - l) / (high - l);
        colour.map(|value| l + (value - l) * scale)
    } else {
        colour
    }
}

#[inline(always)]
fn set_luminance(colour: [f64; 3], l: f64) -> [f64; 3] {
    let delta = l - luminance(colour);
    clip_colour(colour.map(|value| value + delta))
}

#[inline(always)]
fn saturation(colour: [f64; 3]) -> f64 {
    let low = colour.iter().copied().fold(f64::MAX, f64::min);
    let high = colour.iter().copied().fold(f64::MIN, f64::max);
    high - low
}

#[inline(always)]
fn set_saturation(colour: [f64; 3], s: f64) -> [f64; 3] {
    let (mut min, mut max) = (0, 0);
    for index in 1..3 {
        if colour[index] < colour[min] {
            min = index;
        }
        if colour[index] > colour[max] {
            max = index;
        }
    }
    let mut result = [0.0; 3];
    if colour[max] > colour[min] {
        let mid = 3 - min - max;
        result[mid] = (colour[mid] - colour[min]) * s / (colour[max] - colour[min]);
        result[max] = s;
    }
    result
}

/// A per-pixel inclusion mask produced by clipping, one coverage byte per pixel.
#[derive(Debug, Clone)]
pub struct ClipMask {
    width: u32,
    height: u32,
    /// Coverage per pixel, 0 (outside) to 255, shared copy-on-write across `q`/`Q`.
    coverage: Rc<Vec<u8>>,
    /// Whether `coverage` is known to hold only `255` bytes, so a solid fill can
    /// write the whole canvas without reading the mask.
    full: bool,
}

impl PartialEq for ClipMask {
    fn eq(&self, other: &Self) -> bool {
        self.width == other.width && self.height == other.height && self.coverage == other.coverage
    }
}

impl ClipMask {
    /// A mask that contains every pixel of a `width × height` canvas, bounded
    /// to the same 16384 px/side and 64 MiB limits as [`Canvas::new`].
    pub fn all(width: u32, height: u32) -> Self {
        let (width, height, _) = convert::bounded_dims(width, height);
        Self {
            width,
            height,
            coverage: crate::clip_cache::full(width, height),
            full: true,
        }
    }

    /// An empty mask: no pixel is inside. Dimensions are bounded like
    /// [`ClipMask::all`].
    pub fn none(width: u32, height: u32) -> Self {
        let (width, height, len) = convert::bounded_dims(width, height);
        Self {
            width,
            height,
            coverage: Rc::new(vec![0; len]),
            full: false,
        }
    }

    /// Whether `(x, y)` is inside the mask.
    pub fn contains(&self, x: u32, y: u32) -> bool {
        if x >= self.width || y >= self.height {
            return false;
        }
        self.coverage[(y as usize) * (self.width as usize) + (x as usize)] > 0
    }

    /// How much of `(x, y)` is inside, 0.0 to 1.0.
    pub fn alpha(&self, x: u32, y: u32) -> f64 {
        if x >= self.width || y >= self.height {
            return 0.0;
        }
        blend::BYTE_VALUE
            [usize::from(self.coverage[(y as usize) * (self.width as usize) + (x as usize)])]
    }

    pub(crate) fn covers_all(&self, width: u32, height: u32) -> bool {
        self.full && self.width == width && self.height == height
    }
    /// The coverage bytes of one row, or an empty slice outside the mask.
    pub(crate) fn row(&self, y: u32) -> &[u8] {
        if y >= self.height {
            return &[];
        }
        let start = (y as usize) * (self.width as usize);
        &self.coverage[start..start + self.width as usize]
    }

    /// Zero the coverage of rows `first..past` (clamped to the mask).
    pub(crate) fn clear_rows(&mut self, first: u32, past: u32) {
        if first >= past || first >= self.height {
            return;
        }
        let past = past.min(self.height);
        let row_width = self.width as usize;
        let start = (first as usize) * row_width;
        let end = (past as usize) * row_width;
        self.coverage_mut()[start..end].fill(0);
    }

    /// The coverage bytes, for a caller that fills them row by row (clipping).
    pub(crate) fn coverage_mut(&mut self) -> &mut [u8] {
        self.full = false;
        Rc::make_mut(&mut self.coverage).as_mut_slice()
    }

    /// Replace the coverage with a fresh zeroed buffer and return it.
    pub(crate) fn reset_coverage(&mut self) -> &mut [u8] {
        self.full = false;
        let len = self.coverage.len();
        self.coverage = Rc::new(vec![0; len]);
        Rc::get_mut(&mut self.coverage).map_or(&mut [], Vec::as_mut_slice)
    }

    /// Intersect this mask with a new coverage mask of the same size.
    pub fn intersect(&mut self, other: &Self) {
        if other.width != self.width || other.height != self.height {
            return;
        }
        self.full = false;
        let coverage = Rc::make_mut(&mut self.coverage);
        for (coverage, other) in coverage.iter_mut().zip(other.coverage.iter()) {
            let product = u16::from(*coverage) * u16::from(*other) / 255;
            *coverage = u8::try_from(product).unwrap_or(u8::MAX);
        }
    }

    /// Set one pixel.
    pub fn set(&mut self, x: u32, y: u32, inside: bool) {
        if x < self.width && y < self.height {
            self.full = false;
            let value = if inside { 255 } else { 0 };
            Rc::make_mut(&mut self.coverage)[(y as usize) * (self.width as usize) + (x as usize)] =
                value;
        }
    }

    /// How many pixels are inside, for tests.
    pub fn count(&self) -> usize {
        self.coverage
            .iter()
            .filter(|coverage| **coverage > 0)
            .count()
    }
}

#[cfg(test)]
mod tests;
