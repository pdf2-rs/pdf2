//! Authoring push-button form fields with a generated `/AP /N` appearance
//! (§12.7.2, §12.7.4.2).

use alloc::format;

use super::annotation_appearance::{form_stream, helvetica_resources};
use super::form_create::{
    append_field_to_acro_form, check_new_field_name, editable_page, ensure_acro_form, pdf_string,
    push_page_annotation, rect_object, validate_field_name, validate_field_rect,
};
use crate::edit::MutableDocument;
use crate::error::Result;
use crate::form_create::PushButtonSpec;
use crate::object::PdfString;
use crate::object::{Dictionary, Object, ObjectId};
use crate::unicode_font::{GlyphSink, build_fonts, needs_unicode, text_width, write_text_line};

/// WinAnsi codes for a caption with unmapped characters replaced by `?`.
fn caption_bytes(text: &str) -> alloc::vec::Vec<u8> {
    let encoding = crate::encoding::Encoding::win_ansi();
    let mut out = alloc::vec::Vec::with_capacity(text.len());
    for character in text.chars() {
        let mut code = b'?';
        for candidate in 0_u16..=255 {
            #[allow(clippy::cast_possible_truncation)]
            let byte = candidate as u8;
            if encoding.character(byte) == Some(character) {
                code = byte;
                break;
            }
        }
        out.push(code);
    }
    out
}

fn push_content<S: GlyphSink>(
    sink: &mut S,
    width: f64,
    height: f64,
    caption: &str,
) -> Result<(alloc::vec::Vec<u8>, Dictionary)> {
    let font_size = 12.0_f64.min((height * 0.5).max(4.0));
    let mut content = format!(
        "q\n0.86 0.86 0.86 rg\n0 0 {width:.4} {height:.4} re f\n0 0 0 RG\n1 w\n0.5 0.5 {:.4} {:.4} re S\n0 g\n",
        (width - 1.0).max(0.0),
        (height - 1.0).max(0.0)
    )
    .into_bytes();
    if caption.is_empty() {
        content.extend_from_slice(b"Q\n");
        return Ok((content, helvetica_resources()));
    }
    if needs_unicode(caption) {
        let fonts = build_fonts(sink, &[caption])?;
        let text_width = text_width(caption, font_size);
        let x = ((width - text_width) / 2.0).max(2.0);
        let y = ((height - font_size) / 2.0).max(2.0);
        write_text_line(&mut content, &fonts, caption, x, y, font_size, false);
        content.extend_from_slice(b"Q\n");
        return Ok((content, fonts.resources()));
    }
    let text_width = font_size * 0.5 * caption.chars().count() as f64;
    let x = ((width - text_width) / 2.0).max(2.0);
    let y = ((height - font_size) / 2.0).max(2.0);
    content.extend_from_slice(b"BT\n/Helv ");
    content.extend_from_slice(
        format!("{font_size:.4} Tf\n0 g\n1 0 0 1 {x:.4} {y:.4} Tm\n").as_bytes(),
    );
    let string = PdfString::literal(caption_bytes(caption));
    Object::String(string).write_to(&mut content);
    content.extend_from_slice(b" Tj\nET\nQ\n");
    Ok((content, helvetica_resources()))
}

impl MutableDocument {
    /// Add a push-button form field widget to `page_index` (§12.7.4.2).
    ///
    /// The field carries `/FT /Btn` with the Pushbutton flag (`/Ff` bit 17),
    /// `/T`, optional `/TU`, `/MK /CA` caption and a generated `/AP /N`
    /// appearance drawing the caption in Helvetica. It is registered in
    /// `/AcroForm /Fields` and the page `/Annots`; refusals leave the overlay
    /// unchanged.
    pub fn add_push_button_field(
        &mut self,
        page_index: usize,
        rect: crate::Rect,
        spec: &PushButtonSpec,
    ) -> Result<ObjectId> {
        self.atomic(|edit| edit.add_push_button_field_inner(page_index, rect, spec))
    }

    fn add_push_button_field_inner(
        &mut self,
        page_index: usize,
        rect: crate::Rect,
        spec: &PushButtonSpec,
    ) -> Result<ObjectId> {
        let name = validate_field_name(&spec.name)?;
        let rect = validate_field_rect(rect)?;
        if let Some(tooltip) = &spec.tooltip {
            crate::caps::check_text(tooltip)?;
        }
        let caption = spec.caption.as_deref().unwrap_or("");
        crate::caps::check_text(caption)?;
        let (page_id, _page) = editable_page(self, page_index)?;
        let (acro_id, mut acro) = ensure_acro_form(self)?;
        check_new_field_name(self, &acro, &name)?;
        let mut flags = 1 << 16;
        if spec.read_only {
            flags |= 1;
        }
        if spec.required {
            flags |= 2;
        }
        let (width, height) = (rect.width(), rect.height());
        let (content, resources) = push_content(self, width, height, caption)?;
        let appearance = form_stream(width, height, content, resources)?;
        let ap_id = self.try_add_object(Object::Stream(appearance))?;
        let mut mk = Dictionary::new();
        if !caption.is_empty() {
            mk.insert("CA", pdf_string(caption)?);
        }
        let mut dict = Dictionary::new();
        dict.insert("Type", Object::name("Annot"));
        dict.insert("Subtype", Object::name("Widget"));
        dict.insert("FT", Object::name("Btn"));
        dict.insert("T", pdf_string(&name)?);
        dict.insert("Rect", rect_object(rect));
        dict.insert("P", Object::Reference(page_id));
        dict.insert("F", Object::Integer(4));
        dict.insert("Ff", Object::Integer(flags));
        dict.insert("MK", Object::Dictionary(mk));
        let mut ap = Dictionary::new();
        ap.insert("N", Object::Reference(ap_id));
        dict.insert("AP", Object::Dictionary(ap));
        if let Some(tooltip) = &spec.tooltip {
            dict.insert("TU", pdf_string(tooltip)?);
        }
        let field_id = self.try_add_object(Object::Dictionary(dict))?;
        push_page_annotation(self, page_id, field_id)?;
        append_field_to_acro_form(self, acro_id, &mut acro, field_id)?;
        Ok(field_id)
    }
}
