//! Screen annotation details and `/A` actions (§12.5.6.17, Table 190).

use alloc::string::String;
use alloc::vec::Vec;

use crate::action_detail::{ActionBudget, ActionDetail, MAX_ACTION_ENTRIES};
use crate::document::Document;
use crate::error::{Error, Result};
use crate::object::{Object, ObjectId};
use crate::page::Rect;

/// One `/Screen` annotation's details from Table 190.
#[derive(Debug, Clone, PartialEq)]
pub struct ScreenAnnotation {
    /// The annotation object id, when it is indirect.
    pub id: Option<ObjectId>,
    /// The annotation rectangle in page user space.
    pub rect: Rect,
    /// The `/T` title text, when present.
    pub title: Option<String>,
    /// The `/Contents` text, when present.
    pub contents: Option<String>,
    /// The `/F` annotation flags, defaulting to 0.
    pub flags: i64,
}

impl Document {
    /// Read every `/Screen` annotation on page `index`, in `/Annots` order.
    ///
    /// Only `/Screen` annotations contribute an entry. An absent or null `/T`
    /// or `/Contents` reads as `None`; a present non-string value is refused as
    /// malformed, and text over the crate's text cap is refused with
    /// [`Error::TooMany`]. `/F` defaults to 0 and must be an integer when
    /// present.
    pub fn screen_annotations(&self, index: usize) -> Result<Vec<ScreenAnnotation>> {
        let mut out = Vec::new();
        for (id, dict) in self.annotation_dicts(index)? {
            if dict.subtype() != "Screen" {
                continue;
            }
            let rect = match dict.get(b"Rect") {
                Some(value) => crate::navigate::rect_from_array(self, value)?,
                None => continue,
            };
            let title = match dict.get(b"T") {
                Some(value) => match self.resolve_shallow(Some(value))? {
                    Some(Object::String(text)) => Some(crate::caps::text(&text)?),
                    Some(Object::Null) | None => None,
                    _ => {
                        return Err(Error::malformed("a Screen annotation /T must be a string"));
                    }
                },
                None => None,
            };
            let contents = match dict.get(b"Contents") {
                Some(value) => match self.resolve_shallow(Some(value))? {
                    Some(Object::String(text)) => Some(crate::caps::text(&text)?),
                    Some(Object::Null) | None => None,
                    _ => {
                        return Err(Error::malformed(
                            "a Screen annotation /Contents must be a string",
                        ));
                    }
                },
                None => None,
            };
            let flags = match dict.get(b"F") {
                Some(value) => match self.resolve_shallow(Some(value))? {
                    Some(Object::Integer(flags)) => flags,
                    Some(Object::Null) | None => 0,
                    _ => {
                        return Err(Error::malformed(
                            "a Screen annotation /F must be an integer",
                        ));
                    }
                },
                None => 0,
            };
            out.push(ScreenAnnotation {
                id,
                rect,
                title,
                contents,
                flags,
            });
        }
        Ok(out)
    }

    /// Read every `/Screen` annotation's `/A` action on page `index`.
    ///
    /// The result is aligned with [`Document::screen_annotations`]: only
    /// `/Screen` annotations contribute an entry, in `/Annots` order. An
    /// annotation without `/A`, or with a null `/A`, contributes `None`; a
    /// present action dictionary is read into [`ActionDetail`]. A non-dictionary
    /// `/A`, an action dictionary over the crate's action-entry cap or a
    /// malformed action entry is refused. Retained action fields share the
    /// [`crate::ACTION_AGGREGATE_MAX_ENTRIES`] budget across the page's
    /// Screen annotations.
    pub fn page_screen_annotation_actions(
        &self,
        index: usize,
    ) -> Result<Vec<Option<ActionDetail>>> {
        let mut out = Vec::new();
        let mut budget = ActionBudget::new();
        for (_, dict) in self.annotation_dicts(index)? {
            if dict.subtype() != "Screen" {
                continue;
            }
            let value = match dict.get(b"A") {
                Some(value) => value,
                None => {
                    out.push(None);
                    continue;
                }
            };
            let action = match self.resolve_shallow(Some(value))? {
                Some(Object::Null) | None => {
                    out.push(None);
                    continue;
                }
                Some(Object::Dictionary(action)) => action,
                Some(_) => {
                    return Err(Error::malformed(
                        "a Screen annotation /A must be an action dictionary",
                    ));
                }
            };
            if action.entries().len() > MAX_ACTION_ENTRIES {
                return Err(Error::TooMany {
                    what: "a Screen annotation /A action dictionary's entries",
                    limit: MAX_ACTION_ENTRIES,
                });
            }
            out.push(
                self.action_detail_entry_budget(Some(&Object::Dictionary(action)), &mut budget)?,
            );
        }
        Ok(out)
    }
}
