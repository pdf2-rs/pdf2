//! Borrowed decoding of direct-dictionary image XObjects.
//!
//! Split from `walk_image.rs` so the content walker stays within the
//! file-length gate; the method extends the same [`Walker`] type.

use super::super::colour::ImageColourContext;
use super::super::*;
use super::{cache_allows_fallback, has_indirect};

impl Walker<'_> {
    /// Paint a direct-dictionary image XObject without cloning its stream.
    ///
    /// A `/Do` naming a stream whose dictionary holds no indirect entries can
    /// be decoded while the object cache lends it: the stream's dictionary and
    /// compressed payload are never cloned. Returns `Ok(false)` when the normal
    /// owned path must handle the image — indirect dictionary entries, forms,
    /// optional content, image masks, remapping, a colour space selected from
    /// resources, or anything else that fetches objects during resolution.
    pub(super) fn draw_borrowed_image(
        &mut self,
        id: pdf2::ObjectId,
        target: Option<(u32, u32)>,
        cache_context: bool,
        colour: &mut Option<ImageColourContext>,
    ) -> crate::Result<bool> {
        enum Check {
            Ready,
            Fallback,
            NotImage,
        }
        let document = self.document;
        let check = document.with_object(id, |object| {
            let Object::Stream(stream) = object else {
                return Ok(Check::NotImage);
            };
            let dict = stream.dict();
            if has_indirect(dict) {
                return Ok(Check::Fallback);
            }
            match dict.get(b"Subtype").and_then(Object::as_name) {
                Some(b"Image") => {}
                Some(b"Form") => return Ok(Check::Fallback),
                _ => return Ok(Check::NotImage),
            }
            if dict.get(b"OC").is_some()
                || matches!(dict.get(b"ImageMask"), Some(Object::Boolean(true)))
            {
                return Ok(Check::Fallback);
            }
            #[cfg(feature = "icc-default-cmyk")]
            if crate::image::is_jpx(dict) {
                return Ok(Check::Fallback);
            }
            Ok(Check::Ready)
        })?;
        match check {
            Check::Fallback => return Ok(false),
            Check::NotImage => {
                self.report.note(b"Do");
                return Ok(true);
            }
            Check::Ready => {}
        }
        let colour = colour.get_or_insert_with(|| self.image_colour_context());
        if colour.needs_remap() {
            return Ok(false);
        }
        let fallback = colour.cmyk_fallback();
        let fallback_active = colour.has_cmyk_fallback();
        let small_room = self.small_images.len() < 256;
        enum Decoded {
            Failed,
            Image(Image, Option<(u32, u32)>, Option<Dictionary>),
        }
        let decoded = document.with_object(id, |object| {
            let Object::Stream(stream) = object else {
                return Ok(Decoded::Failed);
            };
            let dict = stream.dict();
            let native = Image::native_size(document, stream);
            match Image::from_stream_with_target(
                document,
                stream,
                Some(id),
                target,
                0,
                fallback,
                None,
            ) {
                Ok(image) => {
                    let small = cache_context
                        && image.width().max(image.height()) <= IMAGE_CACHE_MIN_DIM
                        && small_room
                        && cache_allows_fallback(dict, fallback_active);
                    Ok(Decoded::Image(image, native, small.then(|| dict.clone())))
                }
                Err(_) => Ok(Decoded::Failed),
            }
        })?;
        match decoded {
            Decoded::Failed => {
                self.report.note(b"Do");
            }
            Decoded::Image(image, native, small_dict) => {
                let image = Rc::new(image);
                if let Some(dict) = small_dict {
                    self.small_images
                        .insert((id, target), (image.clone(), Rc::new(dict), native));
                }
                self.paint_image(&image, native);
            }
        }
        Ok(true)
    }
}
