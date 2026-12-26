//! Per-font memoisation of a simple font's glyph and its local bounds.

use crate::font::{Cache, Font, Glyph, GlyphCache};
use pdf2::Encoding;
use std::cell::RefCell;
use std::rc::Rc;

/// The embedded program reader used at a font file entry.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum EmbeddedKind {
    /// `/FontFile3`, or a CID font's program, dispatched by its signature.
    OpenType,
    /// A simple font's `/FontFile2`, which must be TrueType.
    TrueType,
    /// A simple font's PostScript `/FontFile`.
    Type1,
}

struct EmbeddedKey {
    kind: EmbeddedKind,
    encoding: Encoding,
    symbolic: bool,
    data: Vec<u8>,
}

struct EmbeddedEntry {
    key: EmbeddedKey,
    font: Rc<Font>,
}

struct EmbeddedCache {
    entries: Vec<EmbeddedEntry>,
    bytes: usize,
}

impl EmbeddedCache {
    const fn new() -> Self {
        Self {
            entries: Vec::new(),
            bytes: 0,
        }
    }

    fn clear(&mut self) {
        self.entries.clear();
        self.bytes = 0;
    }
}

const MAX_EMBEDDED_FONTS: usize = 16;
const MAX_EMBEDDED_BYTES: usize = 8 << 20;

thread_local! {
    /// Bundled standard-14 faces never change, so their parsed glyph outlines
    /// are reused across pages and renders on this thread. Keyed by face and
    /// encoding because the code → glyph map depends on the encoding.
    static BASE14: RefCell<Vec<(u8, Encoding, GlyphCache)>> = const { RefCell::new(Vec::new()) };
    /// Parsed embedded programs and their glyph caches, shared by repeated
    /// renders. Full program bytes and encoding in the key prevent accidental
    /// reuse across unrelated documents that reuse object numbers.
    static EMBEDDED: RefCell<EmbeddedCache> = const { RefCell::new(EmbeddedCache::new()) };
}

/// Reuse a parsed embedded font and its glyph cache. The decoded program is
/// still read by the caller, but outline parsing and every memoised glyph are
/// skipped on a hit. Sixteen entries and 8 MiB of key bytes bound the cache;
/// oversized programs are returned without being retained.
pub(crate) fn embedded_font(
    kind: EmbeddedKind,
    encoding: &Encoding,
    data: Vec<u8>,
    symbolic: bool,
) -> Option<Rc<Font>> {
    EMBEDDED.with(|cache| {
        let mut cache = cache.borrow_mut();
        if let Some(entry) = cache.entries.iter().find(|entry| {
            entry.key.kind == kind
                && &entry.key.encoding == encoding
                && entry.key.symbolic == symbolic
                && entry.key.data.as_slice() == data.as_slice()
        }) {
            return Some(Rc::clone(&entry.font));
        }
        let parsed = match kind {
            EmbeddedKind::OpenType => {
                crate::font_program::open_type(encoding.clone(), data.clone(), symbolic)
            }
            EmbeddedKind::TrueType => {
                Font::true_type_with_symbolic(encoding.clone(), data.clone(), symbolic)
            }
            EmbeddedKind::Type1 => crate::type1::Program::parse(&data)
                .and_then(|program| Font::type1(encoding.clone(), program)),
        }?;
        let font = Rc::new(parsed);
        if data.len() <= MAX_EMBEDDED_BYTES {
            if cache.entries.len() >= MAX_EMBEDDED_FONTS
                || cache.bytes.saturating_add(data.len()) > MAX_EMBEDDED_BYTES
            {
                cache.clear();
            }
            cache.bytes += data.len();
            cache.entries.push(EmbeddedEntry {
                key: EmbeddedKey {
                    kind,
                    encoding: encoding.clone(),
                    symbolic,
                    data,
                },
                font: Rc::clone(&font),
            });
        }
        Some(font)
    })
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_fonts_and_their_glyph_caches_are_shared() {
        let data = include_bytes!("data/liberation/Pdf2Sans-Regular.ttf").to_vec();
        let first = embedded_font(
            EmbeddedKind::TrueType,
            &Encoding::standard(),
            data.clone(),
            false,
        )
        .expect("first parse");
        let second = embedded_font(EmbeddedKind::TrueType, &Encoding::standard(), data, false)
            .expect("cached parse");
        assert!(Rc::ptr_eq(&first, &second));
        let first_glyph = first.glyph_with_bounds(b'A').expect("first glyph");
        let second_glyph = second.glyph_with_bounds(b'A').expect("cached glyph");
        assert!(Rc::ptr_eq(&first_glyph.0, &second_glyph.0));
        EMBEDDED.with(|cache| cache.borrow_mut().clear());
    }

    #[test]
    fn embedded_cache_keys_include_encoding_and_program_bytes() {
        let data = include_bytes!("data/liberation/Pdf2Sans-Regular.ttf").to_vec();
        let standard = embedded_font(
            EmbeddedKind::TrueType,
            &Encoding::standard(),
            data.clone(),
            false,
        )
        .expect("standard encoding");
        let win_ansi = embedded_font(EmbeddedKind::TrueType, &Encoding::win_ansi(), data, false)
            .expect("WinAnsi encoding");
        assert!(!Rc::ptr_eq(&standard, &win_ansi));
        let bold = embedded_font(
            EmbeddedKind::TrueType,
            &Encoding::standard(),
            include_bytes!("data/liberation/Pdf2Sans-Bold.ttf").to_vec(),
            false,
        )
        .expect("different program");
        assert!(!Rc::ptr_eq(&standard, &bold));
        EMBEDDED.with(|cache| cache.borrow_mut().clear());
    }

    #[test]
    fn embedded_cache_keys_include_symbolic_flags() {
        let data = include_bytes!("data/liberation/Pdf2Sans-Regular.ttf").to_vec();
        let plain = embedded_font(
            EmbeddedKind::TrueType,
            &Encoding::standard(),
            data.clone(),
            false,
        )
        .expect("non-symbolic parse");
        let symbolic = embedded_font(
            EmbeddedKind::TrueType,
            &Encoding::standard(),
            data.clone(),
            true,
        )
        .expect("symbolic parse");
        let plain_again = embedded_font(EmbeddedKind::TrueType, &Encoding::standard(), data, false)
            .expect("cached non-symbolic parse");
        assert!(!Rc::ptr_eq(&plain, &symbolic));
        assert!(Rc::ptr_eq(&plain, &plain_again));
        EMBEDDED.with(|cache| cache.borrow_mut().clear());
    }
}
