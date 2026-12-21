//! Generated `/AP /N` Form XObject appearances for text and choice fields.
//!
//! A field's `/DA` names the font and size, falling back to Helvetica 12 when
//! it is absent or malformed; the widget's `/Rect` becomes the `/BBox` and
//! `/MK` background/border paint if present. Content uses PDF string escaping
//! through the object writer and wraps multi-line text and multi-select
//! choices at the widget width.

use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use crate::document::ObjectSource;
use crate::document_edit::annotation_appearance::form_stream;
use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::forms::{Field, FieldKind};
use crate::object::{Dictionary, Object, PdfString};

const FF_MULTILINE: i64 = 1 << 12;
const FF_COMB: i64 = 1 << 24;
const DEFAULT_DA: &str = "/Helv 12 Tf 0 g";

impl MutableDocument {
    /// Regenerate a text or single-choice field's appearance from one value.
    /// Returns `false` when the field shape cannot be drawn so the caller can
    /// keep the `/NeedAppearances` hand-off.
    pub(crate) fn regenerate_text_appearance(
        &mut self,
        field: &Field,
        value: &str,
    ) -> Result<bool> {
        let displays = match field.kind {
            FieldKind::Text => vec![String::from(value)],
            FieldKind::Choice => match self.choice_display(field, value)? {
                Some(display) => vec![display],
                None => return Ok(false),
            },
            _ => return Ok(false),
        };
        self.paint_field_appearance(field, &displays)
    }

    /// Regenerate a choice field's appearance from its selected export values.
    pub(crate) fn regenerate_choice_appearance(
        &mut self,
        field: &Field,
        selected: &[String],
    ) -> Result<bool> {
        if field.kind != FieldKind::Choice {
            return Ok(false);
        }
        let mut displays = Vec::with_capacity(selected.len());
        for value in selected {
            match self.choice_display(field, value)? {
                Some(display) => displays.push(display),
                None => return Ok(false),
            }
        }
        self.paint_field_appearance(field, &displays)
    }

    fn paint_field_appearance(&mut self, field: &Field, displays: &[String]) -> Result<bool> {
        self.atomic(|edit| edit.paint_field_appearance_inner(field, displays))
    }

    fn paint_field_appearance_inner(&mut self, field: &Field, displays: &[String]) -> Result<bool> {
        if !matches!(field.kind, FieldKind::Text | FieldKind::Choice) {
            return Ok(false);
        }
        let masked: Vec<String>;
        let displays: &[String] = if field.kind == FieldKind::Text && field.is_password() {
            masked = displays
                .iter()
                .map(|display| mask_password(display))
                .collect();
            &masked
        } else {
            displays
        };
        let comb = field.kind == FieldKind::Text && field.flags & FF_COMB != 0;
        let multiline = field.kind == FieldKind::Text && field.flags & FF_MULTILINE != 0;
        let max_len = if comb {
            match self.field_max_len(field)? {
                Some(max_len) => max_len,
                None => return Ok(false),
            }
        } else {
            0
        };
        let (da, font_name, parsed_size) =
            default_appearance_parts(field.default_appearance.as_deref());
        let auto_size = parsed_size <= 0.0;
        let font_resources = self.form_font_resources(&font_name)?;
        let widgets: Vec<&crate::forms::Widget> = field
            .widgets
            .iter()
            .filter(|widget| {
                widget.id.is_some() && widget.rect.width() > 0.0 && widget.rect.height() > 0.0
            })
            .collect();
        if widgets.is_empty() {
            return Ok(false);
        }
        let width_factor = if font_name.contains("Cour") {
            0.6
        } else if font_name.contains("Time") {
            0.45
        } else {
            0.5
        };
        for widget in widgets {
            let widget_id = widget.id.expect("filtered to ids");
            let width = widget.rect.width();
            let height = widget.rect.height();
            let mut widget_dict = self
                .get_object(widget_id)?
                .as_dict()
                .cloned()
                .ok_or_else(|| Error::form("a widget is not a dictionary"))?;
            let font_size = if auto_size {
                (height * 0.66).clamp(4.0, 18.0)
            } else {
                parsed_size
            };
            let widget_da = if auto_size {
                auto_size_da(field.default_appearance.as_deref(), &font_name, font_size)
            } else {
                da.clone()
            };
            let mk = match widget_dict.get(b"MK") {
                Some(value) => match self.resolve(Some(value))? {
                    Some(Object::Dictionary(dict)) => Some(dict),
                    _ => None,
                },
                None => None,
            };
            let mut content = Vec::new();
            if let Some(mk) = &mk {
                if let Some(background) = mk_color(self, mk, b"BG")? {
                    content.extend_from_slice(
                        format!(
                            "q\n{} rg\n0 0 {:.4} {:.4} re f\nQ\n",
                            rgb(background),
                            width,
                            height
                        )
                        .as_bytes(),
                    );
                }
                if let Some(border_color) = mk_color(self, mk, b"BC")? {
                    let stroke = border_width(self, &widget_dict)?;
                    let stroke = if stroke <= 0.0 { 1.0 } else { stroke };
                    let inset = stroke / 2.0;
                    if inset * 2.0 < width.min(height) {
                        content.extend_from_slice(
                            format!(
                                "q\n{} RG\n{:.4} w\n{:.4} {:.4} {:.4} {:.4} re\nS\nQ\n",
                                rgb(border_color),
                                stroke,
                                inset,
                                inset,
                                width - 2.0 * inset,
                                height - 2.0 * inset
                            )
                            .as_bytes(),
                        );
                    }
                }
            }
            let mut placements: Vec<(f64, f64, String)> = Vec::new();
            if comb {
                let display = displays.first().map_or("", String::as_str);
                let cell = width / max_len as f64;
                let char_width = font_size * width_factor;
                let y = ((height - font_size) / 2.0).max(2.0);
                for (index, ch) in display.chars().take(max_len).enumerate() {
                    let x = index as f64 * cell + ((cell - char_width) / 2.0).max(0.5);
                    placements.push((x, y, String::from(ch)));
                }
            } else if multiline || displays.len() > 1 {
                let usable = (width - 4.0).max(1.0);
                let char_width = (font_size * width_factor).max(0.1);
                let max_chars = ((usable / char_width) as usize).max(1);
                let leading = font_size * 1.2;
                let mut line_index = 0usize;
                for display in displays {
                    for line in wrap_text(display, max_chars) {
                        let y = height - 2.0 - font_size - line_index as f64 * leading;
                        if y < 0.0 {
                            break;
                        }
                        let line_width = char_width * line.chars().count() as f64;
                        let x = match field.quadding {
                            1 => ((width - line_width) / 2.0).max(2.0),
                            2 => (width - line_width - 2.0).max(2.0),
                            _ => 2.0,
                        };
                        placements.push((x, y, line));
                        line_index += 1;
                    }
                }
            } else {
                let display = displays.first().map_or("", String::as_str);
                let text_width = font_size * width_factor * display.chars().count() as f64;
                let x = match field.quadding {
                    1 => ((width - text_width) / 2.0).max(2.0),
                    2 => (width - text_width - 2.0).max(2.0),
                    _ => 2.0,
                };
                let y = ((height - font_size) / 2.0).max(2.0);
                placements.push((x, y, String::from(display)));
            }
            content.extend_from_slice(b"/Tx BMC\nq\nBT\n");
            content.extend_from_slice(widget_da.as_bytes());
            content.push(b'\n');
            for (x, y, text) in placements {
                if text.is_empty() {
                    continue;
                }
                let mut string = PdfString::literal(Vec::new());
                string.set_text_value(&text);
                content.extend_from_slice(format!("1 0 0 1 {x:.3} {y:.3} Tm\n").as_bytes());
                Object::String(string).write_to(&mut content);
                content.extend_from_slice(b" Tj\n");
            }
            content.extend_from_slice(b"ET\nQ\nEMC\n");
            let stream = form_stream(width, height, content, font_resources.clone())?;
            let stream_id = self.add_object(Object::Stream(stream));
            let mut ap = match widget_dict.get(b"AP") {
                Some(Object::Dictionary(dict)) => dict.clone(),
                Some(reference) => match self.resolve(Some(reference))? {
                    Some(Object::Dictionary(dict)) => dict,
                    _ => Dictionary::new(),
                },
                None => Dictionary::new(),
            };
            ap.insert("N", Object::Reference(stream_id));
            widget_dict.insert("AP", Object::Dictionary(ap));
            self.set_object(widget_id, Object::Dictionary(widget_dict));
        }
        Ok(true)
    }

    fn field_max_len(&self, field: &Field) -> Result<Option<usize>> {
        let mut dictionaries = Vec::new();
        if let Some(id) = field.write_id()
            && let Some(dict) = self.get_object(id)?.as_dict()
        {
            dictionaries.push(dict.clone());
        }
        for widget in &field.widgets {
            if let Some(id) = widget.id
                && let Some(dict) = self.get_object(id)?.as_dict()
            {
                dictionaries.push(dict.clone());
                continue;
            }
            dictionaries.push(widget.dict.clone());
        }
        for dict in dictionaries {
            if let Some(value) = dict.get(b"MaxLen")
                && let Some(Object::Integer(value)) = self.resolve(Some(value))?
                && let Ok(value) = usize::try_from(value)
                && value > 0
                && value <= 4096
            {
                return Ok(Some(value));
            }
        }
        Ok(None)
    }

    fn form_font_resources(&self, font_name: &str) -> Result<Dictionary> {
        let font = match self.dr_font(font_name)? {
            Some(font) => font,
            None => helvetica_font(),
        };
        let mut fonts = Dictionary::new();
        fonts.insert(font_name.as_bytes().to_vec(), font);
        let mut resources = Dictionary::new();
        resources.insert("Font", Object::Dictionary(fonts));
        Ok(resources)
    }

    fn dr_font(&self, font_name: &str) -> Result<Option<Object>> {
        let Ok(acro_id) = self.acro_form_id() else {
            return Ok(None);
        };
        let Some(acro) = self.get_object(acro_id)?.as_dict().cloned() else {
            return Ok(None);
        };
        let Some(dr_entry) = acro.get(b"DR") else {
            return Ok(None);
        };
        let Some(Object::Dictionary(resources)) = self.resolve(Some(dr_entry))? else {
            return Ok(None);
        };
        let Some(font_entry) = resources.get(b"Font") else {
            return Ok(None);
        };
        let Some(Object::Dictionary(fonts)) = self.resolve(Some(font_entry))? else {
            return Ok(None);
        };
        Ok(match fonts.get(font_name.as_bytes()) {
            Some(Object::Null) | None => None,
            Some(font) => Some(font.clone()),
        })
    }
}

fn helvetica_font() -> Object {
    let mut font = Dictionary::new();
    font.insert("Type", Object::name("Font"));
    font.insert("Subtype", Object::name("Type1"));
    font.insert("BaseFont", Object::name("Helvetica"));
    font.insert("Encoding", Object::name("WinAnsiEncoding"));
    Object::Dictionary(font)
}

fn rgb(color: [f64; 3]) -> String {
    format!("{:.4} {:.4} {:.4}", color[0], color[1], color[2])
}

fn component(source: &MutableDocument, value: &Object) -> Result<Option<f64>> {
    Ok(match source.resolve(Some(value))? {
        Some(Object::Real(value)) if value.is_finite() => Some(value.clamp(0.0, 1.0)),
        Some(Object::Integer(value)) => Some((value as f64).clamp(0.0, 1.0)),
        _ => None,
    })
}

fn mk_color(source: &MutableDocument, dict: &Dictionary, key: &[u8]) -> Result<Option<[f64; 3]>> {
    let Some(value) = dict.get(key) else {
        return Ok(None);
    };
    let Some(Object::Array(items)) = source.resolve(Some(value))? else {
        return Ok(None);
    };
    let mut components = Vec::with_capacity(items.len());
    for item in items {
        match component(source, &item)? {
            Some(value) => components.push(value),
            None => return Ok(None),
        }
    }
    Ok(match components.as_slice() {
        [gray] => Some([*gray, *gray, *gray]),
        [red, green, blue] => Some([*red, *green, *blue]),
        [cyan, magenta, yellow, black] => Some([
            (1.0 - cyan) * (1.0 - black),
            (1.0 - magenta) * (1.0 - black),
            (1.0 - yellow) * (1.0 - black),
        ]),
        _ => None,
    })
}

fn border_width(source: &MutableDocument, dict: &Dictionary) -> Result<f64> {
    if let Some(bs) = dict.get(b"BS")
        && let Some(Object::Dictionary(bs)) = source.resolve(Some(bs))?
        && let Some(value) = bs.get(b"W")
        && let Some(width) = component_width(source, value)?
    {
        return Ok(width);
    }
    if let Some(border) = dict.get(b"Border")
        && let Some(Object::Array(items)) = source.resolve(Some(border))?
        && items.len() >= 3
        && let Some(width) = component_width(source, &items[2])?
    {
        return Ok(width);
    }
    Ok(0.0)
}

fn component_width(source: &MutableDocument, value: &Object) -> Result<Option<f64>> {
    Ok(match source.resolve(Some(value))? {
        Some(Object::Real(value)) if value.is_finite() && value >= 0.0 => Some(value),
        Some(Object::Integer(value)) if value >= 0 => Some(value as f64),
        _ => None,
    })
}

fn default_appearance_parts(da: Option<&str>) -> (String, String, f64) {
    if let Some(text) = da
        && let Some((font_name, font_size)) = parse_default_appearance(text)
    {
        return (String::from(text), font_name, font_size);
    }
    (String::from(DEFAULT_DA), String::from("Helv"), 12.0)
}

/// Wrap a multi-line field value into lines no longer than `max_chars`,
/// preserving explicit newlines and splitting words only when a single word
/// exceeds the width.
fn wrap_text(text: &str, max_chars: usize) -> Vec<String> {
    let mut lines = Vec::new();
    if max_chars == 0 {
        return lines;
    }
    for paragraph in text.split('\n') {
        let paragraph = paragraph.strip_suffix('\r').unwrap_or(paragraph);
        let mut current = String::new();
        for word in paragraph.split(' ') {
            let separator = usize::from(!current.is_empty());
            let need = current.chars().count() + separator + word.chars().count();
            if need <= max_chars {
                if separator == 1 {
                    current.push(' ');
                }
                current.push_str(word);
                continue;
            }
            if !current.is_empty() {
                lines.push(core::mem::take(&mut current));
            }
            let mut count = 0;
            for ch in word.chars() {
                if count == max_chars {
                    lines.push(core::mem::take(&mut current));
                    count = 0;
                }
                current.push(ch);
                count += 1;
            }
        }
        lines.push(current);
    }
    lines
}

/// Read the font resource name and size from a `/DA` default appearance
/// string (12.7.3.3): the first `<name> <size> Tf` triple.
fn parse_default_appearance(da: &str) -> Option<(String, f64)> {
    let tokens: Vec<&str> = da.split_whitespace().collect();
    for triple in tokens.windows(3) {
        if triple[2] == "Tf" {
            let Some(name) = triple[0].strip_prefix('/') else {
                continue;
            };
            if name.is_empty() {
                continue;
            }
            let Ok(size) = triple[1].parse::<f64>() else {
                continue;
            };
            if !size.is_finite() {
                continue;
            }
            return Some((String::from(name), size));
        }
    }
    None
}

/// Replace the size of the first `<name> <size> Tf` triple in a `/DA` so an
/// auto-sized (`0 Tf`) appearance keeps the document's colour and operators.
fn auto_size_da(da: Option<&str>, font_name: &str, font_size: f64) -> String {
    if let Some(text) = da {
        let tokens: Vec<&str> = text.split_whitespace().collect();
        for index in 0..tokens.len().saturating_sub(2) {
            if tokens[index + 2] != "Tf" {
                continue;
            }
            let Some(name) = tokens[index].strip_prefix('/') else {
                continue;
            };
            if name.is_empty() {
                continue;
            }
            let mut out = String::new();
            for (slot, token) in tokens.iter().enumerate() {
                if slot > 0 {
                    out.push(' ');
                }
                if slot == index + 1 {
                    out.push_str(&format!("{font_size:.2}"));
                } else {
                    out.push_str(token);
                }
            }
            return out;
        }
    }
    format!("/{font_name} {font_size:.2} Tf 0 g")
}

/// Mask a password value the way 12.7.4.3 requires: every character is echoed
/// as an asterisk, keeping line breaks for a multi-line password field.
fn mask_password(text: &str) -> String {
    text.chars()
        .map(|character| match character {
            '\n' | '\r' => character,
            _ => '*',
        })
        .collect()
}
