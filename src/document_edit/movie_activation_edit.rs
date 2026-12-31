//! Movie activation authoring on `/Movie` annotations (§13.4, Table 307).

use alloc::vec::Vec;

use crate::document::ObjectSource;
use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::movie_activation::{MOVIE_ACTIVATION_MAX_ENTRIES, MovieActivation};
use crate::movie_activation_codec::write_activation_entries;
use crate::object::{Dictionary, Object};

fn resolved_name(edit: &MutableDocument, value: &Object) -> Result<Option<Vec<u8>>> {
    match value {
        Object::Name(name) => Ok(Some(name.clone())),
        Object::Reference(id) => match edit.get_object(*id)? {
            Object::Name(name) => Ok(Some(name)),
            Object::Null => Ok(None),
            _ => Err(Error::malformed("a name reference is not a name")),
        },
        Object::Null => Ok(None),
        _ => Err(Error::malformed("a name entry is not a name")),
    }
}

impl MutableDocument {
    fn movie_annotation_dict(&self, index: usize, annotation_index: usize) -> Result<Dictionary> {
        let (_page_id, page_dict) = self.editable_page(index)?;
        let entries = self.page_annotations(&page_dict)?;
        if annotation_index >= entries.len() {
            return Err(Error::malformed(
                "annotation index is past the last annotation",
            ));
        }
        let Some(Object::Dictionary(dict)) =
            self.resolve_shallow(Some(&entries[annotation_index]))?
        else {
            return Err(Error::malformed("annotation is not a dictionary"));
        };
        if dict.entries().len() > MOVIE_ACTIVATION_MAX_ENTRIES {
            return Err(Error::TooMany {
                what: "a /Movie annotation dictionary's entries",
                limit: MOVIE_ACTIVATION_MAX_ENTRIES,
            });
        }
        let subtype = match dict.get(b"Subtype") {
            Some(value) => resolved_name(self, value)?,
            None => None,
        };
        if subtype.as_deref() != Some(b"Movie".as_slice()) {
            return Err(Error::malformed(
                "the annotation is not a /Movie annotation",
            ));
        }
        Ok(dict)
    }

    /// Set one `/Movie` annotation's `/A` activation dictionary (§13.4,
    /// Table 307).
    ///
    /// The activation is validated before anything changes: times must be
    /// non-negative with positive time scales, `/Rate` finite, `/Volume` in
    /// -1.0 to 1.0, `/FWScale` a pair of positive integers and `/FWPosition` a
    /// pair of coordinates in 0.0 to 1.0. The target annotation must have
    /// `/Subtype /Movie`. Present entries are written and absent entries are
    /// removed from the activation dictionary, preserving the annotation's
    /// unrelated keys and unrelated activation entries.
    pub fn set_page_movie_activation(
        &mut self,
        index: usize,
        annotation_index: usize,
        activation: &MovieActivation,
    ) -> Result<()> {
        activation.validate()?;
        let existing = self.movie_annotation_dict(index, annotation_index)?;
        let mut activation_dict = match existing.get(b"A") {
            Some(value) => match self.resolve(Some(value))? {
                Some(Object::Dictionary(existing)) => {
                    if existing.entries().len() > MOVIE_ACTIVATION_MAX_ENTRIES {
                        return Err(Error::TooMany {
                            what: "a movie activation dictionary's entries",
                            limit: MOVIE_ACTIVATION_MAX_ENTRIES,
                        });
                    }
                    existing
                }
                _ => Dictionary::new(),
            },
            None => Dictionary::new(),
        };
        write_activation_entries(activation, &mut activation_dict)?;
        if activation_dict.entries().len() > MOVIE_ACTIVATION_MAX_ENTRIES {
            return Err(Error::TooMany {
                what: "a movie activation dictionary's entries",
                limit: MOVIE_ACTIVATION_MAX_ENTRIES,
            });
        }
        self.update_annotation(index, annotation_index, |dict| {
            dict.insert("A", Object::Dictionary(activation_dict));
        })
    }

    /// Remove one `/Movie` annotation's `/A` activation dictionary.
    ///
    /// The annotation must have `/Subtype /Movie`; its unrelated keys are
    /// preserved.
    pub fn clear_page_movie_activation(
        &mut self,
        index: usize,
        annotation_index: usize,
    ) -> Result<()> {
        self.movie_annotation_dict(index, annotation_index)?;
        self.update_annotation(index, annotation_index, |dict| {
            dict.remove(b"A");
        })
    }
}
