//! The walker's inline-image cache path: a large inline image is decoded once
//! per content key and device box and held for later renders, exactly as an
//! XObject is.

use super::colour::ImageColourContext;
use super::image_ops::cache_allows_fallback;
use super::*;
use crate::image::{IMAGE_CACHE_MIN_DIM, Image};
use crate::inline_cache::InlineImageKey;

impl Walker<'_> {
    /// Paint an inline image through the decoded-image cache when it is large
    /// enough to be worth holding and its decode is independent of the colour
    /// context. Returns whether it painted (or reported) the image.
    pub(super) fn draw_inline_cached(
        &mut self,
        stream: &pdf2::Stream,
        image_mask: bool,
        colour: Option<&ImageColourContext>,
        native: Option<(u32, u32)>,
        target: Option<(u32, u32)>,
    ) -> bool {
        let (Some(cache), Some(native), Some(colour)) = (self.image_cache.clone(), native, colour)
        else {
            return false;
        };
        if image_mask
            || colour.needs_remap()
            || native.0.max(native.1) <= IMAGE_CACHE_MIN_DIM
            || !cache_allows_fallback(stream.dict(), colour.has_cmyk_fallback())
        {
            return false;
        }
        // The decoder clamps the box to the image's own size, so every box at
        // or past native shares one entry.
        let target = target.unwrap_or(native);
        let target = (target.0.min(native.0), target.1.min(native.1));
        let key = InlineImageKey::of(stream, target);
        let image = {
            let mut cache = cache.borrow_mut();
            if let Some(image) = cache.inline.get(key) {
                image
            } else {
                match Image::from_stream_with_target(
                    self.document,
                    stream,
                    None,
                    Some(target),
                    0,
                    colour.cmyk_fallback(),
                    self.selected_jpx_cmyk(stream, colour),
                ) {
                    Ok(image) => {
                        let image = Rc::new(image);
                        cache.inline.insert(key, Rc::clone(&image));
                        image
                    }
                    Err(_) => {
                        self.report.note(b"BI");
                        return true;
                    }
                }
            }
        };
        self.paint_image(&image, Some(native));
        true
    }
}
