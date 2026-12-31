//! Read-only inspection bindings for [`PdfDocument`](crate::PdfDocument).

use wasm_bindgen::prelude::*;

use crate::error::failure;
use crate::{PdfDocument, page_access::with_page, rect_value, set_optional};

#[wasm_bindgen]
impl PdfDocument {
    /// Decoded bytes of a stream object, by object number, as a Uint8Array.
    #[wasm_bindgen(js_name = streamData)]
    pub fn stream_data(&self, object: u32) -> Result<js_sys::Uint8Array, JsError> {
        let entry = self
            .document
            .xref()
            .get(&object)
            .ok_or_else(|| JsError::new("object number is not in the cross-reference"))?;
        let id = match entry {
            pdf2::document::XrefEntry::InUse { generation, .. } => {
                pdf2::ObjectId::new(object, *generation)
            }
            _ => pdf2::ObjectId::new(object, 0),
        };
        let bytes = self.document.stream_data(id).map_err(failure)?;
        crate::u8_array(bytes.as_slice())
    }

    /// Zero-based index of the first page whose media box contains `(x, y)`,
    /// or -1 when no page contains it.
    #[wasm_bindgen(js_name = pageAt)]
    pub fn page_at(&self, x: f64, y: f64) -> Result<i32, JsError> {
        self.document
            .with_pages(|pages| {
                pages
                    .iter()
                    .position(|page| page.contains(x, y))
                    .map_or(-1, |index| index as i32)
            })
            .map_err(failure)
    }

    /// Active reader limits and recovery state as `{decoded, objects, pages, repaired}`.
    #[wasm_bindgen(js_name = limits)]
    pub fn limits(&self) -> JsValue {
        let object = js_sys::Object::new();
        for (key, value) in [
            ("decoded", self.document.decoded_limit() as f64),
            ("objects", self.document.object_limit() as f64),
            ("pages", self.document.page_limit() as f64),
        ] {
            let _ =
                js_sys::Reflect::set(&object, &JsValue::from_str(key), &JsValue::from_f64(value));
        }
        let _ = js_sys::Reflect::set(
            &object,
            &JsValue::from_str("repaired"),
            &JsValue::from_bool(self.document.repaired()),
        );
        object.into()
    }

    /// Cross-reference entry counts as `{total, free, inUse, compressed}`.
    #[wasm_bindgen(js_name = xrefSummary)]
    pub fn xref_summary(&self) -> JsValue {
        let (mut free, mut in_use, mut compressed) = (0_u64, 0_u64, 0_u64);
        for entry in self.document.xref().values() {
            match entry {
                pdf2::document::XrefEntry::Free { .. } => free += 1,
                pdf2::document::XrefEntry::InUse { .. } => in_use += 1,
                pdf2::document::XrefEntry::Compressed { .. } => compressed += 1,
            }
        }
        let object = js_sys::Object::new();
        for (key, value) in [
            ("total", free + in_use + compressed),
            ("free", free),
            ("inUse", in_use),
            ("compressed", compressed),
        ] {
            let _ = js_sys::Reflect::set(
                &object,
                &JsValue::from_str(key),
                &JsValue::from_f64(value as f64),
            );
        }
        object.into()
    }

    /// The catalog's `/PageMode` name, or undefined when absent.
    #[wasm_bindgen(js_name = documentPageMode)]
    pub fn document_page_mode(&self) -> Result<Option<String>, JsError> {
        self.document.document_page_mode().map_err(failure)
    }

    /// The catalog's `/PageLayout` name, or undefined when absent.
    #[wasm_bindgen(js_name = documentPageLayout)]
    pub fn document_page_layout(&self) -> Result<Option<String>, JsError> {
        self.document.document_page_layout().map_err(failure)
    }

    /// The catalog's `/Lang` string, or undefined when absent.
    #[wasm_bindgen(js_name = documentLanguage)]
    pub fn document_language(&self) -> Result<Option<String>, JsError> {
        self.document.document_language().map_err(failure)
    }

    /// The page's `/Tabs` order name, or undefined when absent.
    #[wasm_bindgen(js_name = pageTabOrder)]
    pub fn page_tab_order(&self, index: usize) -> Result<Option<String>, JsError> {
        self.document.page_tab_order(index).map_err(failure)
    }

    /// Whether the page has a /Dur automatic-advance duration.
    #[wasm_bindgen(js_name = pageHasDuration)]
    pub fn page_has_duration(&self, index: usize) -> Result<bool, JsError> {
        self.document.page_has_duration(index).map_err(failure)
    }

    /// The page's `/Dur` automatic-advance duration in seconds, or undefined.
    #[wasm_bindgen(js_name = pageDuration)]
    pub fn page_duration(&self, index: usize) -> Result<Option<f64>, JsError> {
        self.document.page_duration(index).map_err(failure)
    }

    /// Whether the page has a /Trans transition dictionary.
    #[wasm_bindgen(js_name = pageHasTransition)]
    pub fn page_has_transition(&self, index: usize) -> Result<bool, JsError> {
        self.document.page_has_transition(index).map_err(failure)
    }

    /// The page's `/Trans` transition object, or null when absent.
    #[wasm_bindgen(js_name = pageTransition)]
    pub fn page_transition(&self, index: usize) -> Result<JsValue, JsError> {
        let Some(transition) = self.document.page_transition(index).map_err(failure)? else {
            return Ok(JsValue::NULL);
        };
        let object = js_sys::Object::new();
        set_optional(&object, "style", transition.style.as_deref());
        set_optional(&object, "dimension", transition.dimension.as_deref());
        set_optional(&object, "motion", transition.motion.as_deref());
        set_optional(&object, "direction", transition.direction.as_deref());
        let duration = transition.duration.map_or(JsValue::NULL, JsValue::from_f64);
        let _ = js_sys::Reflect::set(&object, &JsValue::from_str("duration"), &duration);
        Ok(object.into())
    }

    /// Whether the page has an effective /Resources dictionary.
    #[wasm_bindgen(js_name = pageHasResources)]
    pub fn page_has_resources(&self, index: usize) -> Result<bool, JsError> {
        self.document.page_has_resources(index).map_err(failure)
    }

    /// Number of entries in the page's effective /Resources dictionary.
    #[wasm_bindgen(js_name = pageResourceCount)]
    pub fn page_resource_count(&self, index: usize) -> Result<usize, JsError> {
        self.document.page_resource_count(index).map_err(failure)
    }

    /// Whether the page has at least one content stream.
    #[wasm_bindgen(js_name = pageHasContent)]
    pub fn page_has_content(&self, index: usize) -> Result<bool, JsError> {
        self.document.page_has_content(index).map_err(failure)
    }

    /// URI targets of the page's URI links, in declaration order.
    #[wasm_bindgen(js_name = pageLinkUris)]
    pub fn page_link_uris(&self, index: usize) -> Result<js_sys::Array, JsError> {
        let uris = self.document.page_link_uris(index).map_err(failure)?;
        let array = js_sys::Array::new();
        for uri in uris {
            array.push(&JsValue::from_str(&uri));
        }
        Ok(array)
    }

    /// Destination pages of the page's links (1-based), or null for non-GoTo links.
    #[wasm_bindgen(js_name = pageLinkPages)]
    pub fn page_link_pages(&self, index: usize) -> Result<js_sys::Array, JsError> {
        let pages = self.document.page_link_pages(index).map_err(failure)?;
        let array = js_sys::Array::new();
        for page in pages {
            let value = page.map_or(JsValue::NULL, |page| JsValue::from_f64((page + 1) as f64));
            array.push(&value);
        }
        Ok(array)
    }

    /// Number of link annotations on the page.
    #[wasm_bindgen(js_name = pageLinkCount)]
    pub fn page_link_count(&self, index: usize) -> Result<usize, JsError> {
        self.document.page_link_count(index).map_err(failure)
    }

    /// Whether the page has any link annotations.
    #[wasm_bindgen(js_name = pageHasLinks)]
    pub fn page_has_links(&self, index: usize) -> Result<bool, JsError> {
        self.document.page_has_links(index).map_err(failure)
    }

    /// Set or clear an annotation subject and return the updated PDF bytes.
    #[wasm_bindgen(js_name = setPageAnnotationSubject)]
    pub fn set_page_annotation_subject(
        &self,
        index: usize,
        annotation_index: usize,
        subject: Option<String>,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.set_page_annotation_subject(index, annotation_index, subject.as_deref())
            .map_err(failure)?;
        Self::saved(&edit)
    }

    /// Set an annotation opacity and return the updated PDF bytes.
    #[wasm_bindgen(js_name = setPageAnnotationOpacity)]
    pub fn set_page_annotation_opacity(
        &self,
        index: usize,
        annotation_index: usize,
        opacity: f64,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.set_page_annotation_opacity(index, annotation_index, opacity)
            .map_err(failure)?;
        Self::saved(&edit)
    }

    /// Set or clear an annotation title and return the updated PDF bytes.
    #[wasm_bindgen(js_name = setPageAnnotationTitle)]
    pub fn set_page_annotation_title(
        &self,
        index: usize,
        annotation_index: usize,
        title: Option<String>,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.set_page_annotation_title(index, annotation_index, title.as_deref())
            .map_err(failure)?;
        Self::saved(&edit)
    }

    /// Remove viewer preferences and return the updated PDF bytes.
    #[wasm_bindgen(js_name = clearViewerPreferences)]
    pub fn clear_viewer_preferences(&self) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.clear_viewer_preferences().map_err(failure)?;
        Self::saved(&edit)
    }

    /// Remove the catalog OpenAction and return the updated PDF bytes.
    #[wasm_bindgen(js_name = clearOpenAction)]
    pub fn clear_open_action(&self) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.clear_open_action().map_err(failure)?;
        Self::saved(&edit)
    }

    /// Remove page labels and return the updated PDF bytes.
    #[wasm_bindgen(js_name = clearPageLabels)]
    pub fn clear_page_labels(&self) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.clear_page_labels().map_err(failure)?;
        Self::saved(&edit)
    }

    /// Clear named destinations and return the updated PDF bytes.
    #[wasm_bindgen(js_name = clearNamedDestinations)]
    pub fn clear_named_destinations(&self) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.clear_named_destinations().map_err(failure)?;
        Self::saved(&edit)
    }

    /// Count all outline items, including nested children.
    #[wasm_bindgen(js_name = documentOutlineCount)]
    pub fn document_outline_count(&self) -> Result<usize, JsError> {
        self.document.document_outline_count().map_err(failure)
    }

    /// Whether the page has any annotations.
    #[wasm_bindgen(js_name = pageHasAnnotations)]
    pub fn page_has_annotations(&self, index: usize) -> Result<bool, JsError> {
        self.document.page_has_annotations(index).map_err(failure)
    }

    /// The rectangles of the page's annotations as [x0, y0, x1, y1] arrays.
    #[wasm_bindgen(js_name = pageAnnotationRects)]
    pub fn page_annotation_rects(&self, index: usize) -> Result<js_sys::Array, JsError> {
        let rects = self
            .document
            .page_annotation_rects(index)
            .map_err(failure)?;
        let array = js_sys::Array::new();
        for rect in rects {
            let entry = js_sys::Array::new();
            for value in [rect.x0, rect.y0, rect.x1, rect.y1] {
                entry.push(&JsValue::from_f64(value));
            }
            array.push(&entry);
        }
        Ok(array)
    }

    /// The contents strings of the page's annotations, or null entries.
    #[wasm_bindgen(js_name = pageAnnotationContents)]
    pub fn page_annotation_contents(&self, index: usize) -> Result<js_sys::Array, JsError> {
        let contents = self
            .document
            .page_annotation_contents(index)
            .map_err(failure)?;
        let array = js_sys::Array::new();
        for text in contents {
            let value = text.as_deref().map_or(JsValue::NULL, JsValue::from_str);
            array.push(&value);
        }
        Ok(array)
    }

    /// The subtypes of the page's annotations as a string array.
    #[wasm_bindgen(js_name = pageAnnotationSubtypes)]
    pub fn page_annotation_subtypes(&self, index: usize) -> Result<js_sys::Array, JsError> {
        let subtypes = self
            .document
            .page_annotation_subtypes(index)
            .map_err(failure)?;
        let array = js_sys::Array::new();
        for subtype in subtypes {
            array.push(&JsValue::from_str(&subtype));
        }
        Ok(array)
    }

    /// The page's widget annotations as `{subtype, rect, contents, flags}` entries.
    #[wasm_bindgen(js_name = pageWidgets)]
    pub fn page_widgets(&self, index: usize) -> Result<js_sys::Array, JsError> {
        let widgets = self.document.page_widgets(index).map_err(failure)?;
        let array = js_sys::Array::new();
        for annotation in widgets {
            let object = js_sys::Object::new();
            set_optional(&object, "subtype", Some(&annotation.subtype));
            let rect = js_sys::Array::new();
            for value in [
                annotation.rect.x0,
                annotation.rect.y0,
                annotation.rect.x1,
                annotation.rect.y1,
            ] {
                rect.push(&JsValue::from_f64(value));
            }
            let _ = js_sys::Reflect::set(&object, &JsValue::from_str("rect"), &rect);
            set_optional(&object, "contents", annotation.contents.as_deref());
            let flags = JsValue::from_f64(annotation.flags as f64);
            let _ = js_sys::Reflect::set(&object, &JsValue::from_str("flags"), &flags);
            array.push(&object);
        }
        Ok(array)
    }

    /// Whether the page has any widget annotations.
    #[wasm_bindgen(js_name = pageHasWidgets)]
    pub fn page_has_widgets(&self, index: usize) -> Result<bool, JsError> {
        self.document.page_has_widgets(index).map_err(failure)
    }

    /// Number of widget annotations on the page.
    #[wasm_bindgen(js_name = pageWidgetCount)]
    pub fn page_widget_count(&self, index: usize) -> Result<usize, JsError> {
        self.document.page_widget_count(index).map_err(failure)
    }

    /// Object ids of the page's annotations, or null for inline dictionaries.
    #[wasm_bindgen(js_name = pageAnnotationIds)]
    pub fn page_annotation_ids(&self, index: usize) -> Result<js_sys::Array, JsError> {
        let values = self.document.page_annotation_ids(index).map_err(failure)?;
        let array = js_sys::Array::new();
        for id in values {
            match id {
                Some(id) => {
                    array.push(&JsValue::from_str(&format!(
                        "{} {}",
                        id.number, id.generation
                    )));
                }
                None => {
                    array.push(&JsValue::NULL);
                }
            }
        }
        Ok(array)
    }

    /// Number of annotation entries on the page.
    #[wasm_bindgen(js_name = pageAnnotationCount)]
    pub fn page_annotation_count(&self, index: usize) -> Result<usize, JsError> {
        self.document.page_annotation_count(index).map_err(failure)
    }

    /// One named destination as `{name, page, kind}`, or null when absent.
    #[wasm_bindgen(js_name = namedDestination)]
    pub fn named_destination(&self, name: &str) -> Result<JsValue, JsError> {
        let entry = self.document.named_destination(name).map_err(failure)?;
        let Some(entry) = entry else {
            return Ok(JsValue::NULL);
        };
        let object = js_sys::Object::new();
        set_optional(&object, "name", Some(&entry.name));
        let page = entry
            .destination
            .page
            .map_or(JsValue::NULL, |page| JsValue::from_f64((page + 1) as f64));
        let _ = js_sys::Reflect::set(&object, &JsValue::from_str("page"), &page);
        let kind = match entry.destination.kind {
            pdf2::DestinationKind::Fit => "fit",
            pdf2::DestinationKind::FitHorizontally => "fitHorizontally",
            pdf2::DestinationKind::FitVertically => "fitVertically",
            pdf2::DestinationKind::FitRectangle => "fitRectangle",
            pdf2::DestinationKind::Xyz => "xyz",
            pdf2::DestinationKind::Unknown => "unknown",
        };
        let _ = js_sys::Reflect::set(
            &object,
            &JsValue::from_str("kind"),
            &JsValue::from_str(kind),
        );
        Ok(object.into())
    }

    /// Whether the document has a named destination with this exact name.
    #[wasm_bindgen(js_name = hasNamedDestination)]
    pub fn has_named_destination(&self, name: &str) -> Result<bool, JsError> {
        self.document.has_named_destination(name).map_err(failure)
    }

    /// One named AcroForm field as an object, or null when no field matches.
    #[wasm_bindgen(js_name = formField)]
    pub fn form_field(&self, name: &str) -> Result<JsValue, JsError> {
        let Some(field) = pdf2::field(&self.document, name).map_err(failure)? else {
            return Ok(JsValue::NULL);
        };
        let object = js_sys::Object::new();
        set_optional(&object, "name", Some(&field.name));
        set_optional(&object, "kind", Some(field.kind.as_name()));
        set_optional(
            &object,
            "value",
            field.value.as_ref().map(pdf2::FieldValue::as_text),
        );
        set_optional(
            &object,
            "default",
            field.default.as_ref().map(pdf2::FieldValue::as_text),
        );
        let _ = js_sys::Reflect::set(
            &object,
            &JsValue::from_str("flags"),
            &JsValue::from_f64(field.flags as f64),
        );
        let widgets = js_sys::Array::new();
        for widget in field.widgets {
            widgets.push(&rect_value(widget.rect));
        }
        let _ = js_sys::Reflect::set(&object, &JsValue::from_str("widgets"), &widgets);
        Ok(object.into())
    }

    /// Page content streams as `{object, length}` entries in paint order.
    #[wasm_bindgen(js_name = pageContentStreams)]
    pub fn page_content_streams(&self, index: usize) -> Result<js_sys::Array, JsError> {
        with_page(&self.document, index, |page| {
            let streams = js_sys::Array::new();
            for id in &page.contents {
                let bytes = self.document.stream_data(*id).map_err(failure)?;
                let entry = js_sys::Object::new();
                for (key, value) in [
                    (
                        "object",
                        JsValue::from_str(&format!("{} {}", id.number, id.generation)),
                    ),
                    ("length", JsValue::from_f64(bytes.len() as f64)),
                ] {
                    let _ = js_sys::Reflect::set(&entry, &JsValue::from_str(key), &value);
                }
                streams.push(&entry);
            }
            Ok(streams)
        })
    }

    /// /Measure scale-ratio strings attached to the page and annotations.
    #[wasm_bindgen(js_name = pageMeasurementScaleRatios)]
    pub fn page_measurement_scale_ratios(&self, index: usize) -> Result<Vec<String>, JsError> {
        Ok(self
            .document
            .page_measurement_scale_ratios(index)
            .map_err(failure)?
            .into_iter()
            .map(|ratio| ratio.unwrap_or_default())
            .collect())
    }
}
