//! Per-font memoisation of a simple font's glyph and its local bounds.

use crate::font::{Font, Glyph};
use std::rc::Rc;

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
