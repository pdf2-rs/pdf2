//! Type 3 glyph procedures and the per-render decoded-charproc cache.
//!
//! Kept out of `walk.rs` so the content walker stays within the file-length
//! gate; the methods extend the same [`Walker`] type.

use super::*;

/// Most decoded char procedures one page render retains; the least recently
/// used entry is evicted when a page names more distinct streams than this.
pub(super) const MAX_TYPE3_CHARPROCS: usize = 256;

/// Decoded char procedures reused within one render, keyed by the `/CharProcs`
/// stream object they came from.
///
/// Nested walkers of one render (transparency groups, forms, appearances) share
/// the cache through its `Rc`, so a glyph shown again in a nested walk reuses
/// its decoded content too. Only successful decodes are stored: a malformed
/// stream still reports `Tj` on every occurrence, as it did before.
pub(super) struct Type3Cache {
    entries: BTreeMap<pdf2::ObjectId, (Rc<Vec<u8>>, u64)>,
    tick: u64,
}

impl Type3Cache {
    pub(super) fn new() -> Self {
        Self {
            entries: BTreeMap::new(),
            tick: 0,
        }
    }

    fn get(&mut self, id: pdf2::ObjectId) -> Option<Rc<Vec<u8>>> {
        self.tick += 1;
        let (content, last_used) = self.entries.get_mut(&id)?;
        *last_used = self.tick;
        Some(Rc::clone(content))
    }

    fn insert(&mut self, id: pdf2::ObjectId, content: Rc<Vec<u8>>) {
        self.tick += 1;
        if !self.entries.contains_key(&id) && self.entries.len() >= MAX_TYPE3_CHARPROCS {
            let oldest = self
                .entries
                .iter()
                .min_by_key(|(_, (_, last_used))| *last_used)
                .map(|(id, _)| *id);
            if let Some(oldest) = oldest {
                self.entries.remove(&oldest);
            }
        }
        self.entries.insert(id, (content, self.tick));
    }
}

impl Walker<'_> {
    /// Run one Type 3 glyph's content stream in glyph space (9.6.5).
    ///
    /// The char procedure paints in glyph space, so it is placed by
    /// `/FontMatrix`, then the text rendering matrix — which is why the font
    /// matrix is the *first* factor. The glyph's own state is isolated: colour,
    /// width and clip a char procedure sets belong to that glyph.
    ///
    /// Each glyph occurrence used to clone and decode its charprocs stream; now
    /// the decoded content is held for the render and reused. The cache borrow
    /// is released before the recursive [`Walker::run`] so a glyph that shows
    /// more text in the same font can consult and fill the cache itself.
    pub(super) fn run_type3_glyph(&mut self, type3: &Type3Font, code: u8) -> crate::Result<()> {
        let Some(name) = type3.names.get(usize::from(code)).and_then(Option::as_ref) else {
            return Ok(());
        };
        // A char procedure with no glyph name in `/CharProcs` draws nothing.
        let Some(entry) = type3.char_procs.get(name) else {
            return Ok(());
        };
        let Object::Reference(id) = *entry else {
            return Ok(());
        };
        let cached = self.type3_cache.borrow_mut().get(id);
        let content = if let Some(content) = cached {
            content
        } else {
            let Ok(stream) = self.document.get_object(id) else {
                return Ok(());
            };
            let Object::Stream(stream) = stream else {
                return Ok(());
            };
            let content = match self.document.decode_stream(&stream) {
                Ok(content) => Rc::new(content),
                Err(_) => {
                    self.report.note(b"Tj");
                    return Ok(());
                }
            };
            self.type3_cache
                .borrow_mut()
                .insert(id, Rc::clone(&content));
            content
        };
        if self.form_depth >= MAX_FORM_DEPTH {
            // `ContentStreamCycleType3insideType3.pdf` is exactly this: a glyph
            // whose procedure shows more text in the same font.
            self.report.note(b"Tj");
            return Ok(());
        }
        // ISO 32000-2 9.3.6: Type 3 text renders nothing in modes 3 and 7.
        // Every other mode runs the glyph description; modes 4–7 add no clip.
        if matches!(self.state.text_mode, 3 | 7) {
            return Ok(());
        }

        let scale = Matrix::new(
            self.state.font_size * self.state.horizontal_scale,
            0.0,
            0.0,
            self.state.font_size,
            0.0,
            self.state.rise,
        );
        let glyph_ctm = type3
            .font_matrix
            .multiply(scale)
            .multiply(self.state.text_matrix)
            .multiply(self.state.ctm);

        let saved_state = self.state.clone();
        let saved_mask = self.mask.clone();
        let saved_resources = self.resources.clone();
        let saved_path = core::mem::replace(&mut self.path, ContentPath::new());

        // Type 3 keeps its explicit inherited-paint contract: a char procedure
        // receives the parent's pattern, with glyph_ctm as its content CTM.
        // Outline-run batching deliberately does not apply to these glyphs.
        self.state.ctm = glyph_ctm;
        // The procedure's own text runs in *its* scope, not in this font's:
        // `d0`/`d1` and any `Tf` inside belong to the glyph.
        self.state.font = None;
        self.state.type3 = None;
        self.state.cid = None;
        self.state.widths = None;
        self.resources = type3.resources.clone();
        self.form_depth += 1;
        let result = self.run(&content);
        self.form_depth -= 1;

        self.state = saved_state;
        self.mask = saved_mask;
        self.resources = saved_resources;
        self.path = saved_path;
        result
    }
}
