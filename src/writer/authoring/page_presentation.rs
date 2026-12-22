//! Page presentation authoring on [`DocumentBuilder`]: `/Tabs`, `/Dur` and
//! `/Trans` (§12.4.4, §12.4.5, §12.7.5).

use crate::error::{Error, Result};
use crate::object::{Dictionary, Object};

impl super::DocumentBuilder {
    /// Set or clear a page's `/Tabs` order name (§12.4.5).
    ///
    /// `order` must be `R`, `C`, `S` or `A`; `None` removes the entry. An
    /// unknown value or out-of-range page is refused before the page changes.
    pub fn set_page_tab_order(&mut self, index: usize, order: Option<&str>) -> Result<()> {
        if let Some(value) = order
            && !matches!(value, "R" | "C" | "S" | "A")
        {
            return Err(Error::malformed("unknown page tab order"));
        }
        let page = self.page_dictionary_mut(index)?;
        match order {
            Some(value) => {
                page.insert("Tabs", Object::name(value));
            }
            None => {
                page.remove(b"Tabs");
            }
        }
        Ok(())
    }

    /// Remove a page's `/Tabs` order name, if present.
    pub fn clear_page_tab_order(&mut self, index: usize) -> Result<()> {
        self.set_page_tab_order(index, None)
    }

    /// Set or clear a page's `/Dur` automatic-advance duration in seconds.
    ///
    /// The duration must be finite and non-negative; `None` removes `/Dur`.
    /// Out-of-range pages and invalid durations are refused before the page
    /// changes.
    pub fn set_page_duration(&mut self, index: usize, seconds: Option<f64>) -> Result<()> {
        if let Some(value) = seconds
            && (!value.is_finite() || value < 0.0)
        {
            return Err(Error::malformed("page /Dur must be non-negative"));
        }
        let page = self.page_dictionary_mut(index)?;
        match seconds {
            Some(value) => {
                page.insert("Dur", Object::Real(value));
            }
            None => {
                page.remove(b"Dur");
            }
        }
        Ok(())
    }

    /// Remove a page's `/Dur` automatic-advance duration, if present.
    pub fn clear_page_duration(&mut self, index: usize) -> Result<()> {
        self.set_page_duration(index, None)
    }

    /// Set or clear a page's `/Trans` transition dictionary (§12.4.4).
    ///
    /// `style` must be one of the standard transition names; `duration` is
    /// `/D` in seconds and must be finite and non-negative, and needs a style.
    /// Passing neither clears `/Trans`; passing a style without a duration
    /// preserves the existing `/D` removal rule used by the editing API.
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
        let page = self.page_dictionary_mut(index)?;
        match style {
            Some(value) => {
                let mut transition = match page.get(b"Trans") {
                    Some(Object::Dictionary(dict)) => dict.clone(),
                    _ => Dictionary::new(),
                };
                transition.insert("S", Object::name(value));
                if let Some(seconds) = duration {
                    transition.insert("D", Object::Real(seconds));
                } else {
                    transition.remove(b"D");
                }
                page.insert("Trans", Object::Dictionary(transition));
            }
            None => {
                page.remove(b"Trans");
            }
        }
        Ok(())
    }

    /// Remove a page's `/Trans` transition dictionary, if present.
    pub fn clear_page_transition(&mut self, index: usize) -> Result<()> {
        self.set_page_transition(index, None, None)
    }
}
