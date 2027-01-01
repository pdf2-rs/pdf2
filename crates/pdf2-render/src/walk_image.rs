//! Image XObjects and inline images, including the cross-render decoded cache.

use super::colour::ImageColourContext;
use super::*;

#[path = "walk_image_borrow.rs"]
mod borrow;

/// The result of consulting the decoded-image cache before cloning a stream.
enum CacheOutcome {
    /// The normal resolving path still has to run.
    Skip,
    /// A hit, or a direct stream decoded under the document's object borrow.
    Ready(Rc<Image>, (u32, u32), (u32, u32)),
    /// A miss whose indirect metadata must be resolved before decoding.
    Miss((u32, u32), (u32, u32)),
    /// Decoding failed; the caller reports the image operator.
    DecodeError,
}

/// Whether resolving any dictionary value would fetch another object. Direct
/// streams can be decoded under `with_object`; indirect ones cannot, because
/// filling the object cache needs a mutable borrow while this one is held.
fn has_indirect(dict: &Dictionary) -> bool {
    fn value(object: &Object) -> bool {
        match object {
            Object::Reference(_) => true,
            Object::Array(items) => items.iter().any(value),
            Object::Dictionary(dict) => has_indirect(dict),
            Object::Stream(stream) => has_indirect(stream.dict()),
            _ => false,
        }
    }
    dict.iter().any(|(_, object)| value(object))
}

/// Whether a cached decode is independent of the object-less CMYK fallback and
/// profile identity. The opt-in feature also rejects explicit ICC and unknown
/// spaces whenever their profile is not represented in the cache key.
pub(super) fn cache_allows_fallback(dict: &Dictionary, active: bool) -> bool {
    #[cfg(feature = "icc-default-cmyk")]
    fn icc_based(object: &Object) -> bool {
        let Object::Array(items) = object else {
            return false;
        };
        let Some(family) = items.first().and_then(Object::as_name) else {
            return false;
        };
        match family {
            b"ICCBased" => true,
            b"Indexed" | b"I" => items.get(1).is_some_and(icc_based),
            b"Separation" | b"DeviceN" => items.get(2).is_some_and(icc_based),
            b"Pattern" => items.get(1).is_some_and(icc_based),
            _ => false,
        }
    }

    fn device_cmyk(object: &Object) -> Option<bool> {
        match object {
            Object::Name(name) => match name.as_slice() {
                b"DeviceCMYK" | b"CMYK" => Some(true),
                b"DeviceGray" | b"G" | b"DeviceRGB" | b"RGB" | b"CalGray" | b"CalRGB" => {
                    Some(false)
                }
                _ => None,
            },
            Object::Array(items) => {
                let family = items.first().and_then(Object::as_name)?;
                match family {
                    b"ICCBased" => Some(false),
                    b"Indexed" | b"I" => items.get(1).and_then(device_cmyk),
                    b"Separation" | b"DeviceN" => items.get(2).and_then(device_cmyk),
                    b"Pattern" => items.get(1).and_then(device_cmyk),
                    b"DeviceCMYK" | b"CMYK" => Some(true),
                    b"DeviceGray" | b"G" | b"DeviceRGB" | b"RGB" | b"CalGray" | b"CalRGB"
                    | b"Lab" => Some(false),
                    _ => None,
                }
            }
            _ => None,
        }
    }
    #[cfg(feature = "icc-default-cmyk")]
    {
        if dict.get(b"ColorSpace").is_some_and(icc_based) {
            return false;
        }
        match dict.get(b"ColorSpace").and_then(device_cmyk) {
            Some(false) => true,
            Some(true) => !active,
            None => false,
        }
    }
    #[cfg(not(feature = "icc-default-cmyk"))]
    {
        !active
            || dict
                .get(b"ColorSpace")
                .and_then(device_cmyk)
                .is_some_and(|cmyk| !cmyk)
    }
}

/// Decode and store one cache tier. The lookup is deliberately separate: an
/// early lookup may already have counted this miss before indirect metadata is
/// resolved and the stream is materialised.
fn decode_cached(
    document: &Document,
    stream: &pdf2::Stream,
    id: pdf2::ObjectId,
    cache: &SharedImageCache,
    native: (u32, u32),
    need: (u32, u32),
) -> crate::Result<Rc<Image>> {
    let target = Image::cache_tier(native, need);
    let image = Rc::new(Image::from_stream_with_target(
        document,
        stream,
        Some(id),
        Some(target),
        0,
        None,
        None,
    )?);
    cache.borrow_mut().insert(id, Rc::clone(&image));
    Ok(image)
}

impl Walker<'_> {
    /// Whether image pixels can be reused without their resource/profile identity.
    /// Explicit defaults and output intents bypass every tier under the opt-in
    /// feature; explicit ICC image spaces are rejected by `cache_allows_fallback`.
    fn cache_context_is_stable(&self, colour: &mut Option<ImageColourContext>) -> bool {
        #[cfg(feature = "icc-default-cmyk")]
        {
            !colour
                .get_or_insert_with(|| self.image_colour_context())
                .needs_remap()
        }
        #[cfg(not(feature = "icc-default-cmyk"))]
        {
            let _ = colour;
            true
        }
    }

    /// Whether the object-less CMYK fallback applies in this resource context.
    fn cmyk_fallback_active(&self, colour: &mut Option<ImageColourContext>) -> bool {
        #[cfg(feature = "icc-default-cmyk")]
        {
            colour
                .get_or_insert_with(|| self.image_colour_context())
                .has_cmyk_fallback()
        }
        #[cfg(not(feature = "icc-default-cmyk"))]
        {
            let _ = colour;
            false
        }
    }

    /// Consult the large-image cache while the cached stream is borrowed. A
    /// hit needs no stream clone and does not touch its `/SMask`. A fully
    /// direct miss also decodes under the borrow; an indirect miss returns its
    /// tier so the normal path can resolve, decode and insert without a second
    /// cache lookup. Default colour spaces, optional content and indirect
    /// dimensions keep the established resolving path.
    fn cache_before_stream(
        &self,
        id: pdf2::ObjectId,
        target: Option<(u32, u32)>,
        colour: &ImageColourContext,
    ) -> crate::Result<CacheOutcome> {
        let Some(cache) = self.image_cache.clone() else {
            return Ok(CacheOutcome::Skip);
        };
        if colour.needs_remap() {
            return Ok(CacheOutcome::Skip);
        }
        let document = self.document;
        document.with_object(id, |object| {
            let Object::Stream(stream) = object else {
                return Ok(CacheOutcome::Skip);
            };
            let dict = stream.dict();
            if dict.get(b"Subtype").and_then(Object::as_name) != Some(b"Image")
                || dict.get(b"OC").is_some()
                || matches!(dict.get(b"ImageMask"), Some(Object::Reference(_)))
                || matches!(dict.get(b"ImageMask"), Some(Object::Boolean(true)))
            {
                return Ok(CacheOutcome::Skip);
            }
            if !cache_allows_fallback(dict, colour.has_cmyk_fallback()) {
                return Ok(CacheOutcome::Skip);
            }
            let dimension = |key: &[u8]| {
                dict.get(key)
                    .and_then(Object::as_integer)
                    .and_then(|value| u32::try_from(value).ok())
            };
            let (Some(width), Some(height)) = (dimension(b"Width"), dimension(b"Height")) else {
                return Ok(CacheOutcome::Skip);
            };
            if width == 0 || height == 0 || width.max(height) <= IMAGE_CACHE_MIN_DIM {
                return Ok(CacheOutcome::Skip);
            }
            let native = (width, height);
            let need = target.unwrap_or(native);
            if let Some(image) = cache.borrow_mut().get(id, need, native) {
                return Ok(CacheOutcome::Ready(image, need, native));
            }
            if has_indirect(dict) {
                return Ok(CacheOutcome::Miss(native, need));
            }
            match decode_cached(document, stream, id, &cache, native, need) {
                Ok(image) => Ok(CacheOutcome::Ready(image, need, native)),
                Err(_) => Ok(CacheOutcome::DecodeError),
            }
        })
    }

    /// Paint through the page's selected image sampling policy.
    pub(super) fn paint_image(&mut self, image: &Image, native: Option<(u32, u32)>) {
        image.paint_with_interpolation(
            self.canvas,
            &self.mask,
            self.state.ctm,
            self.state.fill_alpha,
            self.state.blend,
            None,
            self.image_interpolation,
            native,
        );
    }

    pub(super) fn draw_image(&mut self, name: &[u8]) -> crate::Result<()> {
        let Some(resources) = self.resources.clone() else {
            self.report.note(b"Do");
            return Ok(());
        };
        let resolved_xobjects;
        let xobjects = match resources.get(b"XObject") {
            Some(Object::Dictionary(dict)) => dict,
            Some(value) => {
                resolved_xobjects = resolve(self.document, Some(value))?;
                match &resolved_xobjects {
                    Object::Dictionary(dict) => dict,
                    _ => {
                        self.report.note(b"Do");
                        return Ok(());
                    }
                }
            }
            None => {
                self.report.note(b"Do");
                return Ok(());
            }
        };
        let entry = match xobjects.get(name) {
            Some(entry) => entry,
            None => {
                self.report.note(b"Do");
                return Ok(());
            }
        };
        let object_id = match entry {
            Object::Reference(id) => Some(*id),
            _ => None,
        };
        let target = image_device_target(self.state.ctm, self.canvas);
        let mut colour = None;
        let cache_context = self.cache_context_is_stable(&mut colour);
        if cache_context
            && let Some(id) = object_id
            && let Some((image, dict, native)) = self.small_images.get(&(id, target)).cloned()
            && cache_allows_fallback(&dict, self.cmyk_fallback_active(&mut colour))
        {
            if let Some(oc) = self.oc.as_ref()
                && !oc.allows_xobject(self.document, self.resources.as_deref(), &dict)
            {
                return Ok(());
            }
            self.paint_image(&image, native);
            return Ok(());
        }
        let mut cache_miss = None;
        if let Some(id) = object_id
            && self.image_cache.is_some()
        {
            let colour = colour.get_or_insert_with(|| self.image_colour_context());
            match self.cache_before_stream(id, target, colour)? {
                CacheOutcome::Ready(image, need, native) => {
                    self.paint_cached(image, need, native);
                    return Ok(());
                }
                CacheOutcome::Miss(native, need) => cache_miss = Some((native, need)),
                CacheOutcome::DecodeError => {
                    self.report.note(b"Do");
                    return Ok(());
                }
                CacheOutcome::Skip => {}
            }
        }
        if let Object::Reference(id) = entry
            && self.draw_borrowed_image(*id, target, cache_context, &mut colour)?
        {
            return Ok(());
        }
        let object = resolve(self.document, Some(entry))?;
        let Object::Stream(stream) = object else {
            self.report.note(b"Do");
            return Ok(());
        };
        let subtype = resolve(self.document, stream.dict().get(b"Subtype"))?;
        match subtype.as_name() {
            Some(b"Image") => {
                if let Some(oc) = self.oc.as_ref()
                    && !oc.allows_xobject(self.document, self.resources.as_deref(), stream.dict())
                {
                    return Ok(());
                }
            }
            Some(b"Form") => return self.run_form(&stream),
            _ => {
                self.report.note(b"Do");
                return Ok(());
            }
        }
        let colour = colour.get_or_insert_with(|| self.image_colour_context());
        let remapped = self.remapped_image_stream(&stream, colour)?;
        let stream = match &remapped {
            Some(stream) => stream,
            None => &stream,
        };
        let image_mask = matches!(
            resolve(self.document, stream.dict().get(b"ImageMask"))?,
            Object::Boolean(true)
        );
        if image_mask {
            let native = Image::native_size(self.document, stream);
            match Image::from_image_mask(self.document, stream, target, self.state.fill) {
                Ok(image) => self.paint_image(&image, native),
                Err(_) => self.report.note(b"Do"),
            }
            return Ok(());
        }
        if cache_context
            && cache_allows_fallback(stream.dict(), colour.has_cmyk_fallback())
            && let (Some(cache), Some(id)) = (self.image_cache.clone(), object_id)
        {
            if let Some((native, need)) = cache_miss {
                return self.draw_cached_image(stream, id, &cache, native, Some(need));
            }
            if let Some(native) = Image::native_size(self.document, stream)
                && native.0.max(native.1) > IMAGE_CACHE_MIN_DIM
            {
                return self.draw_cached_image(stream, id, &cache, native, None);
            }
        }
        let native = Image::native_size(self.document, stream);
        // Cap the decode to the device box the image's unit square maps into.
        match Image::from_stream_with_target(
            self.document,
            stream,
            object_id,
            target,
            0,
            colour.cmyk_fallback(),
            self.selected_jpx_cmyk(stream, colour),
        ) {
            Ok(image) => {
                let image = Rc::new(image);
                if cache_context
                    && let Some(id) = object_id
                    && image.width().max(image.height()) <= IMAGE_CACHE_MIN_DIM
                    && self.small_images.len() < 256
                    && cache_allows_fallback(stream.dict(), colour.has_cmyk_fallback())
                {
                    self.small_images.insert(
                        (id, target),
                        (image.clone(), Rc::new(stream.dict().clone()), native),
                    );
                }
                self.paint_image(&image, native);
            }
            Err(_) => self.report.note(b"Do"),
        }
        Ok(())
    }

    /// Paint an inline image (`8.9.7`) through the same decoder as an XObject.
    pub(super) fn draw_inline_image(&mut self, parser: &mut Parser<'_>) -> crate::Result<()> {
        let mut stream = match crate::inline_image::parse_inline_image(
            self.document,
            parser,
            self.resources.as_deref(),
        )? {
            crate::inline_image::InlineOutcome::Image(stream) => stream,
            crate::inline_image::InlineOutcome::Unsupported(note) => {
                self.report.note(note);
                return Ok(());
            }
        };
        let image_mask = matches!(stream.dict().get(b"ImageMask"), Some(Object::Boolean(true)));
        let colour = (stream.dict().get(b"ColorSpace").is_some() || !image_mask)
            .then(|| self.image_colour_context());
        if let Some(colour) = colour.as_ref()
            && colour.needs_remap()
            && let Some(colour_space) = stream.dict().get(b"ColorSpace").cloned()
        {
            let remapped = crate::shading::remap_device_space_with_profiles(
                self.document,
                self.resources.as_deref(),
                &colour_space,
                colour.output_profiles(),
            )?;
            stream.dict_mut().insert(b"ColorSpace".to_vec(), remapped);
        }
        let target = image_device_target(self.state.ctm, self.canvas);
        let native = Image::native_size(self.document, &stream);
        if self.draw_inline_cached(&stream, image_mask, colour.as_ref(), native, target) {
            return Ok(());
        }
        let decoded = if image_mask {
            Image::from_image_mask(self.document, &stream, target, self.state.fill)
        } else {
            Image::from_stream_with_target(
                self.document,
                &stream,
                None,
                target,
                0,
                colour.as_ref().and_then(ImageColourContext::cmyk_fallback),
                colour
                    .as_ref()
                    .and_then(|colour| self.selected_jpx_cmyk(&stream, colour)),
            )
        };
        match decoded {
            Ok(image) => self.paint_image(&image, native),
            Err(_) => self.report.note(b"BI"),
        }
        Ok(())
    }

    /// Paint an image through the cache, decoding the grid the page is drawn at
    /// with the look-ahead on top, and keeping it for later renders. `need` is
    /// present when the borrowed pre-lookup already counted the miss.
    fn draw_cached_image(
        &mut self,
        stream: &pdf2::Stream,
        id: pdf2::ObjectId,
        cache: &SharedImageCache,
        native: (u32, u32),
        need: Option<(u32, u32)>,
    ) -> crate::Result<()> {
        let looked_up = need.is_some();
        let need = need
            .unwrap_or_else(|| image_device_target(self.state.ctm, self.canvas).unwrap_or(native));
        let found = if looked_up {
            None
        } else {
            cache.borrow_mut().get(id, need, native)
        };
        let image = match found {
            Some(image) => image,
            None => match decode_cached(self.document, stream, id, cache, native, need) {
                Ok(image) => image,
                Err(_) => {
                    self.report.note(b"Do");
                    return Ok(());
                }
            },
        };
        self.paint_cached(image, need, native);
        Ok(())
    }

    /// Sample a held grid. A different-scale render blends the neighbourhood
    /// instead of nearest-sampling what the box-filtered decode produced.
    #[inline]
    pub(super) fn paint_cached(&mut self, image: Rc<Image>, need: (u32, u32), native: (u32, u32)) {
        let one_to_one =
            image.width().abs_diff(need.0) <= 1 && image.height().abs_diff(need.1) <= 1;
        let interpolate = (!one_to_one).then_some(true);
        image.paint_with_interpolation(
            self.canvas,
            &self.mask,
            self.state.ctm,
            self.state.fill_alpha,
            self.state.blend,
            interpolate,
            self.image_interpolation,
            Some(native),
        );
    }
}
