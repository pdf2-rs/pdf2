//! Authoring parity for [`PdfBuilder`](super::PdfBuilder): viewer preferences,
//! page labels, outlines, page geometry and catalog page mode/layout.
//!
//! Every method validates its argument before touching the builder, so a
//! refused call leaves earlier pages and settings unchanged.

use pdf2::{Rect, ViewerPreferences};
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;

use super::PdfBuilder;
use crate::editing::advanced::outline;
use crate::editing::{args, failure};

/// The most page-label ranges one call accepts, matching the library's cap.
const MAX_LABEL_RANGES: usize = 4096;

fn rect_arg(rect: &js_sys::Array) -> Result<Rect, JsError> {
    if rect.length() != 4 {
        return Err(JsError::new("rect needs exactly four numbers"));
    }
    let mut values = [0.0; 4];
    for (index, slot) in values.iter_mut().enumerate() {
        *slot = rect
            .get(index as u32)
            .as_f64()
            .filter(|value| value.is_finite())
            .ok_or_else(|| JsError::new("rect needs four finite numbers"))?;
    }
    Ok(Rect::new(values[0], values[1], values[2], values[3]))
}

fn label_ranges(value: &JsValue) -> Result<Vec<pdf2::PageLabelRange>, JsError> {
    if !value.is_array() {
        return Err(JsError::new(
            "page labels must be an array of range objects",
        ));
    }
    let array: js_sys::Array = value
        .clone()
        .dyn_into()
        .map_err(|_| JsError::new("page labels must be an array of range objects"))?;
    if array.length() as usize > MAX_LABEL_RANGES {
        return Err(JsError::new(&format!(
            "page labels exceed the {MAX_LABEL_RANGES}-range limit"
        )));
    }
    let mut ranges = Vec::with_capacity(array.length() as usize);
    for index in 0..array.length() {
        ranges.push(args::page_label_range(&array.get(index))?);
    }
    Ok(ranges)
}

#[wasm_bindgen]
impl PdfBuilder {
    /// Set or clear the catalog's `/ViewerPreferences` dictionary.
    ///
    /// `preferences` uses the object shape `viewerPreferences()` returns:
    /// boolean flags `hideToolbar`, `hideMenubar`, `hideWindowUI`,
    /// `fitWindow`, `centerWindow`, `displayDocTitle`,
    /// `directionRightToLeft`, `printScalingNone` and `pickTrayByPdfSize`,
    /// plus optional name strings `nonFullScreenPageMode` and `duplex`. Omitted
    /// flags are false; `null` clears a name mode. Unknown keys, wrong value
    /// types, empty or over-long name modes throw and leave the builder
    /// unchanged; an all-false object with no names removes the entry.
    #[wasm_bindgen(js_name = setViewerPreferences)]
    pub fn set_viewer_preferences(&mut self, preferences: JsValue) -> Result<(), JsError> {
        let (parsed, print, boundaries) = args::viewer_preferences(&preferences)?;
        self.builder
            .set_viewer_preferences(&parsed)
            .map_err(failure)?;
        self.builder
            .set_viewer_print_preferences(&print)
            .map_err(failure)?;
        self.builder
            .set_viewer_boundary_preferences(&boundaries)
            .map_err(failure)
    }

    /// Remove the catalog's `/ViewerPreferences` dictionary, if present.
    #[wasm_bindgen(js_name = clearViewerPreferences)]
    pub fn clear_viewer_preferences(&mut self) -> Result<(), JsError> {
        self.builder
            .set_viewer_preferences(&ViewerPreferences::default())
            .map_err(failure)?;
        self.builder
            .set_viewer_print_preferences(&pdf2::ViewerPrintPreferences::default())
            .map_err(failure)?;
        self.builder
            .set_viewer_boundary_preferences(&pdf2::ViewerBoundaryPreferences::default())
            .map_err(failure)
    }

    /// Replace the catalog's `/PageLabels` number tree with `ranges`.
    ///
    /// Each range is `{start, style?, prefix?, first?}`: `start` is the
    /// zero-based first page of the range, `style` is one of `D`, `R`, `r`,
    /// `A` or `a`, `prefix` is the optional `/P` text and `first` is the
    /// optional positive `/St` start number (default `1`). Ranges must be
    /// non-empty, start within the pages added so far with unique starts, and
    /// fit the 4096-range and 4096-byte prefix limits. Any refusal throws and
    /// leaves earlier labels unchanged.
    #[wasm_bindgen(js_name = setPageLabels)]
    pub fn set_page_labels(&mut self, ranges: JsValue) -> Result<(), JsError> {
        let parsed = label_ranges(&ranges)?;
        self.builder.set_page_labels(&parsed).map_err(failure)
    }

    /// Remove the catalog's `/PageLabels` number tree, if present.
    #[wasm_bindgen(js_name = clearPageLabels)]
    pub fn clear_page_labels(&mut self) -> Result<(), JsError> {
        self.builder.clear_page_labels().map_err(failure)
    }

    /// Replace the catalog's `/Outlines` bookmark tree with `entries`.
    ///
    /// `entries` follows the same array schema as the editing `setOutlines`:
    /// nested bookmark objects with `title`, optional `destination`
    /// (one-based `page` and a `view` of `fit`, `fit-h`, `fit-v`, `fit-r` or
    /// `xyz` with its coordinates), optional `open`, `bold`, `italic`,
    /// `colour` (`[r, g, b]` in `0..=1`) and `children`, or a flat one-based
    /// `page` shorthand for `/Fit`. An empty array removes `/Outlines`.
    /// Out-of-range pages, empty titles and malformed trees throw and leave
    /// the builder unchanged.
    #[wasm_bindgen(js_name = setOutlines)]
    pub fn set_outlines(&mut self, entries: JsValue) -> Result<(), JsError> {
        let parsed = outline::entries_arg(&entries)?;
        self.builder.set_outlines_styled(&parsed).map_err(failure)
    }

    /// Remove the catalog's `/Outlines` tree, if present.
    #[wasm_bindgen(js_name = clearOutlines)]
    pub fn clear_outlines(&mut self) -> Result<(), JsError> {
        self.builder.set_outlines(&[]).map_err(failure)
    }

    /// Set page `index`'s clockwise `/Rotate` to `degrees`, normalised into
    /// `0..360`.
    ///
    /// `index` is zero-based among the pages added so far and `degrees` must
    /// be a multiple of 90; an out-of-range page or other value throws and
    /// leaves the builder unchanged.
    #[wasm_bindgen(js_name = setPageRotation)]
    pub fn set_page_rotation(&mut self, index: usize, degrees: i32) -> Result<(), JsError> {
        self.builder
            .set_page_rotation(index, i64::from(degrees))
            .map_err(failure)
    }

    /// Set page `index`'s `/MediaBox` from `[x0, y0, x1, y1]`.
    ///
    /// Coordinates must be finite; an out-of-range page or malformed rectangle
    /// throws and leaves the builder unchanged.
    #[wasm_bindgen(js_name = setPageMediaBox)]
    pub fn set_page_media_box(&mut self, index: usize, rect: js_sys::Array) -> Result<(), JsError> {
        self.builder
            .set_page_media_box(index, rect_arg(&rect)?)
            .map_err(failure)
    }

    /// Set page `index`'s `/CropBox` from `[x0, y0, x1, y1]`, validating like
    /// [`PdfBuilder::set_page_media_box`].
    #[wasm_bindgen(js_name = setPageCropBox)]
    pub fn set_page_crop_box(&mut self, index: usize, rect: js_sys::Array) -> Result<(), JsError> {
        self.builder
            .set_page_crop_box(index, rect_arg(&rect)?)
            .map_err(failure)
    }

    /// Set page `index`'s `/TrimBox` from `[x0, y0, x1, y1]`, validating like
    /// [`PdfBuilder::set_page_media_box`].
    #[wasm_bindgen(js_name = setPageTrimBox)]
    pub fn set_page_trim_box(&mut self, index: usize, rect: js_sys::Array) -> Result<(), JsError> {
        self.builder
            .set_page_trim_box(index, rect_arg(&rect)?)
            .map_err(failure)
    }

    /// Set page `index`'s `/BleedBox` from `[x0, y0, x1, y1]`, validating like
    /// [`PdfBuilder::set_page_media_box`].
    #[wasm_bindgen(js_name = setPageBleedBox)]
    pub fn set_page_bleed_box(&mut self, index: usize, rect: js_sys::Array) -> Result<(), JsError> {
        self.builder
            .set_page_bleed_box(index, rect_arg(&rect)?)
            .map_err(failure)
    }

    /// Set page `index`'s `/ArtBox` from `[x0, y0, x1, y1]`, validating like
    /// [`PdfBuilder::set_page_media_box`].
    #[wasm_bindgen(js_name = setPageArtBox)]
    pub fn set_page_art_box(&mut self, index: usize, rect: js_sys::Array) -> Result<(), JsError> {
        self.builder
            .set_page_art_box(index, rect_arg(&rect)?)
            .map_err(failure)
    }

    /// Set or clear the catalog's `/PageMode` entry.
    ///
    /// `mode` is `UseNone`, `UseOutlines`, `UseThumbs`, `FullScreen`, `UseOC`
    /// or `UseAttachments`; `null` or `undefined` removes the entry. Any other
    /// Set or clear the catalog's `/Version` name (`1.0`–`1.7` or `2.0`).
    #[wasm_bindgen(js_name = setCatalogVersion)]
    pub fn set_catalog_version(&mut self, version: Option<String>) -> Result<(), JsError> {
        self.builder
            .set_catalog_version(version.as_deref())
            .map_err(failure)
    }

    /// Remove the catalog's `/Version` entry, if present.
    #[wasm_bindgen(js_name = clearCatalogVersion)]
    pub fn clear_catalog_version(&mut self) -> Result<(), JsError> {
        self.builder.clear_catalog_version().map_err(failure)
    }

    /// value throws and leaves the builder unchanged.
    #[wasm_bindgen(js_name = setDocumentPageMode)]
    pub fn set_document_page_mode(&mut self, mode: Option<String>) -> Result<(), JsError> {
        self.builder
            .set_document_page_mode(mode.as_deref())
            .map_err(failure)
    }

    /// Set or clear the catalog's `/PageLayout` entry.
    ///
    /// `layout` is `SinglePage`, `OneColumn`, `TwoColumnLeft`,
    /// `TwoColumnRight`, `TwoPageLeft` or `TwoPageRight`; `null` or
    /// `undefined` removes the entry. Any other value throws and leaves the
    /// builder unchanged.
    #[wasm_bindgen(js_name = setDocumentPageLayout)]
    pub fn set_document_page_layout(&mut self, layout: Option<String>) -> Result<(), JsError> {
        self.builder
            .set_document_page_layout(layout.as_deref())
            .map_err(failure)
    }

    /// Replace the catalog's named destinations with `entries`.
    ///
    /// `entries` is an array of `{name, destination}` or `{name, page}`
    /// objects matching the editing `setNamedDestinations` schema; an empty
    /// array removes named destinations. Empty or duplicate names,
    /// out-of-range pages and malformed destinations throw and leave the
    /// builder unchanged.
    #[wasm_bindgen(js_name = setNamedDestinations)]
    pub fn set_named_destinations(&mut self, entries: JsValue) -> Result<(), JsError> {
        let parsed = outline::named_destinations_arg(&entries)?;
        self.builder
            .set_named_destinations(&parsed)
            .map_err(failure)
    }

    /// Remove the catalog's named destinations, if present.
    #[wasm_bindgen(js_name = clearNamedDestinations)]
    pub fn clear_named_destinations(&mut self) -> Result<(), JsError> {
        self.builder.clear_named_destinations().map_err(failure)
    }

    /// Point the catalog's `/OpenAction` at an authored named destination.
    ///
    /// The name must exist in the builder's named destinations; an unknown or
    /// malformed name throws and leaves the builder unchanged.
    #[wasm_bindgen(js_name = setOpenActionDestination)]
    pub fn set_open_action_destination(&mut self, name: &str) -> Result<(), JsError> {
        self.builder
            .set_open_action_destination(name)
            .map_err(failure)
    }
}
