//! Plain Unicode text pages for [`DocumentBuilder`].
//!
//! Each line is drawn with generated Type 3 fonts from the bundled Unifont
//! table; `/ActualText` preserves the original logical text for extraction,
//! including right-to-left runs.

use alloc::vec::Vec;

use crate::error::Result;
use crate::object::{Dictionary, Object, ObjectId, Stream};
use crate::page::Rect;
use crate::unicode_font::{TextLine, build_text_page, validate_text_page};
use crate::writer_support::rect_object;

use super::DocumentBuilder;

impl DocumentBuilder {
    /// Append a page with an explicit resource dictionary and content stream.
    pub(super) fn add_page_with_resources(
        &mut self,
        media_box: Rect,
        content: Vec<u8>,
        resources: Dictionary,
    ) -> u32 {
        let contents = self.add_object(Object::Stream(Stream::new(Dictionary::new(), content)));
        let mut page = Dictionary::new();
        page.insert("Type", Object::name("Page"));
        page.insert("Parent", Object::reference(ObjectId::new(self.pages, 0)));
        page.insert("MediaBox", rect_object(media_box));
        page.insert("Resources", Object::Dictionary(resources));
        page.insert("Contents", Object::reference(ObjectId::new(contents, 0)));
        let number = self.add_object(Object::Dictionary(page));
        let pages_number = self.pages;
        if let Some(Object::Dictionary(pages)) = self.objects.get_mut(&pages_number) {
            let count = match pages.get_mut(b"Kids") {
                Some(Object::Array(kids)) => {
                    kids.push(Object::reference(ObjectId::new(number, 0)));
                    kids.len()
                }
                _ => {
                    pages.insert(
                        "Kids",
                        Object::array([Object::reference(ObjectId::new(number, 0))]),
                    );
                    1
                }
            };
            pages.insert("Count", Object::Integer(count as i64));
        }
        number
    }

    /// Append a page carrying Unicode text lines.
    ///
    /// `media_box` is the page box in points. WinAnsi-only lines use the
    /// built-in Helvetica face (matching [`DocumentBuilder::add_page`]); lines
    /// outside WinAnsi are shaped and drawn with generated Type 3 fonts
    /// covering the BMP and supplementary planes (the bundled GNU Unifont
    /// table), so Cyrillic, Chinese, Arabic, Hindi, emoji and other Unicode
    /// scripts do not need a caller-provided font. Non-WinAnsi lines carry
    /// `/ActualText` with the original text so extraction returns them in
    /// logical order.
    ///
    /// Returns the new page's object number. Invalid coordinates, a
    /// non-positive font size, or text over the reader's text limit is
    /// refused before the builder is changed.
    pub fn add_text_page(&mut self, media_box: Rect, lines: &[TextLine]) -> Result<u32> {
        validate_text_page(media_box, lines)?;
        let (content, resources) = build_text_page(self, lines)?;
        Ok(self.add_page_with_resources(media_box, content, resources))
    }
}
