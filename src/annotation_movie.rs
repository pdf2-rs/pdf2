//! Movie annotation and movie dictionary details (§12.5.6.17 Table 189,
//! §13.4 Table 306).

use alloc::collections::BTreeSet;
use alloc::string::String;
use alloc::vec::Vec;

use crate::action_detail::MAX_ACTION_ENTRIES;
use crate::document::{Document, ObjectSource};
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId};
use crate::page::Rect;

/// A movie dictionary's `/Poster` setting (§13.4 Table 306).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MoviePoster {
    /// `/Poster` is a boolean flag.
    Boolean(bool),
    /// `/Poster` is an indirect reference to an image stream.
    Stream(ObjectId),
}

/// A `/Movie` annotation's `/A` activation entry (§12.5.6.17 Table 189).
#[derive(Debug, Clone, PartialEq)]
pub enum MovieAnnotationActivation {
    /// `/A` is a boolean flag.
    Boolean(bool),
    /// `/A` is an activation dictionary (§13.4 Table 307).
    Dictionary(Dictionary),
}

/// One `/Movie` annotation's movie dictionary details (§13.4 Table 306).
#[derive(Debug, Clone, PartialEq)]
pub struct MovieDictionary {
    /// The movie dictionary object id.
    pub id: ObjectId,
    /// `/F`: the file specification name.
    pub file: String,
    /// `/Aspect`: the nominal positive finite aspect when present.
    pub aspect: Option<f64>,
    /// `/Rotate`: clockwise rotation in degrees, a multiple of 90, defaulting
    /// to 0.
    pub rotate: i64,
    /// `/Poster`: poster image flag or stream reference, defaulting to
    /// `Boolean(false)`.
    pub poster: MoviePoster,
}

/// One `/Movie` annotation's details from Table 189.
#[derive(Debug, Clone, PartialEq)]
pub struct MovieAnnotation {
    /// The annotation object id, when it is indirect.
    pub id: Option<ObjectId>,
    /// The annotation rectangle in page user space.
    pub rect: Rect,
    /// The `/T` title text, when present.
    pub title: Option<String>,
    /// The `/Contents` text, when present.
    pub contents: Option<String>,
    /// The indirect reference to the movie dictionary (Table 306).
    pub movie: ObjectId,
    /// The `/A` activation entry, defaulting to `Boolean(true)`.
    pub activation: MovieAnnotationActivation,
    /// The `/F` annotation flags, defaulting to 0.
    pub flags: i64,
}

fn resolve_object_chain<S: ObjectSource + ?Sized>(
    source: &S,
    value: &Object,
    what: &'static str,
) -> Result<Object> {
    let mut visited = BTreeSet::new();
    let mut current = value.clone();
    for _ in 0..=MAX_ACTION_ENTRIES {
        match current {
            Object::Reference(id) => {
                if !visited.insert(id) {
                    return Err(Error::malformed(
                        "a movie file specification reference cycle",
                    ));
                }
                current = source
                    .resolve_shallow(Some(&Object::Reference(id)))?
                    .ok_or_else(|| Error::malformed(what))?;
            }
            other => return Ok(other),
        }
    }
    Err(Error::TooMany {
        what,
        limit: MAX_ACTION_ENTRIES,
    })
}

fn file_text(text: &crate::object::PdfString) -> Result<String> {
    let file = crate::caps::text(text)?;
    if file.is_empty() {
        return Err(Error::malformed("a movie file specification name is empty"));
    }
    Ok(file)
}

/// Read and validate a movie dictionary `/F` file specification.
pub(crate) fn movie_file_name<S: ObjectSource + ?Sized>(
    source: &S,
    value: Option<&Object>,
) -> Result<String> {
    let value = value
        .ok_or_else(|| Error::malformed("a movie dictionary needs an /F file specification"))?;
    match resolve_object_chain(source, value, "a movie file specification reference chain")? {
        Object::String(text) => file_text(&text),
        Object::Dictionary(dict) => {
            if dict.entries().len() > MAX_ACTION_ENTRIES {
                return Err(Error::TooMany {
                    what: "a movie file specification dictionary's entries",
                    limit: MAX_ACTION_ENTRIES,
                });
            }
            let entry = match dict.get(b"UF") {
                Some(Object::Null) | None => dict.get(b"F"),
                Some(value) => Some(value),
            };
            let entry =
                entry.ok_or_else(|| Error::malformed("a movie file specification has no /F"))?;
            let name = resolve_object_chain(
                source,
                entry,
                "a movie file specification name reference chain",
            )?;
            match name {
                Object::String(text) => file_text(&text),
                _ => Err(Error::malformed(
                    "a movie file specification name must be a string",
                )),
            }
        }
        _ => Err(Error::malformed(
            "a movie dictionary /F must be a file specification",
        )),
    }
}

/// Check a movie dictionary `/Aspect` value is positive and finite.
pub(crate) fn validate_movie_aspect(aspect: f64) -> Result<()> {
    if !aspect.is_finite() || aspect <= 0.0 {
        return Err(Error::malformed(
            "a movie dictionary /Aspect must be positive and finite",
        ));
    }
    Ok(())
}

/// Check a movie dictionary `/Rotate` value is a multiple of 90.
pub(crate) fn validate_movie_rotation(rotate: i64) -> Result<()> {
    if rotate.rem_euclid(90) != 0 {
        return Err(Error::malformed(
            "a movie dictionary /Rotate must be a multiple of 90",
        ));
    }
    Ok(())
}

fn movie_aspect<S: ObjectSource + ?Sized>(
    source: &S,
    value: Option<&Object>,
) -> Result<Option<f64>> {
    let Some(value) = value else {
        return Ok(None);
    };
    match source.resolve_shallow(Some(value))? {
        None | Some(Object::Null) => Ok(None),
        Some(Object::Array(items)) => {
            if items.len() != 2 {
                return Err(Error::malformed(
                    "a movie dictionary /Aspect array needs width and height",
                ));
            }
            let mut numbers = [0.0_f64; 2];
            for (index, item) in items.iter().enumerate() {
                let resolved = source.resolve_shallow(Some(item))?;
                let number = resolved.as_ref().and_then(Object::as_real).ok_or_else(|| {
                    Error::malformed("a movie dictionary /Aspect entry must be a number")
                })?;
                validate_movie_aspect(number)?;
                numbers[index] = number;
            }
            let ratio = numbers[0] / numbers[1];
            validate_movie_aspect(ratio)?;
            Ok(Some(ratio))
        }
        Some(other) => {
            let aspect = other
                .as_real()
                .ok_or_else(|| Error::malformed("a movie dictionary /Aspect must be a number"))?;
            validate_movie_aspect(aspect)?;
            Ok(Some(aspect))
        }
    }
}

fn movie_rotation<S: ObjectSource + ?Sized>(source: &S, value: Option<&Object>) -> Result<i64> {
    let Some(value) = value else {
        return Ok(0);
    };
    match source.resolve_shallow(Some(value))? {
        None | Some(Object::Null) => Ok(0),
        Some(Object::Integer(rotate)) => {
            validate_movie_rotation(rotate)?;
            Ok(rotate)
        }
        _ => Err(Error::malformed(
            "a movie dictionary /Rotate must be an integer",
        )),
    }
}

fn movie_poster<S: ObjectSource + ?Sized>(
    source: &S,
    value: Option<&Object>,
) -> Result<MoviePoster> {
    let Some(value) = value else {
        return Ok(MoviePoster::Boolean(false));
    };
    if let Object::Reference(id) = value {
        return match source.resolve_shallow(Some(value))? {
            Some(Object::Stream(_)) => Ok(MoviePoster::Stream(*id)),
            _ => Err(Error::malformed(
                "a movie dictionary /Poster must be a boolean or a stream reference",
            )),
        };
    }
    match source.resolve_shallow(Some(value))? {
        None | Some(Object::Null) => Ok(MoviePoster::Boolean(false)),
        Some(Object::Boolean(flag)) => Ok(MoviePoster::Boolean(flag)),
        _ => Err(Error::malformed(
            "a movie dictionary /Poster must be a boolean or a stream reference",
        )),
    }
}

/// Read one movie dictionary object (§13.4 Table 306).
pub(crate) fn movie_dictionary_of<S: ObjectSource + ?Sized>(
    source: &S,
    id: ObjectId,
) -> Result<MovieDictionary> {
    let object = source
        .get_object(id)
        .map_err(|_| Error::malformed("a movie dictionary does not resolve"))?;
    let Object::Dictionary(dict) = object else {
        return Err(Error::malformed("a movie dictionary must be a dictionary"));
    };
    if dict.entries().len() > MAX_ACTION_ENTRIES {
        return Err(Error::TooMany {
            what: "a movie dictionary's entries",
            limit: MAX_ACTION_ENTRIES,
        });
    }
    let file = movie_file_name(source, dict.get(b"F"))?;
    let aspect = movie_aspect(source, dict.get(b"Aspect"))?;
    let rotate = movie_rotation(source, dict.get(b"Rotate"))?;
    let poster = movie_poster(source, dict.get(b"Poster"))?;
    Ok(MovieDictionary {
        id,
        file,
        aspect,
        rotate,
        poster,
    })
}

/// Validate a movie annotation `/Movie` reference and its movie dictionary.
pub(crate) fn validate_movie_dictionary_reference<S: ObjectSource + ?Sized>(
    source: &S,
    value: &Object,
) -> Result<()> {
    let Object::Reference(id) = value else {
        return Err(Error::malformed(
            "a Movie annotation /Movie must be an indirect reference to a movie dictionary",
        ));
    };
    movie_dictionary_of(source, *id)?;
    Ok(())
}

fn movie_activation<S: ObjectSource + ?Sized>(
    source: &S,
    value: Option<&Object>,
) -> Result<MovieAnnotationActivation> {
    let Some(value) = value else {
        return Ok(MovieAnnotationActivation::Boolean(true));
    };
    match source.resolve_shallow(Some(value))? {
        None | Some(Object::Null) => Ok(MovieAnnotationActivation::Boolean(true)),
        Some(Object::Boolean(flag)) => Ok(MovieAnnotationActivation::Boolean(flag)),
        Some(Object::Dictionary(dict)) => {
            if dict.entries().len() > MAX_ACTION_ENTRIES {
                return Err(Error::TooMany {
                    what: "a movie annotation activation dictionary's entries",
                    limit: MAX_ACTION_ENTRIES,
                });
            }
            Ok(MovieAnnotationActivation::Dictionary(dict))
        }
        _ => Err(Error::malformed(
            "a Movie annotation /A must be a boolean or an activation dictionary",
        )),
    }
}

impl Document {
    /// Read every `/Movie` annotation on page `index`, in `/Annots` order.
    ///
    /// Only `/Movie` annotations contribute an entry. `/Rect` is required;
    /// `/Movie` is required and must reference a valid movie dictionary
    /// (Table 306) through an indirect reference. An absent or null `/T` or
    /// `/Contents` reads as `None`; a present non-string value is refused as
    /// malformed, and text over the crate's text cap is refused with
    /// [`Error::TooMany`]. `/A` defaults to true and accepts a boolean or an
    /// activation dictionary. `/F` defaults to 0 and must be an integer when
    /// present.
    pub fn movie_annotations(&self, index: usize) -> Result<Vec<MovieAnnotation>> {
        let mut out = Vec::new();
        for (id, dict) in self.annotation_dicts(index)? {
            if dict.subtype() != "Movie" {
                continue;
            }
            if dict.entries().len() > MAX_ACTION_ENTRIES {
                return Err(Error::TooMany {
                    what: "a movie annotation dictionary's entries",
                    limit: MAX_ACTION_ENTRIES,
                });
            }
            let rect = match dict.get(b"Rect") {
                Some(value) => crate::navigate::rect_from_array(self, value)?,
                None => continue,
            };
            let movie = match dict.get(b"Movie") {
                Some(value) => match self.resolve_shallow(Some(value))? {
                    Some(Object::Dictionary(_)) => match value {
                        Object::Reference(id) => *id,
                        _ => {
                            return Err(Error::malformed(
                                "a Movie annotation /Movie must be an indirect reference to a movie dictionary",
                            ));
                        }
                    },
                    _ => {
                        return Err(Error::malformed(
                            "a Movie annotation /Movie must be an indirect reference to a movie dictionary",
                        ));
                    }
                },
                None => {
                    return Err(Error::malformed(
                        "a Movie annotation needs a /Movie dictionary reference",
                    ));
                }
            };
            let _dictionary = movie_dictionary_of(self, movie)?;
            let title = match dict.get(b"T") {
                Some(value) => match self.resolve_shallow(Some(value))? {
                    Some(Object::String(text)) => Some(crate::caps::text(&text)?),
                    Some(Object::Null) | None => None,
                    _ => {
                        return Err(Error::malformed("a Movie annotation /T must be a string"));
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
                            "a Movie annotation /Contents must be a string",
                        ));
                    }
                },
                None => None,
            };
            let activation = movie_activation(self, dict.get(b"A"))?;
            let flags = match dict.get(b"F") {
                Some(value) => match self.resolve_shallow(Some(value))? {
                    Some(Object::Integer(flags)) => flags,
                    Some(Object::Null) | None => 0,
                    _ => {
                        return Err(Error::malformed("a Movie annotation /F must be an integer"));
                    }
                },
                None => 0,
            };
            out.push(MovieAnnotation {
                id,
                rect,
                title,
                contents,
                movie,
                activation,
                flags,
            });
        }
        Ok(out)
    }

    /// Read one movie dictionary (§13.4 Table 306).
    ///
    /// `/F` is required and must be a valid file specification naming a
    /// non-empty file. `/Aspect`, when present, must be a positive finite
    /// number (or a two-element `[width height]` array of positive finite
    /// numbers). `/Rotate`, when present, must be an integer multiple of 90.
    /// `/Poster` must be a boolean or an indirect reference to a stream.
    pub fn movie_dictionary(&self, id: ObjectId) -> Result<MovieDictionary> {
        movie_dictionary_of(self, id)
    }
}
