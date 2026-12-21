//! Per-font memoisation of a simple font's glyph and its local bounds.

use crate::font::{Cache, Font, Glyph, GlyphCache};
use pdf2::Encoding;
use std::cell::RefCell;
use std::rc::Rc;

thread_local! {
    /// Bundled standard-14 faces never change, so their parsed glyph outlines
    /// are reused across pages and renders on this thread. Keyed by face and
    /// encoding because the code → glyph map depends on the encoding.
    static BASE14: RefCell<Vec<(u8, Encoding, GlyphCache)>> = const { RefCell::new(Vec::new()) };
}

/// The shared glyph cache for one bundled standard-14 face and encoding.
///
/// A linear scan avoids hashing and cloning the 256-entry encoding on every
/// page: there are usually one or two encodings per face. Bounded to 32 entries
/// so a document carrying many distinct `/Differences` encodings cannot grow
/// the thread-local cache without limit.
pub(crate) fn base14_cache(face: usize, encoding: &Encoding) -> GlyphCache {
    let face = face as u8;
    BASE14.with(|caches| {
        let mut caches = caches.borrow_mut();
        if let Some((_, _, cache)) = caches
            .iter()
            .find(|(stored_face, stored, _)| *stored_face == face && stored == encoding)
        {
            return Rc::clone(cache);
        }
        if caches.len() >= 32 {
            caches.clear();
        }
        let cache = Rc::new(RefCell::new(Cache::default()));
        caches.push((face, encoding.clone(), Rc::clone(&cache)));
        cache
    })
}

impl Font {
    /// A simple font's glyph for `code` and its local outline bounds, both
    /// memoised in the font's shared cache: a page resolves the same code on
    /// every line, so the encoding lookup, the `cmap` lookup and the contour
    /// fold are paid once per code, not once per glyph occurrence.
    pub(crate) fn glyph_with_bounds(&self, code: u8) -> Option<(Rc<Glyph>, [f64; 4])> {
        let cache = match self {
            Self::Base14 { cache, .. } | Self::Cff { cache, .. } | Self::TrueType { cache, .. } => {
                Some(cache)
            }
            Self::Builtin { .. } | Self::Type1 { .. } => None,
        };
        if let Some(cache) = cache
            && let Some(found) = cache.borrow().codes.get(&code).cloned()
        {
            return Some(found);
        }
        let glyph = self.glyph_shared(code)?;
        let bounds = crate::glyph_bounds::local(&glyph.contours);
        if let Some(cache) = cache {
            cache
                .borrow_mut()
                .codes
                .insert(code, (Rc::clone(&glyph), bounds));
        }
        Some((glyph, bounds))
    }
}
