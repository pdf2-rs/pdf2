//! Plain Unicode text pages for [`DocumentBuilder`].
//!
//! Arabic and Devanagari use embedded OpenType fonts; other scripts use
//! generated Type 3 fonts from the bundled Unifont table. `/ActualText`
//! preserves the original logical text for extraction, including RTL runs.

use alloc::vec::Vec;

use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId, Stream};
use crate::page::Rect;
use crate::unicode_font::{
    TextLine, build_fonts, needs_unicode, win_ansi_bytes, write_text_line, write_win_ansi_line,
};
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
    /// outside WinAnsi are shaped with bundled Noto OpenType fonts for Arabic
    /// and Devanagari, or drawn with generated Type 3 fonts covering the BMP
    /// and supplementary planes (the bundled GNU Unifont table) for other
    /// scripts, so no caller-provided font is needed. Emoji modifier sequences
    /// remain explicitly refused without a shaped emoji font. Non-WinAnsi lines
    /// carry `/ActualText` with the original text so extraction returns them in
    /// logical order.
    ///
    /// Returns the new page's object number. Invalid coordinates, a
    /// non-positive font size, or text over the reader's text limit is
    /// refused before the builder is changed.
    pub fn add_text_page(&mut self, media_box: Rect, lines: &[TextLine]) -> Result<u32> {
        if !media_box.x0.is_finite()
            || !media_box.y0.is_finite()
            || !media_box.x1.is_finite()
            || !media_box.y1.is_finite()
            || media_box.x1 <= media_box.x0
            || media_box.y1 <= media_box.y0
        {
            return Err(Error::malformed(
                "page media box must be finite and positive",
            ));
        }
        for line in lines {
            if !line.x.is_finite() || !line.y.is_finite() {
                return Err(Error::malformed("text line coordinates must be finite"));
            }
            if !line.font_size.is_finite() || line.font_size <= 0.0 {
                return Err(Error::malformed("text line font size must be positive"));
            }
            crate::caps::check_text(&line.text)?;
        }
        let unicode_line = |line: &TextLine| {
            !line.text.is_empty()
                && (needs_unicode(&line.text) || win_ansi_bytes(&line.text).is_none())
        };
        let texts: Vec<&str> = lines
            .iter()
            .filter(|line| unicode_line(line))
            .map(|line| line.text.as_str())
            .collect();
        let fonts = build_fonts(self, &texts)?;
        let has_win_ansi = lines
            .iter()
            .any(|line| !line.text.is_empty() && !unicode_line(line));
        let mut resources = fonts.resources();
        if has_win_ansi {
            let font = self.ensure_font();
            let mut font_entries = match resources.remove(b"Font") {
                Some(Object::Dictionary(entries)) => entries,
                _ => Dictionary::new(),
            };
            font_entries.insert("F1", Object::reference(ObjectId::new(font, 0)));
            resources.insert("Font", Object::Dictionary(font_entries));
        }
        let mut content = Vec::new();
        for line in lines {
            if line.text.is_empty() {
                continue;
            }
            if unicode_line(line) {
                write_text_line(
                    &mut content,
                    &fonts,
                    &line.text,
                    line.x,
                    line.y,
                    line.font_size,
                    true,
                );
            } else {
                write_win_ansi_line(&mut content, &line.text, line.x, line.y, line.font_size);
            }
        }
        Ok(self.add_page_with_resources(media_box, content, resources))
    }
}
