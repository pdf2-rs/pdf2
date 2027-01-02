//! Bounded per-page glyph cache for the wasm document handle.

use std::collections::BTreeMap;
use std::rc::Rc;

/// Pages kept in the wasm glyph cache.
pub(crate) const MAX_GLYPH_CACHE_PAGES: usize = 16;

/// Insert `page`'s glyphs, evicting the lowest page index when the cache is
/// full. The demo reads a few pages at a time; a long document must not grow
/// the cache without limit.
pub(crate) fn retain<T>(glyphs: &mut BTreeMap<usize, Rc<T>>, page: usize, entry: Rc<T>) {
    glyphs.insert(page, Rc::clone(&entry));
    while glyphs.len() > MAX_GLYPH_CACHE_PAGES
        && let Some(first) = glyphs.keys().next().copied()
    {
        glyphs.remove(&first);
    }
}
