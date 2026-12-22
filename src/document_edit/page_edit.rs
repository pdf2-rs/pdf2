//! Page-level write helpers for the editing overlay.

use crate::document::ObjectSource;
use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, Stream};
use alloc::vec::Vec;

/// Most content streams one page may hold, matching the reader's
/// `/Contents` array cap.
const MAX_CONTENT_STREAMS: usize = 4096;

impl MutableDocument {
    /// Set or clear a page's `/Tabs` order (`R`, `C`, `S` or `A`).
    pub fn set_page_tab_order(&mut self, index: usize, order: Option<&str>) -> Result<()> {
        if let Some(value) = order
            && !matches!(value, "R" | "C" | "S" | "A")
        {
            return Err(Error::malformed("unknown page tab order"));
        }
        let page = self.page(index)?;
        let id = page
            .id
            .ok_or_else(|| Error::malformed("a direct page has no object to edit"))?;
        let mut dict = self
            .get_object(id)?
            .as_dict()
            .cloned()
            .ok_or_else(|| Error::malformed("the page object is not a dictionary"))?;
        match order {
            Some(value) => {
                dict.insert("Tabs", Object::name(value));
            }
            None => {
                dict.remove(b"Tabs");
            }
        }
        self.set_object(id, Object::Dictionary(dict));
        Ok(())
    }

    /// Replace a page's `/Contents` with one new content stream.
    pub fn replace_page_content(
        &mut self,
        index: usize,
        content: impl Into<Vec<u8>>,
    ) -> Result<()> {
        let page = self.page(index)?;
        let id = page
            .id
            .ok_or_else(|| Error::malformed("a direct page has no object to edit"))?;
        let mut dict = self
            .get_object(id)?
            .as_dict()
            .cloned()
            .ok_or_else(|| Error::malformed("the page object is not a dictionary"))?;
        let content = content.into();
        let mut content_dict = Dictionary::new();
        content_dict.insert("Length", Object::Integer(content.len() as i64));
        let content_id = self.try_add_object(Object::Stream(Stream::new(content_dict, content)))?;
        dict.insert("Contents", Object::Reference(content_id));
        self.set_object(id, Object::Dictionary(dict));
        Ok(())
    }

    /// Append a content stream after a page's existing `/Contents`.
    pub fn append_page_content(&mut self, index: usize, content: impl Into<Vec<u8>>) -> Result<()> {
        let page = self.page(index)?;
        let id = page
            .id
            .ok_or_else(|| Error::malformed("a direct page has no object to edit"))?;
        let mut dict = self
            .get_object(id)?
            .as_dict()
            .cloned()
            .ok_or_else(|| Error::malformed("the page object is not a dictionary"))?;
        let mut items = match dict.get(b"Contents") {
            Some(Object::Array(items)) => items.clone(),
            Some(value @ Object::Reference(_)) => match self.resolve(Some(value))? {
                Some(Object::Array(items)) => items,
                _ => alloc::vec![value.clone()],
            },
            Some(Object::Null) | None => Vec::new(),
            Some(value) => alloc::vec![value.clone()],
        };
        if items.len() >= MAX_CONTENT_STREAMS {
            return Err(Error::TooMany {
                what: "page content streams",
                limit: MAX_CONTENT_STREAMS,
            });
        }
        let content = content.into();
        let mut content_dict = Dictionary::new();
        content_dict.insert("Length", Object::Integer(content.len() as i64));
        let content_id = self.try_add_object(Object::Stream(Stream::new(content_dict, content)))?;
        items.push(Object::Reference(content_id));
        dict.insert("Contents", Object::Array(items));
        self.set_object(id, Object::Dictionary(dict));
        Ok(())
    }

    /// Insert a content stream before a page's existing `/Contents`.
    pub fn prepend_page_content(
        &mut self,
        index: usize,
        content: impl Into<Vec<u8>>,
    ) -> Result<()> {
        let page = self.page(index)?;
        let id = page
            .id
            .ok_or_else(|| Error::malformed("a direct page has no object to edit"))?;
        let mut dict = self
            .get_object(id)?
            .as_dict()
            .cloned()
            .ok_or_else(|| Error::malformed("the page object is not a dictionary"))?;
        let mut items = match dict.get(b"Contents") {
            Some(Object::Array(items)) => items.clone(),
            Some(value @ Object::Reference(_)) => match self.resolve(Some(value))? {
                Some(Object::Array(items)) => items,
                _ => alloc::vec![value.clone()],
            },
            Some(Object::Null) | None => Vec::new(),
            Some(value) => alloc::vec![value.clone()],
        };
        if items.len() >= MAX_CONTENT_STREAMS {
            return Err(Error::TooMany {
                what: "page content streams",
                limit: MAX_CONTENT_STREAMS,
            });
        }
        let content = content.into();
        let mut content_dict = Dictionary::new();
        content_dict.insert("Length", Object::Integer(content.len() as i64));
        let content_id = self.try_add_object(Object::Stream(Stream::new(content_dict, content)))?;
        items.insert(0, Object::Reference(content_id));
        dict.insert("Contents", Object::Array(items));
        self.set_object(id, Object::Dictionary(dict));
        Ok(())
    }

    /// Remove a page's `/Contents` while preserving its boxes and resources.
    pub fn clear_page_content(&mut self, index: usize) -> Result<()> {
        let page = self.page(index)?;
        let id = page
            .id
            .ok_or_else(|| Error::malformed("a direct page has no object to edit"))?;
        let mut dict = self
            .get_object(id)?
            .as_dict()
            .cloned()
            .ok_or_else(|| Error::malformed("the page object is not a dictionary"))?;
        dict.remove(b"Contents");
        self.set_object(id, Object::Dictionary(dict));
        Ok(())
    }

    /// Set or clear a page's `/Dur` automatic-advance duration in seconds.
    pub fn set_page_duration(&mut self, index: usize, seconds: Option<f64>) -> Result<()> {
        if let Some(value) = seconds
            && (!value.is_finite() || value < 0.0)
        {
            return Err(Error::malformed("page /Dur must be non-negative"));
        }
        let page = self.page(index)?;
        let id = page
            .id
            .ok_or_else(|| Error::malformed("a direct page has no object to edit"))?;
        let mut dict = self
            .get_object(id)?
            .as_dict()
            .cloned()
            .ok_or_else(|| Error::malformed("the page object is not a dictionary"))?;
        match seconds {
            Some(value) => {
                dict.insert("Dur", Object::Real(value));
            }
            None => {
                dict.remove(b"Dur");
            }
        }
        self.set_object(id, Object::Dictionary(dict));
        Ok(())
    }

    /// Remove a page's `/Dur` automatic-advance duration.
    pub fn clear_page_duration(&mut self, index: usize) -> Result<()> {
        self.set_page_duration(index, None)
    }

    /// Remove a page's `/Trans` transition dictionary.
    pub fn clear_page_transition(&mut self, index: usize) -> Result<()> {
        self.set_page_transition(index, None, None)
    }

    /// Set or clear a page's `/Trans` transition dictionary.
    pub fn set_page_transition(
        &mut self,
        index: usize,
        style: Option<&str>,
        duration: Option<f64>,
    ) -> Result<()> {
        if let Some(value) = duration
            && (!value.is_finite() || value < 0.0)
        {
            return Err(Error::malformed("page transition /D must be non-negative"));
        }
        if let Some(value) = style
            && !matches!(
                value,
                "Split"
                    | "Blinds"
                    | "Box"
                    | "Wipe"
                    | "Dissolve"
                    | "Glitter"
                    | "R"
                    | "Fly"
                    | "Push"
                    | "Cover"
                    | "Uncover"
                    | "Fade"
            )
        {
            return Err(Error::malformed("unknown page transition style"));
        }
        if style.is_none() && duration.is_some() {
            return Err(Error::malformed("a transition /D needs a style"));
        }
        let page = self.page(index)?;
        let id = page
            .id
            .ok_or_else(|| Error::malformed("a direct page has no object to edit"))?;
        let mut dict = self
            .get_object(id)?
            .as_dict()
            .cloned()
            .ok_or_else(|| Error::malformed("the page object is not a dictionary"))?;
        match style {
            Some(value) => {
                let mut transition = match dict.get(b"Trans").cloned() {
                    Some(trans) => match self.resolve(Some(&trans))? {
                        Some(Object::Dictionary(dict)) => dict,
                        _ => Dictionary::new(),
                    },
                    None => Dictionary::new(),
                };
                transition.insert("S", Object::name(value));
                if let Some(seconds) = duration {
                    transition.insert("D", Object::Real(seconds));
                } else {
                    transition.remove(b"D");
                }
                dict.insert("Trans", Object::Dictionary(transition));
            }
            None => {
                dict.remove(b"Trans");
            }
        }
        self.set_object(id, Object::Dictionary(dict));
        Ok(())
    }
}
