//! Form XObject text extraction (`8.10`): a form's content runs with its own
//! `/Matrix` and `/Resources`, inheriting the caller's when absent, and its
//! lines join the page's reading order. Nesting is capped like the renderer's.

use alloc::borrow::Cow;
use alloc::vec::Vec;

use super::{MAX_FORM_DEPTH, Matrix, TextInterpreter};
use crate::document::Document;
use crate::error::Result;
use crate::object::{Dictionary, Object};

impl<'a> TextInterpreter<'a> {
    /// Follow `/Do` into a `/Subtype /Form` XObject. Image XObjects and names
    /// that resolve to nothing have no text and are skipped.
    pub(super) fn show_form(&mut self, name: &[u8]) -> Result<()> {
        if self.form_depth >= MAX_FORM_DEPTH {
            return Ok(());
        }
        let Some(resources) = self.resources.as_deref() else {
            return Ok(());
        };
        let entry = match resources.get(b"XObject") {
            Some(Object::Reference(id)) => {
                // Borrow an indirect XObject dictionary and take only the
                // named entry; resolving it would clone the whole dictionary
                // on every `Do` in a form-heavy page.
                let found = self.document.with_object(*id, |object| {
                    let Object::Dictionary(dict) = object else {
                        return Ok(None);
                    };
                    Ok(dict.get(name).cloned())
                })?;
                let Some(entry) = found else {
                    return Ok(());
                };
                entry
            }
            Some(Object::Dictionary(dict)) => {
                let Some(entry) = dict.get(name) else {
                    return Ok(());
                };
                entry.clone()
            }
            _ => return Ok(()),
        };
        // Borrow the referenced form stream under the object cache instead of
        // cloning the whole stream, payload included, out of `get_object`.
        // Its small dictionary entries are copied out and the payload is
        // decoded from the cached bytes through `stream_data`.
        let (resources_value, matrix_value, content) = match entry {
            Object::Reference(id) => {
                let entries = self.document.with_object(id, |object| {
                    let Object::Stream(stream) = object else {
                        return Ok(None);
                    };
                    let dict = stream.dict();
                    Ok(Some((
                        dict.get(b"Subtype").cloned(),
                        dict.get(b"Resources").cloned(),
                        dict.get(b"Matrix").cloned(),
                    )))
                })?;
                let Some((subtype, resources_value, matrix_value)) = entries else {
                    return Ok(());
                };
                let subtype = self.resolve_form_value(subtype)?;
                if subtype.as_name() != Some(b"Form") {
                    return Ok(());
                }
                let Ok(content) = self.document.stream_data(id) else {
                    return Ok(());
                };
                (resources_value, matrix_value, content)
            }
            Object::Stream(stream) => {
                let dict = stream.dict();
                let subtype = self.resolve_form_value(dict.get(b"Subtype").cloned())?;
                if subtype.as_name() != Some(b"Form") {
                    return Ok(());
                }
                let resources_value = dict.get(b"Resources").cloned();
                let matrix_value = dict.get(b"Matrix").cloned();
                let Ok(content) = self.document.decode_stream(&stream) else {
                    return Ok(());
                };
                (resources_value, matrix_value, content)
            }
            _ => return Ok(()),
        };
        let resources: Option<Cow<'a, Dictionary>> = match resources_value {
            Some(Object::Reference(id)) => match self.document.get_object(id)? {
                Object::Dictionary(dict) => Some(Cow::Owned(dict)),
                _ => self.resources.clone(),
            },
            Some(Object::Dictionary(dict)) => Some(Cow::Owned(dict)),
            _ => self.resources.clone(),
        };
        let matrix = form_matrix(self.document, matrix_value)?;
        // `Do` saves the graphics and text state around the form (`8.10.1`),
        // and its own `q`/`Q` stack is independent of the caller's.
        let saved = Saved {
            ctm: self.ctm,
            resources: self.resources.clone(),
            font: self.font.clone(),
            leading: self.leading,
            size: self.size,
            char_spacing: self.char_spacing,
            word_spacing: self.word_spacing,
            horizontal_scale: self.horizontal_scale,
            rise: self.rise,
            line_x: self.line_x,
            line_y: self.line_y,
            pen_x: self.pen_x,
            pen_y: self.pen_y,
            vertical: self.vertical,
            pen_tracked: self.pen_tracked,
            pen_positioned: self.pen_positioned,
            text_matrix: self.text_matrix,
            ctm_stack: core::mem::take(&mut self.ctm_stack),
            space: self.space,
        };
        self.form_depth += 1;
        self.space = self.next_space;
        self.next_space = self.next_space.wrapping_add(1);
        self.ctm = matrix.multiply(self.ctm);
        self.resources = resources;
        let result = self.run_content(&content);
        self.form_depth -= 1;
        self.ctm = saved.ctm;
        self.resources = saved.resources;
        self.font = saved.font;
        self.leading = saved.leading;
        self.size = saved.size;
        self.char_spacing = saved.char_spacing;
        self.word_spacing = saved.word_spacing;
        self.horizontal_scale = saved.horizontal_scale;
        self.rise = saved.rise;
        self.line_x = saved.line_x;
        self.line_y = saved.line_y;
        self.pen_x = saved.pen_x;
        self.pen_y = saved.pen_y;
        self.vertical = saved.vertical;
        self.pen_tracked = saved.pen_tracked;
        self.pen_positioned = saved.pen_positioned;
        self.text_matrix = saved.text_matrix;
        self.ctm_stack = saved.ctm_stack;
        self.space = saved.space;
        result
    }

    /// Resolve a form dictionary entry copied out of the cached stream.
    fn resolve_form_value(&self, value: Option<Object>) -> Result<Object> {
        match value {
            Some(Object::Reference(id)) => self.document.get_object(id),
            Some(other) => Ok(other),
            None => Ok(Object::Null),
        }
    }
}

struct Saved<'a> {
    ctm: Matrix,
    resources: Option<Cow<'a, Dictionary>>,
    font: Option<alloc::sync::Arc<super::Font>>,
    leading: f64,
    size: f64,
    char_spacing: f64,
    word_spacing: f64,
    horizontal_scale: f64,
    rise: f64,
    line_x: f64,
    line_y: f64,
    pen_x: f64,
    pen_y: f64,
    vertical: bool,
    pen_tracked: bool,
    pen_positioned: bool,
    text_matrix: Matrix,
    ctm_stack: alloc::vec::Vec<super::state::Saved>,
    space: u32,
}

/// A form's `/Matrix`, defaulting to the identity when absent or malformed.
fn form_matrix(document: &Document, value: Option<Object>) -> Result<Matrix> {
    let Some(value) = value else {
        return Ok(Matrix::IDENTITY);
    };
    let items = match value {
        Object::Reference(id) => match document.get_object(id)? {
            Object::Array(items) => items,
            _ => return Ok(Matrix::IDENTITY),
        },
        Object::Array(items) => items,
        _ => return Ok(Matrix::IDENTITY),
    };
    if items.len() < 6 {
        return Ok(Matrix::IDENTITY);
    }
    let mut values = Vec::with_capacity(6);
    for item in items.iter().take(6) {
        let value = match item {
            Object::Reference(id) => document.with_object(*id, |object| Ok(object.as_real()))?,
            other => other.as_real(),
        };
        let Some(value) = value else {
            return Ok(Matrix::IDENTITY);
        };
        values.push(value);
    }
    Ok(Matrix {
        a: values[0],
        b: values[1],
        c: values[2],
        d: values[3],
        e: values[4],
        f: values[5],
    })
}
