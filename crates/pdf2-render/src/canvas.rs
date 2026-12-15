//! The RGBA8 canvas and the clip mask that goes with it.

use std::rc::Rc;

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

    /// CMYK to RGB, the naive conversion PDF's `/DeviceCMYK` implies without a
    /// colour space.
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

fn component_to_byte(value: f64) -> u8 {
    let scaled = (value.clamp(0.0, 1.0) * 255.0).round();
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let byte = scaled as u8;
    byte
}

/// An RGBA8 raster.
#[derive(Debug, Clone, PartialEq)]
pub struct Canvas {
    width: u32,
    height: u32,
    pixels: Vec<u8>,
    /// The pixel value a blank canvas holds, as RGBA bytes.
    background: [u8; 4],
    /// Whether this canvas is a transparency group's buffer (11.6.6). A group
    /// canvas accumulates each paint's alpha into the pixel instead of forcing
    /// the pixel opaque, so the group's own transparency survives to be
    /// composited onto the backdrop by [`Canvas::composite_group`]. A page canvas
    /// is never a group, so its compositing is unchanged.
    group: bool,
}

impl Canvas {
    /// A canvas filled with `background`.
    pub fn new(width: u32, height: u32, background: Color) -> Self {
        let [r, g, b] = background.to_bytes();
        let background = [r, g, b, 255];
        let mut pixels = vec![0_u8; (width as usize) * (height as usize) * 4];
        for pixel in pixels.as_chunks_mut::<4>().0 {
            *pixel = background;
        }
        Self {
            width,
            height,
            pixels,
            background,
            group: false,
        }
    }

    /// A fully transparent canvas: every pixel's alpha is zero, so it is the
    /// starting buffer of a transparency group, where nothing has been painted
    /// yet and compositing it onto a backdrop shows nothing (11.6.6).
    pub fn transparent(width: u32, height: u32) -> Self {
        let pixels = vec![0_u8; (width as usize) * (height as usize) * 4];
        Self {
            width,
            height,
            pixels,
            background: [0, 0, 0, 0],
            group: true,
        }
    }

    /// Pour a finished transparency group onto this backdrop (11.6.6): each pixel
    /// whose group alpha is non-zero is composited source-over, so the group's
    /// colour shows where it painted and the backdrop shows through where it did
    /// not. `group_alpha` scales every pixel's coverage by the group's `/ca`.
    pub fn composite_group(&mut self, group: &Canvas, group_alpha: f64) {
        if group.width != self.width || group.height != self.height {
            return;
        }
        let group_alpha = group_alpha.clamp(0.0, 1.0);
        if group_alpha <= 0.0 {
            return;
        }
        for y in 0..self.height {
            for x in 0..self.width {
                let Some([r, g, b, a]) = group.pixel(x, y) else {
                    continue;
                };
                if a == 0 {
                    continue;
                }
                let alpha = f64::from(a) / 255.0 * group_alpha;
                self.blend(
                    x,
                    y,
                    Color::rgb(
                        f64::from(r) / 255.0,
                        f64::from(g) / 255.0,
                        f64::from(b) / 255.0,
                    ),
                    alpha,
                );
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

    /// Whether every pixel is the background colour.
    ///
    /// Used to tell "this page is empty" from "this page is drawn": a page that
    /// ran painting operators and left the canvas uniform is reported as
    /// `drew-nothing` rather than as fully supported.
    pub fn is_blank(&self) -> bool {
        let background = self.background;
        self.pixels
            .as_chunks::<4>()
            .0
            .iter()
            .all(|pixel| *pixel == background)
    }

    /// Paint one pixel with `color` at `alpha`, source-over.
    pub fn blend(&mut self, x: u32, y: u32, color: Color, alpha: f64) {
        self.blend_with(x, y, color, alpha, BlendMode::Normal);
    }

    /// Paint one pixel through a blend mode (11.3.5).
    ///
    /// The destination is opaque — this rasteriser has no alpha channel — so the
    /// compositing formula collapses to `(1-a)·Cb + a·B(Cb, Cs)`, which is what a
    /// reader sees when painting onto a page. On a transparency group's buffer
    /// (`group`) the pixel's own alpha is accumulated by source-over instead, so
    /// the group's transparency survives to be composited onto the backdrop
    /// later (11.6.6).
    pub fn blend_with(&mut self, x: u32, y: u32, color: Color, alpha: f64, mode: BlendMode) {
        if x >= self.width || y >= self.height || alpha <= 0.0 {
            return;
        }
        let alpha = alpha.clamp(0.0, 1.0);
        let [r, g, b] = color.to_bytes();
        let index = ((y as usize) * (self.width as usize) + (x as usize)) * 4;
        // An opaque normal source is the pixel itself: `(1-a)·Cb + a·Cs` with
        // a = 1 is `Cs`, on a group canvas too (its alpha becomes 1 and its
        // straight colour is the source). This is the interior of every image
        // and every opaque shape, and skipping the round trip through six f64
        // conversions is most of a full-page image repaint.
        if mode == BlendMode::Normal && alpha >= 1.0 {
            self.pixels[index] = r;
            self.pixels[index + 1] = g;
            self.pixels[index + 2] = b;
            self.pixels[index + 3] = 255;
            return;
        }
        let backdrop = [
            f64::from(self.pixels[index]) / 255.0,
            f64::from(self.pixels[index + 1]) / 255.0,
            f64::from(self.pixels[index + 2]) / 255.0,
        ];
        let source = [
            f64::from(r) / 255.0,
            f64::from(g) / 255.0,
            f64::from(b) / 255.0,
        ];
        let blended = if mode == BlendMode::Normal {
            source
        } else if mode.is_non_separable() {
            non_separable(mode, backdrop, source)
        } else {
            [
                separable(mode, backdrop[0], source[0]),
                separable(mode, backdrop[1], source[1]),
                separable(mode, backdrop[2], source[2]),
            ]
        };
        let backdrop_alpha = f64::from(self.pixels[index + 3]) / 255.0;
        let mut out = [0_u8; 4];
        if self.group {
            // A group pixel keeps its own coverage and *straight* colour: source
            // over in premultiplied space, then un-premultiplied by the result's
            // alpha, so the stored RGB is the colour the group paints rather than
            // that colour times its coverage. Pouring it onto the backdrop later
            // must not fade it twice.
            let out_alpha = alpha + backdrop_alpha * (1.0 - alpha);
            for (slot, (backdrop, blended)) in out.iter_mut().zip(backdrop.iter().zip(blended)) {
                let premultiplied = blended * alpha + backdrop * backdrop_alpha * (1.0 - alpha);
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let value = (premultiplied / out_alpha.max(f64::EPSILON) * 255.0).round() as u8;
                *slot = value;
            }
            #[allow(clippy::cast_possible_truncation)]
            {
                out[3] = (out_alpha * 255.0).round() as u8;
            }
        } else {
            for (slot, (backdrop, blended)) in out.iter_mut().zip(backdrop.iter().zip(blended)) {
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let value = ((blended * alpha + backdrop * (1.0 - alpha)).clamp(0.0, 1.0) * 255.0)
                    .round() as u8;
                *slot = value;
            }
            out[3] = 255;
        }
        self.pixels[index..index + 4].copy_from_slice(&out);
    }
}

/// A `/BM` blend mode (11.3.5, Table 136), following the CSS compositing
/// formulae the standard refers to — separable ones per channel, the four
/// non-separable ones over the colour triplet.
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

/// `B(Cb, Cs)` for one channel of a separable mode.
fn separable(mode: BlendMode, backdrop: f64, source: f64) -> f64 {
    match mode {
        BlendMode::Multiply => backdrop * source,
        BlendMode::Screen => backdrop + source - backdrop * source,
        BlendMode::Overlay => separable(BlendMode::HardLight, source, backdrop),
        BlendMode::Darken => backdrop.min(source),
        BlendMode::Lighten => backdrop.max(source),
        BlendMode::ColorDodge => {
            if backdrop <= 0.0 {
                0.0
            } else if source >= 1.0 {
                1.0
            } else {
                (backdrop / (1.0 - source)).min(1.0)
            }
        }
        BlendMode::ColorBurn => {
            if backdrop >= 1.0 {
                1.0
            } else if source <= 0.0 {
                0.0
            } else {
                1.0 - ((1.0 - backdrop) / source).min(1.0)
            }
        }
        BlendMode::HardLight => {
            if source <= 0.5 {
                separable(BlendMode::Multiply, backdrop, 2.0 * source)
            } else {
                separable(BlendMode::Screen, backdrop, 2.0 * source - 1.0)
            }
        }
        BlendMode::SoftLight => {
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
        BlendMode::Difference => (backdrop - source).abs(),
        BlendMode::Exclusion => backdrop + source - 2.0 * backdrop * source,
        // Normal and the non-separable modes never reach this function.
        _ => source,
    }
}

/// CSS luminance, the weight the non-separable modes use.
fn luminance(colour: [f64; 3]) -> f64 {
    0.3 * colour[0] + 0.59 * colour[1] + 0.11 * colour[2]
}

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

fn set_luminance(colour: [f64; 3], l: f64) -> [f64; 3] {
    let delta = l - luminance(colour);
    clip_colour(colour.map(|value| value + delta))
}

fn saturation(colour: [f64; 3]) -> f64 {
    let low = colour.iter().copied().fold(f64::MAX, f64::min);
    let high = colour.iter().copied().fold(f64::MIN, f64::max);
    high - low
}

fn set_saturation(colour: [f64; 3], s: f64) -> [f64; 3] {
    let mut order = [0_usize, 1, 2];
    order.sort_by(|left, right| {
        colour[*left]
            .partial_cmp(&colour[*right])
            .unwrap_or(core::cmp::Ordering::Equal)
    });
    let (min, mid, max) = (order[0], order[1], order[2]);
    let mut result = [0.0; 3];
    if colour[max] > colour[min] {
        result[mid] = (colour[mid] - colour[min]) * s / (colour[max] - colour[min]);
        result[max] = s;
    }
    result[min] = 0.0;
    result
}

/// `B(Cb, Cs)` for the four non-separable modes.
fn non_separable(mode: BlendMode, backdrop: [f64; 3], source: [f64; 3]) -> [f64; 3] {
    match mode {
        BlendMode::Hue => set_luminance(
            set_saturation(source, saturation(backdrop)),
            luminance(backdrop),
        ),
        BlendMode::Saturation => set_luminance(
            set_saturation(backdrop, saturation(source)),
            luminance(backdrop),
        ),
        BlendMode::Color => set_luminance(source, luminance(backdrop)),
        _ => set_luminance(backdrop, luminance(source)),
    }
}

/// A per-pixel inclusion mask produced by clipping.
///
/// `None` means "no clip": every pixel is inside. A `Some(mask)` is row-major,
/// one bool per pixel, and painting is restricted to the set entries.
#[derive(Debug, Clone, PartialEq)]
pub struct ClipMask {
    width: u32,
    height: u32,
    /// Coverage per pixel, 0 (outside) to 255 (fully inside). A soft mask is the
    /// same structure with values in between: that is what makes a luminosity
    /// `/SMask` a multiply here rather than a second mechanism everywhere else.
    ///
    /// Shared copy-on-write: `q` saves the mask on the graphics-state stack and
    /// `Q` restores it, and a clip changes it rarely. Cloning half a megabyte on
    /// every `q` was the cost a vector-heavy page paid for its state operators.
    coverage: Rc<Vec<u8>>,
}

impl ClipMask {
    /// A mask that contains every pixel of a `width × height` canvas.
    pub fn all(width: u32, height: u32) -> Self {
        Self {
            width,
            height,
            coverage: Rc::new(vec![255; (width as usize) * (height as usize)]),
        }
    }

    /// An empty mask: no pixel is inside.
    pub fn none(width: u32, height: u32) -> Self {
        Self {
            width,
            height,
            coverage: Rc::new(vec![0; (width as usize) * (height as usize)]),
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
        f64::from(self.coverage[(y as usize) * (self.width as usize) + (x as usize)]) / 255.0
    }

    /// The coverage bytes of one row, or an empty slice outside the mask.
    ///
    /// The paint loops run row by row: reading the row once removes a bounds
    /// check and an index multiply per pixel.
    pub(crate) fn row(&self, y: u32) -> &[u8] {
        if y >= self.height {
            return &[];
        }
        let start = (y as usize) * (self.width as usize);
        &self.coverage[start..start + self.width as usize]
    }

    /// The coverage bytes, for a caller that fills them row by row (clipping).
    pub(crate) fn coverage_mut(&mut self) -> &mut [u8] {
        Rc::make_mut(&mut self.coverage).as_mut_slice()
    }

    /// Multiply this mask's coverage by a rendered group's alpha (11.6.5.2).
    ///
    /// `group` is the soft mask's `/G` rendered onto a transparent canvas: its
    /// accumulated alpha is the mask, 0 hiding and 255 showing.
    pub fn multiply_alpha(&mut self, group: &Canvas) {
        if group.width != self.width || group.height != self.height {
            return;
        }
        let coverage = Rc::make_mut(&mut self.coverage);
        for y in 0..self.height {
            for x in 0..self.width {
                let pixel = group.pixel(x, y).unwrap_or([0, 0, 0, 0]);
                let index = (y as usize) * (self.width as usize) + (x as usize);
                let scaled = u16::from(coverage[index]) * u16::from(pixel[3]) / 255;
                #[allow(clippy::cast_possible_truncation)]
                let scaled = scaled as u8;
                coverage[index] = scaled;
            }
        }
    }

    /// Multiply this mask's coverage by a rendered group's luminosity (11.6.5.2).
    ///
    /// `group` is the soft mask's `/G` rendered onto black, so an unpainted area
    /// has luminance 0 and hides everything, and white shows everything.
    pub fn multiply_luminosity(&mut self, group: &Canvas) {
        if group.width != self.width || group.height != self.height {
            return;
        }
        let coverage = Rc::make_mut(&mut self.coverage);
        for y in 0..self.height {
            for x in 0..self.width {
                let pixel = group.pixel(x, y).unwrap_or([0, 0, 0, 255]);
                let luminance = 0.3 * f64::from(pixel[0])
                    + 0.59 * f64::from(pixel[1])
                    + 0.11 * f64::from(pixel[2]);
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let scaled_by = (luminance * 255.0 / 255.0).round() as u8;
                let index = (y as usize) * (self.width as usize) + (x as usize);
                let scaled = u16::from(coverage[index]) * u16::from(scaled_by) / 255;
                #[allow(clippy::cast_possible_truncation)]
                let scaled = scaled as u8;
                coverage[index] = scaled;
            }
        }
    }

    /// Intersect this mask with a new coverage mask of the same size.
    pub fn intersect(&mut self, other: &Self) {
        if other.width != self.width || other.height != self.height {
            return;
        }
        let coverage = Rc::make_mut(&mut self.coverage);
        for (coverage, other) in coverage.iter_mut().zip(other.coverage.iter()) {
            let product = u16::from(*coverage) * u16::from(*other) / 255;
            *coverage = u8::try_from(product).unwrap_or(u8::MAX);
        }
    }

    /// Set one pixel.
    pub fn set(&mut self, x: u32, y: u32, inside: bool) {
        if x < self.width && y < self.height {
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
mod tests {
    use super::{Canvas, ClipMask, Color};

    #[test]
    fn a_new_canvas_is_uniformly_filled() {
        let canvas = Canvas::new(3, 2, Color::WHITE);
        assert_eq!(canvas.width(), 3);
        assert_eq!(canvas.height(), 2);
        assert_eq!(canvas.pixels().len(), 3 * 2 * 4);
        for y in 0..2 {
            for x in 0..3 {
                assert_eq!(canvas.pixel(x, y), Some([255, 255, 255, 255]));
            }
        }
        assert_eq!(canvas.pixel(3, 0), None);
    }

    #[test]
    fn blending_mixes_towards_the_source() {
        let mut canvas = Canvas::new(1, 1, Color::WHITE);
        canvas.blend(0, 0, Color::BLACK, 1.0);
        assert_eq!(canvas.pixel(0, 0), Some([0, 0, 0, 255]));
        let mut canvas = Canvas::new(1, 1, Color::BLACK);
        canvas.blend(0, 0, Color::WHITE, 0.5);
        assert_eq!(canvas.pixel(0, 0), Some([128, 128, 128, 255]));
        canvas.blend(0, 0, Color::WHITE, 0.0);
        assert_eq!(canvas.pixel(0, 0), Some([128, 128, 128, 255]));
    }

    #[test]
    fn cmyk_conversion_is_the_naive_one() {
        let red = Color::from_cmyk(0.0, 1.0, 1.0, 0.0);
        assert_eq!(red.to_bytes(), [255, 0, 0]);
        assert_eq!(Color::from_cmyk(0.0, 0.0, 0.0, 1.0).to_bytes(), [0, 0, 0]);
    }

    #[test]
    fn clip_masks_intersect() {
        let mut mask = ClipMask::all(4, 2);
        assert_eq!(mask.count(), 8);
        mask.set(1, 1, false);
        assert!(!mask.contains(1, 1));
        let mut other = ClipMask::all(4, 2);
        other.set(0, 0, false);
        mask.intersect(&other);
        assert!(!mask.contains(0, 0));
        assert!(mask.contains(2, 0));
        assert_eq!(mask.count(), 6);
        assert!(!mask.contains(4, 0));
    }

    #[test]
    fn a_group_canvas_keeps_its_own_alpha() {
        use super::BlendMode;
        // A transparent canvas starts fully empty: compositing it shows nothing.
        let group = Canvas::transparent(2, 2);
        assert_eq!(group.pixel(0, 0), Some([0, 0, 0, 0]));
        // Painting red at full coverage makes that pixel opaque red.
        let mut group = Canvas::transparent(2, 2);
        group.blend_with(0, 0, Color::rgb(1.0, 0.0, 0.0), 1.0, BlendMode::Normal);
        assert_eq!(group.pixel(0, 0), Some([255, 0, 0, 255]));
        // The unpainted pixel is still transparent.
        assert_eq!(group.pixel(1, 1), Some([0, 0, 0, 0]));
        // Pouring the group onto a white page shows red where it painted and
        // white where it did not.
        let mut page = Canvas::new(2, 2, Color::WHITE);
        page.composite_group(&group, 1.0);
        assert_eq!(page.pixel(0, 0), Some([255, 0, 0, 255]));
        assert_eq!(page.pixel(1, 1), Some([255, 255, 255, 255]));
    }

    #[test]
    fn composite_group_scales_by_the_alpha_it_is_given() {
        use super::BlendMode;
        // `composite_group` pours the buffer at the alpha it is passed: a fully
        // opaque red group poured at 0.5 over white lands halfway, (255, 128,
        // 128). The walker pours at 1.0 — a group's transparency is what its
        // shapes painted, already in the buffer's alpha — but the parameter is
        // what lets a caller fade a whole group when it must.
        let mut group = Canvas::transparent(1, 1);
        group.blend_with(0, 0, Color::rgb(1.0, 0.0, 0.0), 1.0, BlendMode::Normal);
        let mut page = Canvas::new(1, 1, Color::WHITE);
        page.composite_group(&group, 0.5);
        assert_eq!(page.pixel(0, 0), Some([255, 128, 128, 255]));
    }
}
