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
        let Some(entry) = resources.get(b"XObject") else {
            return Ok(());
        };
        let xobjects = match self
            .document
            .resolve_shallow(Some(entry))?
            .unwrap_or(Object::Null)
        {
            Object::Dictionary(dict) => dict,
            _ => return Ok(()),
        };
        let Some(entry) = xobjects.get(name) else {
            return Ok(());
        };
        let stream = match entry {
            Object::Reference(id) => match self.document.get_object(*id)? {
                Object::Stream(stream) => stream,
                _ => return Ok(()),
            },
            Object::Stream(stream) => stream.clone(),
            _ => return Ok(()),
        };
        let dict = stream.dict();
        let subtype = self
            .document
            .resolve_shallow(dict.get(b"Subtype"))?
            .unwrap_or(Object::Null);
        if subtype.as_name() != Some(b"Form") {
            return Ok(());
        }
        let Ok(content) = self.document.decode_stream(&stream) else {
            return Ok(());
        };
        let resources: Option<Cow<'a, Dictionary>> = match dict.get(b"Resources") {
            Some(value) => match self
                .document
                .resolve_shallow(Some(value))?
                .unwrap_or(Object::Null)
            {
                Object::Dictionary(dict) => Some(Cow::Owned(dict)),
                _ => self.resources.clone(),
            },
            None => self.resources.clone(),
        };
        let matrix = form_matrix(self.document, dict)?;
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
fn form_matrix(document: &Document, dict: &Dictionary) -> Result<Matrix> {
    let Some(value) = dict.get(b"Matrix") else {
        return Ok(Matrix::IDENTITY);
    };
    let Some(Object::Array(items)) = document.resolve_shallow(Some(value))? else {
        return Ok(Matrix::IDENTITY);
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
