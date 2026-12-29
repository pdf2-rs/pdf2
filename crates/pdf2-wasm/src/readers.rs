//! Read-only convenience bindings for document navigation metadata.

use wasm_bindgen::prelude::*;

use crate::PdfDocument;
use crate::error::failure;

#[wasm_bindgen]
impl PdfDocument {
    /// Maximum outline nesting depth: 0 with no outline, 1 for top-level only.
    #[wasm_bindgen(js_name = documentOutlineDepth)]
    pub fn document_outline_depth(&self) -> Result<usize, JsError> {
        self.document.document_outline_depth().map_err(failure)
    }

    /// Number of outline items with no children.
    #[wasm_bindgen(js_name = outlineLeafCount)]
    pub fn outline_leaf_count(&self) -> Result<usize, JsError> {
        self.document.outline_leaf_count().map_err(failure)
    }

    /// Every outline title in depth-first document order.
    #[wasm_bindgen(js_name = outlineTitles)]
    pub fn outline_titles(&self) -> Result<Vec<String>, JsError> {
        self.document.outline_titles().map_err(failure)
    }

    /// Page indexes of every outline item in depth-first order.
    #[wasm_bindgen(js_name = outlinePages)]
    pub fn outline_pages(&self) -> Result<Vec<i32>, JsError> {
        Ok(self
            .document
            .outline_pages()
            .map_err(failure)?
            .into_iter()
            .map(|page| page.map_or(-1, |page| page as i32))
            .collect())
    }

    /// Whether each outline item is open, in depth-first order.
    #[wasm_bindgen(js_name = outlineOpenFlags)]
    pub fn outline_open_flags(&self) -> Result<Vec<u8>, JsError> {
        Ok(self
            .document
            .outline_open_flags()
            .map_err(failure)?
            .into_iter()
            .map(u8::from)
            .collect())
    }

    /// Whether each outline item is bold, in depth-first order.
    #[wasm_bindgen(js_name = outlineBoldFlags)]
    pub fn outline_bold_flags(&self) -> Result<Vec<u8>, JsError> {
        Ok(self
            .document
            .outline_bold_flags()
            .map_err(failure)?
            .into_iter()
            .map(u8::from)
            .collect())
    }

    /// Sorted names of the document's named destinations.
    #[wasm_bindgen(js_name = namedDestinationNames)]
    pub fn named_destination_names(&self) -> Result<Vec<String>, JsError> {
        self.document.named_destination_names().map_err(failure)
    }

    /// Resolved page indexes of named destinations, in name order.
    #[wasm_bindgen(js_name = namedDestinationPages)]
    pub fn named_destination_pages(&self) -> Result<Vec<i32>, JsError> {
        Ok(self
            .document
            .named_destination_pages()
            .map_err(failure)?
            .into_iter()
            .map(|page| page.map_or(-1, |page| page as i32))
            .collect())
    }

    /// Destination kind names for named destinations, in name order.
    #[wasm_bindgen(js_name = namedDestinationKinds)]
    pub fn named_destination_kinds(&self) -> Result<Vec<String>, JsError> {
        self.document.named_destination_kinds().map_err(failure)
    }

    /// Whether each outline item is italic, in depth-first order.
    #[wasm_bindgen(js_name = outlineItalicFlags)]
    pub fn outline_italic_flags(&self) -> Result<Vec<u8>, JsError> {
        Ok(self
            .document
            .outline_italic_flags()
            .map_err(failure)?
            .into_iter()
            .map(u8::from)
            .collect())
    }

    /// Number of resolved AcroForm fields.
    #[wasm_bindgen(js_name = formFieldCount)]
    pub fn form_field_count(&self) -> Result<usize, JsError> {
        self.document.form_field_count().map_err(failure)
    }

    /// Fully-qualified AcroForm field names in document order.
    #[wasm_bindgen(js_name = formFieldNames)]
    pub fn form_field_names(&self) -> Result<Vec<String>, JsError> {
        self.document.form_field_names().map_err(failure)
    }

    /// AcroForm field /Ff flag values in document order.
    #[wasm_bindgen(js_name = formFieldFlags)]
    pub fn form_field_flags(&self) -> Result<Vec<i64>, JsError> {
        self.document.form_field_flags().map_err(failure)
    }

    /// AcroForm field /DA default appearance strings, empty when absent.
    #[wasm_bindgen(js_name = formFieldDefaultAppearances)]
    pub fn form_field_default_appearances(&self) -> Result<Vec<String>, JsError> {
        Ok(self
            .document
            .form_field_default_appearances()
            .map_err(failure)?
            .into_iter()
            .map(Option::unwrap_or_default)
            .collect())
    }

    /// AcroForm field /Q quadding values in document order.
    #[wasm_bindgen(js_name = formFieldQuaddings)]
    pub fn form_field_quaddings(&self) -> Result<Vec<i64>, JsError> {
        self.document.form_field_quaddings().map_err(failure)
    }

    /// AcroForm field /FT type names in document order.
    #[wasm_bindgen(js_name = formFieldKinds)]
    pub fn form_field_kinds(&self) -> Result<Vec<String>, JsError> {
        self.document.form_field_kinds().map_err(failure)
    }

    /// Names of AcroForm fields whose ReadOnly flag is set.
    #[wasm_bindgen(js_name = formFieldReadOnlyNames)]
    pub fn form_field_read_only_names(&self) -> Result<Vec<String>, JsError> {
        self.document.form_field_read_only_names().map_err(failure)
    }

    /// Number of `/PieceInfo` application entries on the page.
    #[wasm_bindgen(js_name = pagePieceCount)]
    pub fn page_piece_count(&self, index: usize) -> Result<usize, JsError> {
        self.document.page_piece_count(index).map_err(failure)
    }

    /// Application names in the page's /PieceInfo dictionary.
    #[wasm_bindgen(js_name = pagePieceApplications)]
    pub fn page_piece_applications(&self, index: usize) -> Result<Vec<String>, JsError> {
        self.document
            .page_piece_applications(index)
            .map_err(failure)
    }

    /// /Private value kinds for the page's /PieceInfo entries.
    #[wasm_bindgen(js_name = pagePiecePrivateTypes)]
    pub fn page_piece_private_types(&self, index: usize) -> Result<Vec<String>, JsError> {
        Ok(self
            .document
            .page_piece_private_types(index)
            .map_err(failure)?
            .into_iter()
            .map(|kind| kind.unwrap_or_default())
            .collect())
    }

    /// /LastModified dates for the page's /PieceInfo entries, empty when absent.
    #[wasm_bindgen(js_name = pagePieceDates)]
    pub fn page_piece_dates(&self, index: usize) -> Result<Vec<String>, JsError> {
        Ok(self
            .document
            .page_piece_dates(index)
            .map_err(failure)?
            .into_iter()
            .map(Option::unwrap_or_default)
            .collect())
    }

    /// Whether the page has any /PieceInfo entries.
    #[wasm_bindgen(js_name = pageHasPieceInfo)]
    pub fn page_has_piece_info(&self, index: usize) -> Result<bool, JsError> {
        self.document.page_has_piece_info(index).map_err(failure)
    }

    /// Whether the page or its annotations carry a /Measure dictionary.
    #[wasm_bindgen(js_name = pageHasMeasurements)]
    pub fn page_has_measurements(&self, index: usize) -> Result<bool, JsError> {
        self.document.page_has_measurements(index).map_err(failure)
    }

    /// /Measure subtype names attached to the page and annotations.
    #[wasm_bindgen(js_name = pageMeasurementSubtypes)]
    pub fn page_measurement_subtypes(&self, index: usize) -> Result<Vec<String>, JsError> {
        self.document
            .page_measurement_subtypes(index)
            .map_err(failure)
    }

    /// Number of /Measure dictionaries on the page and its annotations.
    #[wasm_bindgen(js_name = pageMeasurementCount)]
    pub fn page_measurement_count(&self, index: usize) -> Result<usize, JsError> {
        self.document.page_measurement_count(index).map_err(failure)
    }

    /// Whether the page has a /GEO geospatial measure.
    #[wasm_bindgen(js_name = pageHasGeospatial)]
    pub fn page_has_geospatial(&self, index: usize) -> Result<bool, JsError> {
        self.document.page_has_geospatial(index).map_err(failure)
    }

    /// Preferred display units of the page's geospatial measure.
    #[wasm_bindgen(js_name = pageGeospatialPdu)]
    pub fn page_geospatial_pdu(&self, index: usize) -> Result<Vec<String>, JsError> {
        self.document.page_geospatial_pdu(index).map_err(failure)
    }

    /// Whether the document declares page labels.
    #[wasm_bindgen(js_name = hasPageLabels)]
    pub fn has_page_labels(&self) -> Result<bool, JsError> {
        self.document.has_page_labels().map_err(failure)
    }

    /// Developer prefixes declared in the catalog's /Extensions dictionary.
    #[wasm_bindgen(js_name = extensionDevelopers)]
    pub fn extension_developers(&self) -> Result<Vec<String>, JsError> {
        self.document.extension_developers().map_err(failure)
    }

    /// `/BaseVersion` values for each extension, empty when absent, in developer order.
    #[wasm_bindgen(js_name = extensionBaseVersions)]
    pub fn extension_base_versions(&self) -> Result<Vec<String>, JsError> {
        Ok(self
            .document
            .extension_base_versions()
            .map_err(failure)?
            .into_iter()
            .map(Option::unwrap_or_default)
            .collect())
    }

    /// `/ExtensionLevel` values for each extension, empty when absent.
    #[wasm_bindgen(js_name = extensionLevels)]
    pub fn extension_levels(&self) -> Result<Vec<String>, JsError> {
        Ok(self
            .document
            .extension_levels()
            .map_err(failure)?
            .into_iter()
            .map(|level| level.map(|level| level.to_string()).unwrap_or_default())
            .collect())
    }

    /// Whether the catalog declares any /Requirements entries.
    #[wasm_bindgen(js_name = hasRequirements)]
    pub fn has_requirements(&self) -> Result<bool, JsError> {
        self.document.has_requirements().map_err(failure)
    }

    /// Number of pages whose computed page label is non-empty.
    #[wasm_bindgen(js_name = pageLabelCount)]
    pub fn page_label_count(&self) -> Result<usize, JsError> {
        self.document.page_label_count().map_err(failure)
    }

    /// Requirement subtype names in declaration order.
    #[wasm_bindgen(js_name = requirementSubtypes)]
    pub fn requirement_subtypes(&self) -> Result<Vec<String>, JsError> {
        self.document.requirement_subtypes().map_err(failure)
    }

    /// Annotation /F flags on the page in declaration order.
    #[wasm_bindgen(js_name = pageAnnotationFlags)]
    pub fn page_annotation_flags(&self, index: usize) -> Result<Vec<i64>, JsError> {
        self.document.page_annotation_flags(index).map_err(failure)
    }

    /// Annotation /T title strings in declaration order, empty when absent.
    #[wasm_bindgen(js_name = pageAnnotationTitles)]
    pub fn page_annotation_titles(&self, index: usize) -> Result<Vec<String>, JsError> {
        Ok(self
            .document
            .page_annotation_titles(index)
            .map_err(failure)?
            .into_iter()
            .map(Option::unwrap_or_default)
            .collect())
    }

    /// Annotation /Subj subject strings in declaration order, empty when absent.
    #[wasm_bindgen(js_name = pageAnnotationSubjects)]
    pub fn page_annotation_subjects(&self, index: usize) -> Result<Vec<String>, JsError> {
        Ok(self
            .document
            .page_annotation_subjects(index)
            .map_err(failure)?
            .into_iter()
            .map(Option::unwrap_or_default)
            .collect())
    }

    /// Annotation /CA constant opacities in declaration order, defaulting to 1.
    #[wasm_bindgen(js_name = pageAnnotationOpacities)]
    pub fn page_annotation_opacities(&self, index: usize) -> Result<Vec<f64>, JsError> {
        self.document
            .page_annotation_opacities(index)
            .map_err(failure)
    }

    /// Annotation /M modification dates as PDF date strings, empty when absent.
    #[wasm_bindgen(js_name = pageAnnotationDates)]
    pub fn page_annotation_dates(&self, index: usize) -> Result<Vec<String>, JsError> {
        Ok(self
            .document
            .page_annotation_dates(index)
            .map_err(failure)?
            .into_iter()
            .map(|date| date.map(|date| date.format()).unwrap_or_default())
            .collect())
    }

    /// Annotation /CreationDate creation dates as PDF date strings, empty when absent.
    #[wasm_bindgen(js_name = pageAnnotationCreationDates)]
    pub fn page_annotation_creation_dates(&self, index: usize) -> Result<Vec<String>, JsError> {
        Ok(self
            .document
            .page_annotation_creation_dates(index)
            .map_err(failure)?
            .into_iter()
            .map(|date| date.map(|date| date.format()).unwrap_or_default())
            .collect())
    }

    /// Number of output intents.
    #[wasm_bindgen(js_name = outputIntentCount)]
    pub fn output_intent_count(&self) -> Result<usize, JsError> {
        self.document.output_intent_count().map_err(failure)
    }

    /// Output intent subtype names in declaration order.
    #[wasm_bindgen(js_name = outputIntentSubtypes)]
    pub fn output_intent_subtypes(&self) -> Result<Vec<String>, JsError> {
        self.document.output_intent_subtypes().map_err(failure)
    }

    /// `/OutputConditionIdentifier` values, empty when absent, in declaration order.
    #[wasm_bindgen(js_name = outputIntentIdentifiers)]
    pub fn output_intent_identifiers(&self) -> Result<Vec<String>, JsError> {
        Ok(self
            .document
            .output_intent_identifiers()
            .map_err(failure)?
            .into_iter()
            .map(Option::unwrap_or_default)
            .collect())
    }

    /// Decoded byte length of the page's content streams.
    #[wasm_bindgen(js_name = pageContentByteCount)]
    pub fn page_content_byte_count(&self, index: usize) -> Result<usize, JsError> {
        self.document
            .page_content_byte_count(index)
            .map_err(failure)
    }

    /// Number of content streams listed in the page's /Contents.
    #[wasm_bindgen(js_name = pageContentStreamCount)]
    pub fn page_content_stream_count(&self, index: usize) -> Result<usize, JsError> {
        self.document
            .page_content_stream_count(index)
            .map_err(failure)
    }

    /// Catalog `/Version` override, or null when absent.
    #[wasm_bindgen(js_name = documentCatalogVersion)]
    pub fn document_catalog_version(&self) -> Result<Option<String>, JsError> {
        self.document.document_catalog_version().map_err(failure)
    }

    /// Number of URI link annotations on the page.
    #[wasm_bindgen(js_name = pageLinkUriCount)]
    pub fn page_link_uri_count(&self, index: usize) -> Result<usize, JsError> {
        self.document.page_link_uri_count(index).map_err(failure)
    }

    /// Number of internal GoTo link annotations on the page.
    #[wasm_bindgen(js_name = pageLinkGotoCount)]
    pub fn page_link_goto_count(&self, index: usize) -> Result<usize, JsError> {
        self.document.page_link_goto_count(index).map_err(failure)
    }

    /// Target page indexes (or -1) for the page's /GoTo links.
    #[wasm_bindgen(js_name = pageLinkGotoTargets)]
    pub fn page_link_goto_targets(&self, index: usize) -> Result<Vec<i32>, JsError> {
        Ok(self
            .document
            .page_link_goto_targets(index)
            .map_err(failure)?
            .into_iter()
            .map(|page| page.map_or(-1, |page| page as i32))
            .collect())
    }

    /// Number of named destinations in the document.
    #[wasm_bindgen(js_name = namedDestinationCount)]
    pub fn named_destination_count(&self) -> Result<usize, JsError> {
        self.document.named_destination_count().map_err(failure)
    }

    /// Number of link annotations whose action is not URI or GoTo.
    #[wasm_bindgen(js_name = pageLinkOtherCount)]
    pub fn page_link_other_count(&self, index: usize) -> Result<usize, JsError> {
        self.document.page_link_other_count(index).map_err(failure)
    }

    /// Number of PDF 2.0 document part nodes.
    #[wasm_bindgen(js_name = documentPartCount)]
    pub fn document_part_count(&self) -> Result<usize, JsError> {
        self.document.document_part_count().map_err(failure)
    }

    /// Whether each PDF 2.0 document part has no children, root first.
    #[wasm_bindgen(js_name = documentPartLeafFlags)]
    pub fn document_part_leaf_flags(&self) -> Result<Vec<u8>, JsError> {
        Ok(self
            .document
            .document_part_leaf_flags()
            .map_err(failure)?
            .into_iter()
            .map(u8::from)
            .collect())
    }

    /// Child counts for every PDF 2.0 document part, root first.
    #[wasm_bindgen(js_name = documentPartChildCounts)]
    pub fn document_part_child_counts(&self) -> Result<Vec<usize>, JsError> {
        self.document.document_part_child_counts().map_err(failure)
    }

    /// Object ids of every PDF 2.0 document part, root first.
    #[wasm_bindgen(js_name = documentPartIds)]
    pub fn document_part_ids(&self) -> Result<Vec<String>, JsError> {
        Ok(self
            .document
            .document_part_ids()
            .map_err(failure)?
            .into_iter()
            .map(|id| id.map_or_else(String::new, |id| format!("{} {}", id.number, id.generation)))
            .collect())
    }

    /// Number of document parts with no children.
    #[wasm_bindgen(js_name = documentPartLeafCount)]
    pub fn document_part_leaf_count(&self) -> Result<usize, JsError> {
        self.document.document_part_leaf_count().map_err(failure)
    }

    /// `/V` version strings for each requirement, empty when absent.
    #[wasm_bindgen(js_name = requirementVersions)]
    pub fn requirement_versions(&self) -> Result<Vec<String>, JsError> {
        Ok(self
            .document
            .requirement_versions()
            .map_err(failure)?
            .into_iter()
            .map(Option::unwrap_or_default)
            .collect())
    }

    /// Number of catalog /Requirements entries.
    #[wasm_bindgen(js_name = requirementCount)]
    pub fn requirement_count(&self) -> Result<usize, JsError> {
        self.document.requirement_count().map_err(failure)
    }
}

#[wasm_bindgen]
impl PdfDocument {
    /// The page's `/LastModified` date as a PDF date string, or `null`.
    #[wasm_bindgen(js_name = pageLastModified)]
    pub fn page_last_modified(&self, index: usize) -> Result<Option<String>, JsError> {
        let date = self.document.page_last_modified(index).map_err(failure)?;
        Ok(date.map(|date| date.format()))
    }
}
