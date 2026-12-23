//! Widget `/MK` appearance characteristic authoring (§12.5.2, Table 189).

use alloc::format;
use alloc::vec;
use alloc::vec::Vec;

use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::form_authoring::WidgetAppearance;
use crate::object::{Dictionary, Object, ObjectId, PdfString};

fn validate(appearance: &WidgetAppearance) -> Result<()> {
    if !matches!(appearance.rotation, 0 | 90 | 180 | 270) {
        return Err(Error::form(format!(
            "widget /MK rotation must be 0, 90, 180 or 270, got {}",
            appearance.rotation
        )));
    }
    for color in [appearance.background, appearance.border]
        .into_iter()
        .flatten()
    {
        if color
            .iter()
            .any(|component| !component.is_finite() || !(0.0..=1.0).contains(component))
        {
            return Err(Error::form(
                "widget /MK colours must have finite components in 0..=1",
            ));
        }
    }
    if let Some(caption) = &appearance.caption {
        crate::caps::check_text(caption)?;
    }
    Ok(())
}

fn color_array(color: [f64; 3]) -> Object {
    Object::Array(vec![
        Object::Real(color[0]),
        Object::Real(color[1]),
        Object::Real(color[2]),
    ])
}

fn widget_write_id(edit: &MutableDocument, name: &str, widget_index: usize) -> Result<ObjectId> {
    let field = crate::forms::field(edit.base(), name)?
        .ok_or_else(|| Error::form(format!("no field named `{name}`")))?;
    let widget = field.widgets.get(widget_index).ok_or_else(|| {
        Error::form(format!(
            "field `{name}` has no widget at index {widget_index}"
        ))
    })?;
    widget
        .id
        .ok_or_else(|| Error::form(format!("field `{name}` widget {widget_index} is inline")))
}

impl MutableDocument {
    /// Write one widget's `/MK` appearance characteristics (§12.5.2).
    ///
    /// `/BG` and `/BC` are written as three-component RGB arrays when present
    /// and removed when `None`; `/R` is written only when non-zero; `/CA` is
    /// written as a text string when present. Other `/MK` entries the widget
    /// already carries are preserved. Rotation must be 0, 90, 180 or 270 and
    /// every colour component finite in `0..=1`; invalid input is refused
    /// before the widget changes.
    pub fn set_field_widget_appearance(
        &mut self,
        name: &str,
        widget_index: usize,
        appearance: &WidgetAppearance,
    ) -> Result<()> {
        validate(appearance)?;
        let id = widget_write_id(self, name, widget_index)?;
        let mut widget =
            self.get_object(id)?.as_dict().cloned().ok_or_else(|| {
                Error::form(format!("field `{name}`'s widget is not a dictionary"))
            })?;
        let mut mk = match widget.get(b"MK").cloned() {
            None => Dictionary::new(),
            Some(Object::Null) => Dictionary::new(),
            Some(Object::Dictionary(dict)) => dict,
            Some(Object::Reference(mk_id)) => self
                .get_object(mk_id)?
                .as_dict()
                .cloned()
                .ok_or_else(|| Error::malformed("a widget /MK must be a dictionary"))?,
            Some(_) => return Err(Error::malformed("a widget /MK must be a dictionary")),
        };
        for (key, color) in [
            (b"BG".as_slice(), appearance.background),
            (b"BC".as_slice(), appearance.border),
        ] {
            match color {
                Some(color) => {
                    mk.insert(key.to_vec(), color_array(color));
                }
                None => {
                    mk.remove(key);
                }
            }
        }
        if appearance.rotation == 0 {
            mk.remove(b"R");
        } else {
            mk.insert("R", Object::Integer(appearance.rotation));
        }
        match &appearance.caption {
            Some(text) => {
                let mut string = PdfString::literal(Vec::new());
                string.set_text_value(text);
                mk.insert("CA", Object::String(string));
            }
            None => {
                mk.remove(b"CA");
            }
        }
        if mk.entries().is_empty() {
            widget.remove(b"MK");
        } else {
            widget.insert("MK", Object::Dictionary(mk));
        }
        self.set_object(id, Object::Dictionary(widget));
        Ok(())
    }

    /// Remove one widget's `/MK` appearance characteristics dictionary.
    pub fn clear_field_widget_appearance(&mut self, name: &str, widget_index: usize) -> Result<()> {
        let id = widget_write_id(self, name, widget_index)?;
        let mut widget =
            self.get_object(id)?.as_dict().cloned().ok_or_else(|| {
                Error::form(format!("field `{name}`'s widget is not a dictionary"))
            })?;
        widget.remove(b"MK");
        self.set_object(id, Object::Dictionary(widget));
        Ok(())
    }
}
