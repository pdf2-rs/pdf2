//! Page transition effect authoring (§12.4.4, Table 164 `/Dm`, `/M`, `/Di`).

use crate::document::ObjectSource;
use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object};

pub(crate) fn check_effect(
    dimension: Option<&str>,
    motion: Option<&str>,
    direction: Option<i64>,
) -> Result<()> {
    if let Some(value) = dimension
        && !matches!(value, "H" | "V")
    {
        return Err(Error::malformed("page transition /Dm must be H or V"));
    }
    if let Some(value) = motion
        && !matches!(value, "I" | "O")
    {
        return Err(Error::malformed("page transition /M must be I or O"));
    }
    if let Some(value) = direction
        && !matches!(value, 0 | 90 | 180 | 270 | 315)
    {
        return Err(Error::malformed(
            "page transition /Di must be 0, 90, 180, 270 or 315",
        ));
    }
    Ok(())
}

pub(crate) fn write_effect(
    transition: &mut Dictionary,
    dimension: Option<&str>,
    motion: Option<&str>,
    direction: Option<i64>,
) {
    for (key, value) in [("Dm", dimension), ("M", motion)] {
        match value {
            Some(name) => {
                transition.insert(key, Object::name(name));
            }
            None => {
                transition.remove(key.as_bytes());
            }
        }
    }
    match direction {
        Some(angle) => {
            transition.insert("Di", Object::Integer(angle));
        }
        None => {
            transition.remove(b"Di");
        }
    }
}

impl MutableDocument {
    /// Set or clear `/Dm`, `/M` and `/Di` on an existing page `/Trans`
    /// dictionary (§12.4.4, Table 164).
    ///
    /// `/Dm` is `H` or `V`, `/M` is `I` or `O`, `/Di` is 0, 90, 180, 270 or
    /// 315 degrees. Style and duration are preserved; a page with no `/Trans`
    /// dictionary, an invalid effect value or a bad page index is refused
    /// before the overlay changes.
    pub fn set_page_transition_effect(
        &mut self,
        index: usize,
        dimension: Option<&str>,
        motion: Option<&str>,
        direction: Option<i64>,
    ) -> Result<()> {
        check_effect(dimension, motion, direction)?;
        let page = self.page(index)?;
        let id = page
            .id
            .ok_or_else(|| Error::malformed("a direct page has no object to edit"))?;
        let mut dict = self
            .get_object(id)?
            .as_dict()
            .cloned()
            .ok_or_else(|| Error::malformed("the page object is not a dictionary"))?;
        let Some(trans) = dict.get(b"Trans").cloned() else {
            return Err(Error::malformed("the page has no /Trans transition"));
        };
        let mut transition = match self.resolve(Some(&trans))? {
            Some(Object::Dictionary(dict)) => dict,
            Some(Object::Null) | None => {
                return Err(Error::malformed("the page has no /Trans transition"));
            }
            _ => return Err(Error::malformed("/Trans must be a dictionary")),
        };
        write_effect(&mut transition, dimension, motion, direction);
        if transition.entries().is_empty() {
            dict.remove(b"Trans");
        } else {
            dict.insert("Trans", Object::Dictionary(transition));
        }
        self.set_object(id, Object::Dictionary(dict));
        Ok(())
    }
}
