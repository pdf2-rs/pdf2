//! PDF 2.0 metadata and attachment authoring on
//! [`PdfBuilder`](super::PdfBuilder): embedded files, page associated files,
//! page measurements and geospatial data, page piece info, catalog
//! requirements, language, marked flag and open action.

use wasm_bindgen::prelude::*;

use super::PdfBuilder;
use crate::editing::advanced::{geospatial_arg, measurement_arg, piece, requirements_arg};
use crate::editing::annotation_measure::page_viewports_arg;
use crate::editing::failure;

#[wasm_bindgen]
impl PdfBuilder {
    /// Embed `data` in the catalog's `/Names /EmbeddedFiles` tree.
    ///
    /// `name` is validated as a file name (non-empty, no path separators, no
    /// duplicate); `description` becomes `/Desc` when given. Throws without
    /// changing the builder on an invalid or duplicate name.
    #[wasm_bindgen(js_name = attachFile)]
    pub fn attach_file(
        &mut self,
        name: &str,
        data: &[u8],
        description: Option<String>,
    ) -> Result<(), JsError> {
        self.builder
            .attach_file(name, data, description.as_deref())
            .map_err(failure)
    }

    /// Embed `data` with an `/AFRelationship` name.
    ///
    /// Like [`PdfBuilder::attach_file`], and writes `relationship` to the
    /// `/Filespec`'s `/AFRelationship` entry when present. An empty
    /// relationship is refused.
    #[wasm_bindgen(js_name = attachFileWithRelationship)]
    pub fn attach_file_with_relationship(
        &mut self,
        name: &str,
        data: &[u8],
        description: Option<String>,
        relationship: Option<String>,
    ) -> Result<(), JsError> {
        self.builder
            .attach_file_with_relationship(
                name,
                data,
                description.as_deref(),
                relationship.as_deref(),
            )
            .map_err(failure)
    }

    /// Embed `data` and associate it with zero-based page `index` via `/AF`.
    ///
    /// The file is also added to `/Names /EmbeddedFiles`. An out-of-range
    /// page, duplicate name in the tree or on the page, malformed `/AF` and
    /// the 4096-entry caps throw without changing the builder.
    #[wasm_bindgen(js_name = attachFileToPage)]
    pub fn attach_file_to_page(
        &mut self,
        index: usize,
        name: &str,
        data: &[u8],
        description: Option<String>,
        relationship: Option<String>,
    ) -> Result<(), JsError> {
        self.builder
            .attach_file_to_page(
                index,
                name,
                data,
                description.as_deref(),
                relationship.as_deref(),
            )
            .map_err(failure)
    }

    /// Set or clear page `index`'s rectilinear `/Measure` dictionary.
    ///
    /// `measurement` is `{subtype, scaleRatio?}` matching the `measurements`
    /// getter, or `null` to clear the page measure. Invalid subtypes, text cap
    /// violations and out-of-range pages throw and leave the builder unchanged.
    #[wasm_bindgen(js_name = setPageMeasurement)]
    pub fn set_page_measurement(
        &mut self,
        index: usize,
        measurement: JsValue,
    ) -> Result<(), JsError> {
        let parsed = measurement_arg(&measurement)?;
        self.builder
            .set_page_measurement(index, parsed.as_ref())
            .map_err(failure)
    }

    /// Remove page `index`'s `/Measure` dictionary.
    #[wasm_bindgen(js_name = clearPageMeasurement)]
    pub fn clear_page_measurement(&mut self, index: usize) -> Result<(), JsError> {
        self.builder.clear_page_measurement(index).map_err(failure)
    }

    /// Set or clear page `index`'s geospatial `/Measure` dictionary.
    ///
    /// `geospatial` matches the `geospatial` getter: `{gcs, dcs?, bounds?,
    /// pdu?, gpts?, lpts?, pcsm?}` with a coordinate system `{type?, epsg?,
    /// wkt?}` and a 12-number `pcsm`; `null` clears a `/GEO` measure only.
    /// Malformed values and out-of-range pages throw without changing the
    /// builder.
    #[wasm_bindgen(js_name = setPageGeospatial)]
    pub fn set_page_geospatial(
        &mut self,
        index: usize,
        geospatial: JsValue,
    ) -> Result<(), JsError> {
        let parsed = geospatial_arg(&geospatial)?;
        self.builder
            .set_page_geospatial(index, parsed.as_ref())
            .map_err(failure)
    }

    /// Remove page `index`'s geospatial `/Measure` dictionary, preserving a
    /// non-geospatial measure.
    #[wasm_bindgen(js_name = clearPageGeospatial)]
    pub fn clear_page_geospatial(&mut self, index: usize) -> Result<(), JsError> {
        self.builder.clear_page_geospatial(index).map_err(failure)
    }

    /// Replace page `index`'s `/VP` viewport array.
    ///
    /// `viewports` is an array of `{bbox, name?, measure?, geospatial?,
    /// ptData?}` objects matching `pageViewports`; an empty array removes
    /// `/VP`. Invalid bounds, unknown fields and malformed measures throw
    /// without changing the builder.
    #[wasm_bindgen(js_name = setPageViewports)]
    pub fn set_page_viewports(&mut self, index: usize, viewports: JsValue) -> Result<(), JsError> {
        let parsed = page_viewports_arg(&viewports)?;
        self.builder
            .set_page_viewports(index, &parsed)
            .map_err(failure)
    }

    /// Remove page `index`'s `/VP` viewport array, if present.
    #[wasm_bindgen(js_name = clearPageViewports)]
    pub fn clear_page_viewports(&mut self, index: usize) -> Result<(), JsError> {
        self.builder.clear_page_viewports(index).map_err(failure)
    }

    /// Set one application entry in page `index`'s `/PieceInfo` dictionary.
    ///
    /// `data` is `{lastModified?, private?}` (a PDF date string and any
    /// JSON-compatible value or `Uint8Array` for `/Private`), or any other
    /// value stored directly as `/Private`; `null` clears both fields while
    /// keeping the application entry. Other entries are preserved; invalid
    /// names, dates and out-of-range pages throw without changing the builder.
    #[wasm_bindgen(js_name = setPagePiece)]
    pub fn set_page_piece(
        &mut self,
        index: usize,
        application: &str,
        data: JsValue,
    ) -> Result<(), JsError> {
        let (last_modified, private) = piece::data_arg(&data)?;
        self.builder
            .set_page_piece(index, application, last_modified.as_ref(), private)
            .map_err(failure)
    }

    /// Remove one application entry from page `index`'s `/PieceInfo`.
    ///
    /// Other entries are preserved and the last removal drops `/PieceInfo`.
    #[wasm_bindgen(js_name = clearPagePiece)]
    pub fn clear_page_piece(&mut self, index: usize, application: &str) -> Result<(), JsError> {
        self.builder
            .clear_page_piece(index, application)
            .map_err(failure)
    }

    /// Replace the catalog's `/Requirements` array.
    ///
    /// `requirements` is an array of `{requirementType?, subtype, version?,
    /// info?}` objects matching the `requirements` getter; an empty array
    /// clears the entry. More than 4096 entries, empty names and over-long
    /// text throw without changing the builder.
    #[wasm_bindgen(js_name = setRequirements)]
    pub fn set_requirements(&mut self, requirements: JsValue) -> Result<(), JsError> {
        let parsed = requirements_arg(&requirements)?;
        self.builder.set_requirements(&parsed).map_err(failure)
    }

    /// Remove the catalog's `/Requirements` entry.
    #[wasm_bindgen(js_name = clearRequirements)]
    pub fn clear_requirements(&mut self) -> Result<(), JsError> {
        self.builder.clear_requirements().map_err(failure)
    }

    /// Set or clear the catalog's `/Lang` language tag.
    ///
    /// `null` or `undefined` removes the entry; a string writes the BCP 47
    /// tag as a PDF text string (within the 4096-byte text cap).
    #[wasm_bindgen(js_name = setDocumentLanguage)]
    pub fn set_document_language(&mut self, language: Option<String>) -> Result<(), JsError> {
        self.builder
            .set_document_language(language.as_deref())
            .map_err(failure)
    }

    /// Remove the catalog's `/Lang` entry, if present.
    #[wasm_bindgen(js_name = clearDocumentLanguage)]
    pub fn clear_document_language(&mut self) -> Result<(), JsError> {
        self.builder.set_document_language(None).map_err(failure)
    }

    /// Set or clear the catalog's `/MarkInfo /Marked` flag.
    ///
    /// `true` writes `/Marked true`; `false` clears it and removes an empty
    /// `/MarkInfo` dictionary.
    #[wasm_bindgen(js_name = setMarked)]
    pub fn set_marked(&mut self, marked: bool) -> Result<(), JsError> {
        self.builder.set_marked(marked).map_err(failure)
    }

    /// Point the catalog's `/OpenAction` at zero-based page `index` with a
    /// `/Fit` view; an out-of-range page throws and leaves the builder intact.
    #[wasm_bindgen(js_name = setOpenActionPage)]
    pub fn set_open_action_page(&mut self, index: usize) -> Result<(), JsError> {
        self.builder.set_open_action_page(index).map_err(failure)
    }

    /// Point the catalog's `/OpenAction` at a `/URI` action; a URI past the
    /// 4096-byte text cap throws and leaves the builder intact.
    #[wasm_bindgen(js_name = setOpenActionUri)]
    pub fn set_open_action_uri(&mut self, uri: &str) -> Result<(), JsError> {
        self.builder.set_open_action_uri(uri).map_err(failure)
    }

    /// Remove the catalog's `/OpenAction` entry, if present.
    #[wasm_bindgen(js_name = clearOpenAction)]
    pub fn clear_open_action(&mut self) -> Result<(), JsError> {
        self.builder.clear_open_action().map_err(failure)
    }

    /// Set or clear page `index`'s `/LastModified` date (§7.7.3.3 Table 30).
    ///
    /// `date` is a PDF date string; `null` or `undefined` removes the entry.
    #[wasm_bindgen(js_name = setPageLastModified)]
    pub fn set_page_last_modified(
        &mut self,
        index: usize,
        date: Option<String>,
    ) -> Result<(), JsError> {
        self.builder
            .set_page_last_modified(index, date.as_deref())
            .map_err(failure)
    }

    /// Set page `index`'s `/UserUnit` (§7.7.3.4); must be finite and positive.
    #[wasm_bindgen(js_name = setPageUserUnit)]
    pub fn set_page_user_unit(&mut self, index: usize, unit: f64) -> Result<(), JsError> {
        self.builder
            .set_page_user_unit(index, unit)
            .map_err(failure)
    }

    /// Remove page `index`'s `/UserUnit`, restoring the default 1.0.
    #[wasm_bindgen(js_name = clearPageUserUnit)]
    pub fn clear_page_user_unit(&mut self, index: usize) -> Result<(), JsError> {
        self.builder.clear_page_user_unit(index).map_err(failure)
    }
}
