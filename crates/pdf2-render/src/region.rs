//! Rendering a clipped page region in device-pixel coordinates.

use pdf2::{Document, Page};

use crate::image::ImageInterpolation;
use crate::walk::{RenderOptions, RenderedPage, paint_page};

/// A rectangle of the rendered page in device pixels.
///
/// Coordinates are relative to the full-page raster at the requested
/// [`RenderOptions::scale`] (after `/CropBox`, `/Rotate` and `/UserUnit`):
/// `x` grows right and `y` grows down from the top-left pixel. The rectangle
/// is half-open, `[x0, x1) × [y0, y1)`, and its origin is the top-left of the
/// cropped raster.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RenderRegion {
    /// Left pixel column, inclusive.
    pub x0: u32,
    /// Top pixel row, inclusive.
    pub y0: u32,
    /// Right pixel column, exclusive.
    pub x1: u32,
    /// Bottom pixel row, exclusive.
    pub y1: u32,
}

impl RenderRegion {
    /// A region from its four device-pixel edges.
    pub const fn new(x0: u32, y0: u32, x1: u32, y1: u32) -> Self {
        Self { x0, y0, x1, y1 }
    }

    /// Pixel columns in the region, zero when `x0 >= x1`.
    pub const fn width(&self) -> u32 {
        self.x1.saturating_sub(self.x0)
    }

    /// Pixel rows in the region, zero when `y0 >= y1`.
    pub const fn height(&self) -> u32 {
        self.y1.saturating_sub(self.y0)
    }

    /// Whether the rectangle has no area (`x0 >= x1` or `y0 >= y1`).
    pub const fn is_empty(&self) -> bool {
        self.x0 >= self.x1 || self.y0 >= self.y1
    }
}

/// Rasterise one page clipped to `region`, which is in device pixels of the
/// full-page raster at `options.scale`.
///
/// The result's pixels are identical to the corresponding rectangle of
/// [`render_page`](crate::render_page) with the same options: the renderer
/// shifts the page transform by the region's integer origin and allocates
/// only the region's canvas. The region must be non-empty and lie inside the
/// full-page raster; otherwise `Error::Malformed` is returned. A region that
/// covers the whole page is equivalent to [`render_page`](crate::render_page).
pub fn render_page_region(
    document: &Document,
    page: &Page,
    options: &RenderOptions,
    region: RenderRegion,
) -> crate::Result<RenderedPage> {
    let (rendered, _glyphs, _base) = paint_page(
        document,
        page,
        options,
        None,
        false,
        None,
        ImageInterpolation::Bilinear,
        Some(region),
    )?;
    Ok(rendered)
}

/// [`render_page_region`] for a page index (zero based).
///
/// The page index is resolved before the region is validated, matching
/// [`render_page_number`](crate::render_page_number).
pub fn render_page_number_region(
    document: &Document,
    page_index: usize,
    options: &RenderOptions,
    region: RenderRegion,
) -> crate::Result<RenderedPage> {
    document.with_page(page_index, |page| {
        render_page_region(document, page, options, region)
    })
}
