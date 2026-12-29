//! Wave 17 document organization bindings: document parts, article threads,
//! optional content groups and named configurations.

use pdf2::{OptionalContentBaseState, OptionalContentConfiguration, OptionalContentLayout};
use wasm_bindgen::prelude::*;

use super::failure;
use super::wave17_args;
use crate::PdfDocument;
use crate::layers::set_layout_fields;

fn set(object: &js_sys::Object, key: &str, value: JsValue) {
    let _ = js_sys::Reflect::set(object, &JsValue::from_str(key), &value);
}

fn id_string(id: pdf2::ObjectId) -> String {
    format!("{} {}", id.number, id.generation)
}

fn optional_string(value: &Option<String>) -> JsValue {
    value.as_deref().map_or(JsValue::NULL, JsValue::from_str)
}

fn base_state_name(state: OptionalContentBaseState) -> &'static str {
    match state {
        OptionalContentBaseState::On => "ON",
        OptionalContentBaseState::Off => "OFF",
        OptionalContentBaseState::Unchanged => "Unchanged",
    }
}

fn rect_array(rect: pdf2::Rect) -> js_sys::Array {
    let array = js_sys::Array::new();
    array.push(&JsValue::from_f64(rect.x0));
    array.push(&JsValue::from_f64(rect.y0));
    array.push(&JsValue::from_f64(rect.x1));
    array.push(&JsValue::from_f64(rect.y1));
    array
}

#[wasm_bindgen]
impl PdfDocument {
    /// Article threads as objects with optional `id`, `title`, `author`,
    /// `subject` and `keywords`, plus `beads` as `{page, rect}` entries where
    /// `page` is a zero-based page index (see [`PdfDocument::set_article_threads`]).
    #[wasm_bindgen(js_name = articleThreads)]
    pub fn article_threads(&self) -> Result<JsValue, JsError> {
        let threads = self.document.article_threads().map_err(failure)?;
        let array = js_sys::Array::new();
        for thread in threads {
            let object = js_sys::Object::new();
            set(
                &object,
                "id",
                thread
                    .id
                    .map_or(JsValue::NULL, |id| JsValue::from_str(&id_string(id))),
            );
            set(&object, "title", optional_string(&thread.title));
            set(&object, "author", optional_string(&thread.author));
            set(&object, "subject", optional_string(&thread.subject));
            set(&object, "keywords", optional_string(&thread.keywords));
            let beads = js_sys::Array::new();
            for bead in thread.beads {
                let entry = js_sys::Object::new();
                set(&entry, "page", JsValue::from_f64(bead.page_index as f64));
                set(&entry, "rect", rect_array(bead.rect).into());
                beads.push(&entry);
            }
            set(&object, "beads", beads.into());
            array.push(&object);
        }
        Ok(array.into())
    }

    /// Replace the document parts hierarchy with `entries` (`[{children: [...]}]`)
    /// and return the incrementally updated PDF bytes; `null` clears it.
    ///
    /// More than 4096 nodes, nesting deeper than 64 levels or malformed
    /// entries throw and leave the document unchanged.
    #[wasm_bindgen(js_name = setDocumentParts)]
    pub fn set_document_parts(&self, entries: JsValue) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        if entries.is_null() || entries.is_undefined() {
            edit.clear_document_parts().map_err(failure)?;
        } else {
            let parts = wave17_args::parts(&entries)?;
            edit.set_document_parts(&parts).map_err(failure)?;
        }
        Self::saved(&edit)
    }

    /// Remove the document parts hierarchy and return the updated PDF bytes.
    #[wasm_bindgen(js_name = clearDocumentParts)]
    pub fn clear_document_parts(&self) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.clear_document_parts().map_err(failure)?;
        Self::saved(&edit)
    }

    /// Replace the article threads with `threads` and return the updated PDF
    /// bytes; `null` clears them.
    ///
    /// Each thread is `{title?, author?, subject?, keywords?, beads}` and each
    /// bead is `{page, rect}` where `page` is a zero-based page index and
    /// `rect` is `[x0, y0, x1, y1]`. Empty threads, out-of-range pages and
    /// non-finite rectangles throw and leave the document unchanged.
    #[wasm_bindgen(js_name = setArticleThreads)]
    pub fn set_article_threads(&self, entries: JsValue) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        if entries.is_null() || entries.is_undefined() {
            edit.clear_article_threads().map_err(failure)?;
        } else {
            let threads = wave17_args::threads(&entries)?;
            edit.set_article_threads(&threads).map_err(failure)?;
        }
        Self::saved(&edit)
    }

    /// Remove the article threads and every page `/B` bead array, returning
    /// the updated PDF bytes.
    #[wasm_bindgen(js_name = clearArticleThreads)]
    pub fn clear_article_threads(&self) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.clear_article_threads().map_err(failure)?;
        Self::saved(&edit)
    }

    /// Named optional content configurations as objects with `name`,
    /// `baseState` (`ON`, `OFF` or `Unchanged`), `on` and `off` id arrays,
    /// plus layout `order` (nested id arrays), `rbgroups`, `locked` and
    /// `listMode` (`AllPages` or `VisiblePages`).
    #[wasm_bindgen(js_name = optionalContentConfigurations)]
    pub fn optional_content_configurations(&self) -> Result<JsValue, JsError> {
        let configs = self
            .document
            .optional_content_configurations()
            .map_err(failure)?;
        let array = js_sys::Array::new();
        for config in configs {
            let object = js_sys::Object::new();
            set(&object, "name", JsValue::from_str(&config.name));
            set(
                &object,
                "baseState",
                JsValue::from_str(base_state_name(config.base_state)),
            );
            let on = js_sys::Array::new();
            for id in config.on {
                on.push(&JsValue::from_str(&id_string(id)));
            }
            let off = js_sys::Array::new();
            for id in config.off {
                off.push(&JsValue::from_str(&id_string(id)));
            }
            set(&object, "on", on.into());
            set(&object, "off", off.into());
            let layout = self
                .document
                .optional_content_configuration_layout(&config.name)
                .map_err(failure)?;
            set_layout_fields(&object, &layout);
            array.push(&object);
        }
        Ok(array.into())
    }

    /// The configuration name `/OCProperties /D /AS` selects, or `null`.
    #[wasm_bindgen(js_name = optionalContentSelectedConfiguration)]
    pub fn optional_content_selected_configuration(&self) -> Result<JsValue, JsError> {
        let selected = self
            .document
            .optional_content_selected_configuration()
            .map_err(failure)?;
        Ok(selected.as_deref().map_or(JsValue::NULL, JsValue::from_str))
    }

    /// Add an optional content group from `{name, intent?, visible?}` and
    /// return the updated PDF bytes. Reopen the bytes and use
    /// [`PdfDocument::layers`] to discover the new group id.
    #[wasm_bindgen(js_name = addOptionalContentGroup)]
    pub fn add_optional_content_group(&self, spec: JsValue) -> Result<js_sys::Uint8Array, JsError> {
        let parsed = wave17_args::group_spec(&spec)?;
        let mut edit = self.editable()?;
        edit.add_optional_content_group(&parsed).map_err(failure)?;
        Self::saved(&edit)
    }

    /// Update an optional content group's name, intents and default visibility
    /// and return the updated PDF bytes. `id` is an id string (`"number
    /// generation"`) or object number.
    #[wasm_bindgen(js_name = updateOptionalContentGroup)]
    pub fn update_optional_content_group(
        &self,
        id: JsValue,
        spec: JsValue,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let id = wave17_args::object_id(&id, "id")?;
        let parsed = wave17_args::group_spec(&spec)?;
        let mut edit = self.editable()?;
        edit.update_optional_content_group(id, &parsed)
            .map_err(failure)?;
        Self::saved(&edit)
    }

    /// Set or clear one optional content group's `/Usage` dictionary and
    /// return the updated PDF bytes. `id` is an id string (`"number
    /// generation"`) or object number; `usage` is
    /// `{viewState?, printState?, exportState?, creatorInfo?, language?,
    /// pageElement?}` or `null`/`undefined` to clear `/Usage`.
    ///
    /// States are `"ON"` (default) or `"OFF"`; `creatorInfo` is
    /// `{creator, producer?, creationDate?}`. An undeclared group, malformed
    /// field, missing `creatorInfo.creator` or text past the 4096-byte cap
    /// throws and leaves the document unchanged.
    #[wasm_bindgen(js_name = setOptionalContentGroupUsage)]
    pub fn set_optional_content_group_usage(
        &self,
        id: JsValue,
        usage: JsValue,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let id = wave17_args::object_id(&id, "id")?;
        let parsed = wave17_args::usage(&usage)?;
        let mut edit = self.editable()?;
        edit.set_optional_content_group_usage(id, parsed.as_ref())
            .map_err(failure)?;
        Self::saved(&edit)
    }

    /// Remove an optional content group and return the updated PDF bytes.
    ///
    /// A group still referenced by an annotation `/OC` throws and leaves the
    /// document unchanged.
    #[wasm_bindgen(js_name = removeOptionalContentGroup)]
    pub fn remove_optional_content_group(
        &self,
        id: JsValue,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let id = wave17_args::object_id(&id, "id")?;
        let mut edit = self.editable()?;
        edit.remove_optional_content_group(id).map_err(failure)?;
        Self::saved(&edit)
    }

    /// Replace the named optional content configurations and selected name
    /// (`/D /AS`), returning the updated PDF bytes. `selected` may be `null`
    /// or omitted to clear the selection.
    ///
    /// Each configuration may also carry layout `order` (nested id arrays),
    /// `rbgroups` (arrays of id arrays), `locked` (id array) and `listMode`
    /// (`AllPages` or `VisiblePages`); invalid layouts throw and leave the
    /// document unchanged.
    #[wasm_bindgen(js_name = setOptionalContentConfigurations)]
    pub fn set_optional_content_configurations(
        &self,
        configurations: JsValue,
        selected: JsValue,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let parsed = wave17_args::configurations(&configurations)?;
        let selected = wave17_args::selected(&selected)?;
        let configs: Vec<OptionalContentConfiguration> = parsed
            .iter()
            .map(|entry| entry.configuration.clone())
            .collect();
        let mut edit = self.editable()?;
        edit.set_optional_content_configurations(&configs, selected.as_deref())
            .map_err(failure)?;
        for entry in &parsed {
            if entry.layout != OptionalContentLayout::default() {
                edit.set_optional_content_configuration_layout(
                    &entry.configuration.name,
                    &entry.layout,
                )
                .map_err(failure)?;
            }
        }
        Self::saved(&edit)
    }

    /// Remove `/OCProperties /Configs` and the `/D /AS` selection, returning
    /// the updated PDF bytes.
    #[wasm_bindgen(js_name = clearOptionalContentConfigurations)]
    pub fn clear_optional_content_configurations(&self) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.clear_optional_content_configurations()
            .map_err(failure)?;
        Self::saved(&edit)
    }
}
