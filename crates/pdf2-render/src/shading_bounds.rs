//! Shading `/BBox` clipping and `/Background` colour (Table 78).

use super::*;

/// `/BBox`: four numbers in shading space, optional.
pub(super) fn parse_bbox(document: &Document, dict: &Dictionary) -> Result<Option<[f64; 4]>> {
    let Some(value) = dict.get(b"BBox") else {
        return Ok(None);
    };
    let object = match value {
        Object::Reference(id) => document.get_object(*id)?,
        other => other.clone(),
    };
    let Object::Array(items) = object else {
        return Err(Error::malformed("a shading /BBox that is not an array"));
    };
    if items.len() < 4 {
        return Err(Error::malformed(
            "a shading /BBox with fewer than four numbers",
        ));
    }
    let at = |index: usize| {
        items
            .get(index)
            .and_then(Object::as_real)
            .filter(|value| value.is_finite())
    };
    let (Some(x0), Some(y0), Some(x1), Some(y1)) = (at(0), at(1), at(2), at(3)) else {
        return Err(Error::malformed("a shading /BBox with a non-numeric entry"));
    };
    Ok(Some([x0, y0, x1, y1]))
}

/// `/Background`: one colour in the shading's space, optional. It is only
/// painted when the shading is used as a shading pattern (8.7.4.3).
pub(super) fn parse_background(
    document: &Document,
    dict: &Dictionary,
    space: &Space,
) -> Result<Option<Color>> {
    let Some(value) = dict.get(b"Background") else {
        return Ok(None);
    };
    let object = match value {
        Object::Reference(id) => document.get_object(*id)?,
        other => other.clone(),
    };
    let Object::Array(items) = object else {
        return Err(Error::malformed(
            "a shading /Background that is not an array",
        ));
    };
    let values: Vec<f64> = items.iter().filter_map(Object::as_real).collect();
    if values.len() != items.len() || values.len() != space.components() {
        return Err(Error::malformed(
            "a shading /Background whose components do not match its colour space",
        ));
    }
    Ok(Some(color_in(space, &values)))
}

/// Intersect `mask` with the shading's `/BBox`, mapped to device space.
pub(super) fn clip_to_bbox(
    shading: &Shading,
    canvas: &Canvas,
    mask: &ClipMask,
) -> Option<ClipMask> {
    let [x0, y0, x1, y1] = shading.bbox?;
    let matrix = shading.matrix();
    let corners = [
        crate::geom::Point::new(x0, y0),
        crate::geom::Point::new(x1, y0),
        crate::geom::Point::new(x1, y1),
        crate::geom::Point::new(x0, y1),
    ]
    .map(|point| matrix.apply(point))
    .to_vec();
    let mut clipped = mask.clone();
    crate::raster_clip::clip_mask_in_place(
        &mut clipped,
        canvas.width(),
        canvas.height(),
        &[corners],
        false,
    );
    Some(clipped)
}
