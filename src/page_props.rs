//! Page dictionary property readers beyond the page tree's inherited boxes.

use alloc::string::String;

use crate::document::Document;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object};

impl Document {
    fn page_writer_dict(&self, index: usize) -> Result<Option<Dictionary>> {
        let page = self.page(index)?;
        let Some(id) = page.id else {
            return Ok(None);
        };
        match self.get_object(id)? {
            Object::Dictionary(dict) => Ok(Some(dict)),
            _ => Err(Error::malformed("the page object is not a dictionary")),
        }
    }

    /// Read the page's `/Tabs` order name, or `None` when absent.
    pub fn page_tab_order(&self, index: usize) -> Result<Option<String>> {
        let Some(dict) = self.page_writer_dict(index)? else {
            return Ok(None);
        };
        let Some(value) = dict.get(b"Tabs") else {
            return Ok(None);
        };
        match self.resolve(Some(value))? {
            Some(Object::Name(name)) => Ok(Some(String::from_utf8_lossy(&name).into_owned())),
            Some(Object::Null) | None => Ok(None),
            _ => Err(Error::malformed("/Tabs must be a name")),
        }
    }

    /// Read the page's `/Dur` automatic-advance duration in seconds.
    pub fn page_duration(&self, index: usize) -> Result<Option<f64>> {
        let Some(dict) = self.page_writer_dict(index)? else {
            return Ok(None);
        };
        let Some(value) = dict.get(b"Dur") else {
            return Ok(None);
        };
        Ok(match self.resolve(Some(value))? {
            Some(Object::Real(value)) => Some(value),
            Some(Object::Integer(value)) => Some(value as f64),
            _ => None,
        })
    }
}
