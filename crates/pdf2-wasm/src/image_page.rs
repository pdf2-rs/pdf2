//! Parsing shared by [`PdfBuilder::addImagePage`](crate::PdfBuilder::add_image_page)
//! and [`PdfDocument::addImagePage`](crate::PdfDocument::add_image_page).

use pdf2::{ImageFormat, ImagePage, Rect};
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;

/// Largest authored image width or height, matching the library cap.
const MAX_IMAGE_DIMENSION: u32 = 65_535;

/// Validated arguments for one authored image page.
pub(crate) struct ParsedImagePage {
    format: ImageFormat,
    width: u32,
    height: u32,
    data: Vec<u8>,
    placement: Option<Rect>,
}

impl ParsedImagePage {
    /// Borrow the parsed fields as the library's [`ImagePage`].
    pub(crate) fn page(&self) -> ImagePage<'_> {
        ImagePage {
            format: self.format,
            width: self.width,
            height: self.height,
            data: &self.data,
            placement: self.placement,
        }
    }
}

fn format_arg(format: &str) -> Result<ImageFormat, JsError> {
    match format {
        "rgb" => Ok(ImageFormat::Rgb8),
        "gray" => Ok(ImageFormat::Gray8),
        "jpeg" => Ok(ImageFormat::Jpeg),
        other => Err(JsError::new(&format!(
            "image format must be rgb, gray or jpeg, got `{other}`"
        ))),
    }
}

fn image_dimension(value: f64, name: &str) -> Result<u32, JsError> {
    if !value.is_finite()
        || value.fract() != 0.0
        || value < 1.0
        || value > f64::from(MAX_IMAGE_DIMENSION)
    {
        return Err(JsError::new(&format!(
            "image {name} must be an integer between 1 and {MAX_IMAGE_DIMENSION}"
        )));
    }
    Ok(value as u32)
}

fn data_arg(value: &JsValue) -> Result<Vec<u8>, JsError> {
    value
        .clone()
        .dyn_into::<js_sys::Uint8Array>()
        .map(|bytes| bytes.to_vec())
        .map_err(|_| JsError::new("image data must be a Uint8Array"))
}

fn placement_arg(value: &JsValue) -> Result<Option<Rect>, JsError> {
    if value.is_undefined() || value.is_null() {
        return Ok(None);
    }
    let array: js_sys::Array = value
        .clone()
        .dyn_into()
        .map_err(|_| JsError::new("image placement must be [x0, y0, x1, y1] or null"))?;
    if array.length() != 4 {
        return Err(JsError::new(
            "image placement must be [x0, y0, x1, y1] or null",
        ));
    }
    let mut values = [0.0_f64; 4];
    for (index, slot) in values.iter_mut().enumerate() {
        *slot = array
            .get(index as u32)
            .as_f64()
            .filter(|value| value.is_finite())
            .ok_or_else(|| JsError::new("image placement must be four finite numbers"))?;
    }
    Ok(Some(Rect::new(values[0], values[1], values[2], values[3])))
}

/// Parse `addImagePage`'s arguments before the builder or overlay is touched.
pub(crate) fn parse(
    format: &str,
    width: f64,
    height: f64,
    data: &JsValue,
    placement: &JsValue,
) -> Result<ParsedImagePage, JsError> {
    Ok(ParsedImagePage {
        format: format_arg(format)?,
        width: image_dimension(width, "width")?,
        height: image_dimension(height, "height")?,
        data: data_arg(data)?,
        placement: placement_arg(placement)?,
    })
}
