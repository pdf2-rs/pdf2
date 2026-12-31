//! Optional-content (layer) inspection and per-render overrides for the wasm
//! API.
//!
//! The document's `/OCProperties` groups are exposed with their default
//! visibility, and either render entry point accepts an ordered list of
//! `{ name | id, visible }` rules on top of that default configuration. Every
//! argument is validated before any work is done, so a refused override or a
//! bad page/scale throws without touching the document or the canvas.

use js_sys::{Array, Reflect, Uint8ClampedArray};
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;
use web_sys::{CanvasRenderingContext2d, HtmlCanvasElement, ImageData};

use pdf2::{
    ObjectId, OcOrderEntry, OptionalContent, OptionalContentBaseState, OptionalContentCreatorInfo,
    OptionalContentLayout, OptionalContentListMode, OptionalContentUsage,
    OptionalContentUsageState,
};
use pdf2_render::{
    OptionalContentOverride, RenderOptions, RenderedPage, render_page_number_with_override_cached,
};

use crate::editing::advanced::values::{MAX_ARRAY_ENTRIES, array_len};
use crate::error::failure;
use crate::{PdfDocument, report_json};

fn set(object: &js_sys::Object, key: &str, value: JsValue) {
    let _ = Reflect::set(object, &JsValue::from_str(key), &value);
}

fn id_string(id: ObjectId) -> String {
    format!("{} {}", id.number, id.generation)
}

fn order_value(entries: &[OcOrderEntry]) -> Array {
    let array = Array::new();
    for entry in entries {
        match entry {
            OcOrderEntry::Group(id) => {
                array.push(&JsValue::from_str(&id_string(*id)));
            }
            OcOrderEntry::Array(nested) => {
                array.push(&order_value(nested).into());
            }
        }
    }
    array
}

fn ids_value(ids: &[ObjectId]) -> Array {
    let array = Array::new();
    for id in ids {
        array.push(&JsValue::from_str(&id_string(*id)));
    }
    array
}

/// Add the layout fields (`order`, `rbgroups`, `locked`, `listMode`) to an
/// optional content configuration object.
pub(crate) fn set_layout_fields(object: &js_sys::Object, layout: &OptionalContentLayout) {
    set(object, "order", order_value(&layout.order).into());
    let groups = Array::new();
    for group in &layout.rbgroups {
        groups.push(&ids_value(group).into());
    }
    set(object, "rbgroups", groups.into());
    set(object, "locked", ids_value(&layout.locked).into());
    let list_mode = match layout.list_mode {
        OptionalContentListMode::AllPages => "AllPages",
        OptionalContentListMode::VisiblePages => "VisiblePages",
    };
    set(object, "listMode", JsValue::from_str(list_mode));
}

fn set_optional(object: &js_sys::Object, key: &str, value: Option<&str>) {
    let value = value.map_or(JsValue::NULL, JsValue::from_str);
    set(object, key, value);
}

fn usage_state_name(state: OptionalContentUsageState) -> &'static str {
    match state {
        OptionalContentUsageState::On => "ON",
        OptionalContentUsageState::Off => "OFF",
    }
}

fn creator_info_value(info: &OptionalContentCreatorInfo) -> JsValue {
    let object = js_sys::Object::new();
    set(&object, "creator", JsValue::from_str(&info.creator));
    set_optional(&object, "producer", info.producer.as_deref());
    set_optional(&object, "creationDate", info.creation_date.as_deref());
    object.into()
}

fn usage_value(usage: Option<&OptionalContentUsage>) -> JsValue {
    let Some(usage) = usage else {
        return JsValue::NULL;
    };
    let object = js_sys::Object::new();
    set(
        &object,
        "viewState",
        JsValue::from_str(usage_state_name(usage.view_state)),
    );
    set(
        &object,
        "printState",
        JsValue::from_str(usage_state_name(usage.print_state)),
    );
    set(
        &object,
        "exportState",
        JsValue::from_str(usage_state_name(usage.export_state)),
    );
    set(
        &object,
        "creatorInfo",
        usage
            .creator_info
            .as_ref()
            .map_or(JsValue::NULL, creator_info_value),
    );
    set_optional(&object, "language", usage.language.as_deref());
    set_optional(&object, "pageElement", usage.page_element.as_deref());
    object.into()
}

fn validate_scale(scale: f64) -> Result<(), JsError> {
    if scale.is_finite() && scale > 0.0 {
        Ok(())
    } else {
        Err(JsError::new(&format!(
            "scale must be a positive finite number, got {scale}"
        )))
    }
}

/// An object id given as a number or as the `"number generation"` string
/// `layers()` hands out.
fn parse_id(value: &JsValue) -> Result<(u32, Option<u16>), JsError> {
    if let Some(number) = value.as_f64() {
        if number.is_finite()
            && number >= 0.0
            && number.fract() == 0.0
            && number <= f64::from(u32::MAX)
        {
            return Ok((number as u32, None));
        }
        return Err(JsError::new(
            "override `id` must be a non-negative integer object number or an object id string like \"5 0\"",
        ));
    }
    let Some(text) = value.as_string() else {
        return Err(JsError::new(
            "override `id` must be an object number or an object id string like \"5 0\"",
        ));
    };
    let mut parts = text.split_whitespace();
    let Some(number) = parts.next() else {
        return Err(JsError::new(
            "override `id` must be an object number or an object id string like \"5 0\"",
        ));
    };
    let number = number.parse::<u32>().map_err(|_| {
        JsError::new(&format!(
            "override `id` {text:?} is not an object number or an object id string like \"5 0\""
        ))
    })?;
    let generation = match parts.next() {
        Some(generation) => Some(generation.parse::<u16>().map_err(|_| {
            JsError::new(&format!(
                "override `id` {text:?} is not an object id string like \"5 0\""
            ))
        })?),
        None => None,
    };
    if parts.next().is_some() {
        return Err(JsError::new(&format!(
            "override `id` {text:?} is not an object id string like \"5 0\""
        )));
    }
    Ok((number, generation))
}

fn parse_overrides(
    value: Option<&JsValue>,
    content: Option<&OptionalContent>,
) -> Result<OptionalContentOverride, JsError> {
    let mut overrides = OptionalContentOverride::new();
    let Some(value) = value.filter(|value| !value.is_null() && !value.is_undefined()) else {
        return Ok(overrides);
    };
    let rules = value.clone().dyn_into::<Array>().map_err(|_| {
        JsError::new(
            "overrides must be an array of { name | id, visible } layer rules, null, or undefined",
        )
    })?;
    let length = array_len(&rules, "layer overrides", MAX_ARRAY_ENTRIES)?;
    for index in 0..length {
        let rule = rules.get(index as u32);
        if !rule.is_object() || Array::is_array(&rule) {
            return Err(JsError::new(&format!(
                "override rule {index} must be an object with `name` or `id` and a boolean `visible`"
            )));
        }
        let field = |name: &str| {
            Reflect::get(&rule, &JsValue::from_str(name))
                .map_err(|_| JsError::new(&format!("reading override rule {index} field `{name}`")))
        };
        let visible = field("visible")?.as_bool().ok_or_else(|| {
            JsError::new(&format!("override rule {index} needs a boolean `visible`"))
        })?;
        let name = field("name")?;
        let id = field("id")?;
        let has_name = !name.is_undefined() && !name.is_null();
        let has_id = !id.is_undefined() && !id.is_null();
        if has_name == has_id {
            return Err(JsError::new(&format!(
                "override rule {index} must give exactly one of `name` (string) or `id` (object number or object id string)"
            )));
        }
        if has_name {
            let name = name.as_string().ok_or_else(|| {
                JsError::new(&format!("override rule {index} `name` must be a string"))
            })?;
            let known = content.is_some_and(|content| {
                content
                    .groups
                    .iter()
                    .any(|group| group.name.as_deref() == Some(name.as_str()))
            });
            if !known {
                return Err(JsError::new(&format!("unknown layer name {name:?}")));
            }
            overrides = if visible {
                overrides.show_name(name)
            } else {
                overrides.hide_name(name)
            };
        } else {
            let (number, generation) = parse_id(&id)?;
            let group = content.and_then(|content| {
                content.groups.iter().find(|group| {
                    group.id.number == number
                        && generation.is_none_or(|generation| group.id.generation == generation)
                })
            });
            let Some(group) = group else {
                let label = generation.map_or_else(
                    || number.to_string(),
                    |generation| format!("{number} {generation}"),
                );
                return Err(JsError::new(&format!("unknown layer id {label:?}")));
            };
            overrides = if visible {
                overrides.show_group(group.id)
            } else {
                overrides.hide_group(group.id)
            };
        }
    }
    Ok(overrides)
}

/// Draw a finished page onto `canvas` and return the report JSON.
pub(crate) fn paint_canvas(
    canvas: &HtmlCanvasElement,
    rendered: &RenderedPage,
) -> Result<String, JsError> {
    let width = rendered.canvas.width();
    let height = rendered.canvas.height();
    canvas.set_width(width);
    canvas.set_height(height);
    let context = canvas
        .get_context("2d")
        .map_err(|error| JsError::new(&format!("canvas context: {error:?}")))?
        .ok_or_else(|| JsError::new("no 2d context"))?;
    let context = context
        .dyn_into::<CanvasRenderingContext2d>()
        .map_err(|error| JsError::new(&format!("2d context: {error:?}")))?;
    let pixels = crate::u8_clamped_array(rendered.canvas.pixels())?;
    let image = ImageData::new_with_js_u8_clamped_array_and_sh(&pixels, width, height)
        .map_err(|error| JsError::new(&format!("ImageData: {error:?}")))?;
    context
        .put_image_data(&image, 0.0, 0.0)
        .map_err(|error| JsError::new(&format!("putImageData: {error:?}")))?;
    Ok(report_json(&rendered.report))
}

#[wasm_bindgen]
impl PdfDocument {
    /// Optional-content groups (layers) declared by the document, in `/OCGs`
    /// order.
    ///
    /// Each entry is `{ id, objectNumber, name, intent, visibleByDefault,
    /// usage }`: `id` is the `"<object number> <generation>"` string, `name`
    /// is `/Name` or `null`, `intent` is the `/Intent` names (defaulting to
    /// `["View"]`), and `visibleByDefault` says whether the document's `/D`
    /// configuration shows the group. `usage` is `null` when the group has no
    /// `/Usage` dictionary, otherwise `{ viewState, printState, exportState,
    /// creatorInfo, language, pageElement }` with `ON`/`OFF` states and
    /// `creatorInfo` either `null` or `{ creator, producer, creationDate }`.
    /// Returns an empty array when the document declares no optional
    /// content; throws when `/OCProperties` or a `/Usage` dictionary is
    /// malformed.
    #[wasm_bindgen(js_name = layers)]
    pub fn layers(&self) -> Result<JsValue, JsError> {
        let content = self.document.optional_content().map_err(failure)?;
        let Some(content) = content else {
            return Ok(Array::new().into());
        };
        let array = Array::new();
        for group in &content.groups {
            let object = js_sys::Object::new();
            set(&object, "id", JsValue::from_str(&id_string(group.id)));
            set(
                &object,
                "objectNumber",
                JsValue::from_f64(f64::from(group.id.number)),
            );
            set_optional(&object, "name", group.name.as_deref());
            let intent = Array::new();
            for name in &group.intent {
                intent.push(&JsValue::from_str(name));
            }
            set(&object, "intent", intent.into());
            set(
                &object,
                "visibleByDefault",
                JsValue::from_bool(group.visible_by_default),
            );
            let usage = self
                .document
                .optional_content_group_usage(group.id)
                .map_err(failure)?;
            set(&object, "usage", usage_value(usage.as_ref()));
            array.push(&object);
        }
        Ok(array.into())
    }

    /// The document's `/OCProperties` configuration metadata, or `null` when
    /// the catalog declares no `/OCProperties`.
    ///
    /// Returns `{ baseState, on, off }` where `baseState` is `"ON"`, `"OFF"`
    /// or `"Unchanged"` and `on`/`off` list the object ids the selected
    /// configuration names, plus the selected layout `order` (nested id
    /// arrays), `rbgroups`, `locked` and `listMode` (`AllPages` or
    /// `VisiblePages`). Use `layers()` for the groups themselves.
    #[wasm_bindgen(js_name = layerConfiguration)]
    pub fn layer_configuration(&self) -> Result<JsValue, JsError> {
        let content = self.document.optional_content().map_err(failure)?;
        let Some(content) = content else {
            return Ok(JsValue::NULL);
        };
        let object = js_sys::Object::new();
        let base_state = match content.base_state {
            OptionalContentBaseState::On => "ON",
            OptionalContentBaseState::Off => "OFF",
            OptionalContentBaseState::Unchanged => "Unchanged",
        };
        set(&object, "baseState", JsValue::from_str(base_state));
        for (key, ids) in [("on", &content.on), ("off", &content.off)] {
            let array = Array::new();
            for id in ids {
                array.push(&JsValue::from_str(&id_string(*id)));
            }
            set(&object, key, array.into());
        }
        let layout = self
            .document
            .optional_content_default_layout()
            .map_err(failure)?;
        set_layout_fields(&object, &layout);
        Ok(object.into())
    }

    /// Render a page to RGBA8 pixels at `scale` device pixels per point under
    /// explicit layer overrides.
    ///
    /// `overrides` is `null`, `undefined`, or an ordered array of rules:
    ///
    /// ```js
    /// [
    ///   { name: 'Hidden Layer', visible: true },
    ///   { id: '5 0', visible: false }, // or { id: 5, visible: false }
    /// ]
    /// ```
    ///
    /// Each rule gives exactly one of `name` (a declared group's `/Name`) or
    /// `id` (an object number or `"<number> <generation>"` string from
    /// `layers()`), plus a boolean `visible`. Later rules win; groups a rule
    /// does not name keep the document's default `/D` visibility. Unknown
    /// names/ids, malformed rules, an out-of-range page and a non-positive or
    /// non-finite scale throw without rendering. The result is the same RGBA
    /// `Uint8ClampedArray` `renderPage` returns, and decoded images are reused
    /// through the document's cache.
    #[wasm_bindgen(js_name = renderPageWithLayers)]
    pub fn render_page_with_layers(
        &self,
        index: usize,
        scale: f64,
        overrides: Option<JsValue>,
    ) -> Result<Uint8ClampedArray, JsError> {
        let rendered = self.render_with_layers(index, scale, overrides.as_ref())?;
        crate::u8_clamped_array(rendered.canvas.pixels())
    }

    /// Render a page straight onto a canvas under explicit layer overrides,
    /// resizing the canvas to the page.
    ///
    /// `overrides` accepts the same ordered `{ name | id, visible }` rule array
    /// as `renderPageWithLayers` (or `null` / `undefined` for the default
    /// configuration). Returns the render report as JSON, exactly as
    /// `renderPageToCanvas` does. Any validation failure throws before the
    /// canvas is resized or painted.
    #[wasm_bindgen(js_name = renderPageToCanvasWithLayers)]
    pub fn render_page_to_canvas_with_layers(
        &self,
        index: usize,
        scale: f64,
        canvas: HtmlCanvasElement,
        overrides: Option<JsValue>,
    ) -> Result<String, JsError> {
        let rendered = self.render_with_layers(index, scale, overrides.as_ref())?;
        paint_canvas(&canvas, &rendered)
    }

    fn render_with_layers(
        &self,
        index: usize,
        scale: f64,
        overrides: Option<&JsValue>,
    ) -> Result<RenderedPage, JsError> {
        validate_scale(scale)?;
        let pages = self.document.page_count().map_err(failure)?;
        if index >= pages {
            return Err(JsError::new(&format!(
                "page index {index} is out of range: the document has {pages} page(s)"
            )));
        }
        let content = self.document.optional_content().map_err(failure)?;
        let overrides = parse_overrides(overrides, content.as_ref())?;
        render_page_number_with_override_cached(
            &self.document,
            index,
            &RenderOptions {
                scale,
                ..RenderOptions::default()
            },
            &overrides,
            &self.cache,
        )
        .map_err(failure)
    }
}
