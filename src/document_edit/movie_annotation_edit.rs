//! Authoring `/Movie` annotations and movie dictionaries (§12.5.6.17
//! Table 189, §13.4 Table 306).

use alloc::vec;

use super::annotation_author::validate_rect;
use super::annotation_build::BuiltAnnotation;
use super::text_object;
use crate::action_detail::MAX_ACTION_ENTRIES;
use crate::annotation_movie::{
    MovieAnnotationActivation, MoviePoster, movie_dictionary_of, validate_movie_aspect,
    validate_movie_rotation,
};
use crate::document::ObjectSource;
use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId};
use crate::page::Rect;

fn check_entries(dict: &Dictionary, what: &'static str) -> Result<()> {
    if dict.entries().len() > MAX_ACTION_ENTRIES {
        return Err(Error::TooMany {
            what,
            limit: MAX_ACTION_ENTRIES,
        });
    }
    Ok(())
}

fn file_object(file: &str) -> Result<Object> {
    if file.is_empty() {
        return Err(Error::malformed(
            "a movie dictionary file specification name is empty",
        ));
    }
    text_object(file)
}

fn poster_object(edit: &MutableDocument, poster: &MoviePoster) -> Result<Object> {
    match poster {
        MoviePoster::Boolean(flag) => Ok(Object::Boolean(*flag)),
        MoviePoster::Stream(id) => match edit.get_object(*id)? {
            Object::Stream(_) => Ok(Object::Reference(*id)),
            _ => Err(Error::malformed(
                "a movie dictionary /Poster must reference a stream",
            )),
        },
    }
}

fn activation_object(activation: &MovieAnnotationActivation) -> Result<Object> {
    match activation {
        MovieAnnotationActivation::Boolean(flag) => Ok(Object::Boolean(*flag)),
        MovieAnnotationActivation::Dictionary(dict) => {
            check_entries(dict, "a movie annotation activation dictionary's entries")?;
            Ok(Object::Dictionary(dict.clone()))
        }
    }
}

fn movie_dict(
    rect: Rect,
    movie: ObjectId,
    title: Option<&str>,
    contents: Option<&str>,
    activation: Option<&MovieAnnotationActivation>,
) -> Result<Dictionary> {
    let mut dict = Dictionary::new();
    dict.insert("Type", Object::name("Annot"));
    dict.insert("Subtype", Object::name("Movie"));
    dict.insert(
        "Rect",
        Object::Array(vec![
            Object::Real(rect.x0),
            Object::Real(rect.y0),
            Object::Real(rect.x1),
            Object::Real(rect.y1),
        ]),
    );
    dict.insert("Movie", Object::Reference(movie));
    dict.insert("F", Object::Integer(0));
    if let Some(title) = title {
        dict.insert("T", text_object(title)?);
    }
    if let Some(contents) = contents {
        dict.insert("Contents", text_object(contents)?);
    }
    if let Some(activation) = activation {
        dict.insert("A", activation_object(activation)?);
    }
    Ok(dict)
}

fn require_movie(edit: &MutableDocument, index: usize, annotation_index: usize) -> Result<()> {
    let (_, page_dict) = edit.editable_page(index)?;
    let items = edit.page_annotations(&page_dict)?;
    let entry = items.get(annotation_index).cloned();
    let dict = match entry {
        Some(Object::Reference(id)) => edit.get_object(id)?.as_dict().cloned(),
        Some(Object::Dictionary(dict)) => Some(dict),
        _ => None,
    };
    let subtype = match dict.as_ref().and_then(|dict| dict.get(b"Subtype")).cloned() {
        Some(value) => ObjectSource::resolve(edit, Some(&value))?,
        None => None,
    };
    if subtype
        .and_then(|value| value.as_name().map(|name| name.to_vec()))
        .as_deref()
        != Some(&b"Movie"[..])
    {
        return Err(Error::malformed(
            "the selected annotation is not a Movie annotation",
        ));
    }
    Ok(())
}

fn dictionary_for_edit(edit: &MutableDocument, id: ObjectId) -> Result<Dictionary> {
    let dict = edit
        .get_object(id)?
        .as_dict()
        .cloned()
        .ok_or_else(|| Error::malformed("the movie dictionary is not a dictionary"))?;
    check_entries(&dict, "a movie dictionary's entries")?;
    Ok(dict)
}

impl MutableDocument {
    /// Add a movie dictionary (§13.4 Table 306) naming `file`.
    ///
    /// `/F` is written as the file specification string. `aspect` writes a
    /// positive finite `/Aspect`; `rotate` writes a multiple of 90 `/Rotate`;
    /// `poster` writes a boolean or stream-reference `/Poster`.
    pub fn add_movie_dictionary(
        &mut self,
        file: &str,
        aspect: Option<f64>,
        rotate: Option<i64>,
        poster: Option<&MoviePoster>,
    ) -> Result<ObjectId> {
        let file = file_object(file)?;
        if let Some(aspect) = aspect {
            validate_movie_aspect(aspect)?;
        }
        if let Some(rotate) = rotate {
            validate_movie_rotation(rotate)?;
        }
        let poster = match poster {
            Some(poster) => Some(poster_object(self, poster)?),
            None => None,
        };
        let mut dict = Dictionary::new();
        dict.insert("F", file);
        if let Some(aspect) = aspect {
            dict.insert("Aspect", Object::Real(aspect));
        }
        if let Some(rotate) = rotate {
            dict.insert("Rotate", Object::Integer(rotate));
        }
        if let Some(poster) = poster {
            dict.insert("Poster", poster);
        }
        self.try_add_object(Object::Dictionary(dict))
    }

    /// Set one movie dictionary's `/F` file specification name.
    ///
    /// The name must be non-empty and within the crate's text cap; every other
    /// dictionary key is preserved.
    pub fn set_movie_dictionary_file(&mut self, id: ObjectId, file: &str) -> Result<()> {
        let file = file_object(file)?;
        let mut dict = dictionary_for_edit(self, id)?;
        dict.insert("F", file);
        check_entries(&dict, "a movie dictionary's entries")?;
        self.set_object(id, Object::Dictionary(dict));
        Ok(())
    }

    /// Set or clear one movie dictionary's `/Aspect` ratio.
    ///
    /// The value must be positive and finite; `None` removes `/Aspect` and
    /// every other dictionary key is preserved.
    pub fn set_movie_dictionary_aspect(&mut self, id: ObjectId, aspect: Option<f64>) -> Result<()> {
        if let Some(aspect) = aspect {
            validate_movie_aspect(aspect)?;
        }
        let mut dict = dictionary_for_edit(self, id)?;
        match aspect {
            Some(aspect) => {
                dict.insert("Aspect", Object::Real(aspect));
            }
            None => {
                dict.remove(b"Aspect");
            }
        }
        check_entries(&dict, "a movie dictionary's entries")?;
        self.set_object(id, Object::Dictionary(dict));
        Ok(())
    }

    /// Set or clear one movie dictionary's `/Rotate` angle.
    ///
    /// The value must be a multiple of 90; `None` removes `/Rotate` and every
    /// other dictionary key is preserved.
    pub fn set_movie_dictionary_rotate(&mut self, id: ObjectId, rotate: Option<i64>) -> Result<()> {
        if let Some(rotate) = rotate {
            validate_movie_rotation(rotate)?;
        }
        let mut dict = dictionary_for_edit(self, id)?;
        match rotate {
            Some(rotate) => {
                dict.insert("Rotate", Object::Integer(rotate));
            }
            None => {
                dict.remove(b"Rotate");
            }
        }
        check_entries(&dict, "a movie dictionary's entries")?;
        self.set_object(id, Object::Dictionary(dict));
        Ok(())
    }

    /// Set or clear one movie dictionary's `/Poster` flag or stream reference.
    ///
    /// A stream reference must already exist and be a stream; `None` removes
    /// `/Poster` and every other dictionary key is preserved.
    pub fn set_movie_dictionary_poster(
        &mut self,
        id: ObjectId,
        poster: Option<&MoviePoster>,
    ) -> Result<()> {
        let value = match poster {
            Some(poster) => Some(poster_object(self, poster)?),
            None => None,
        };
        let mut dict = dictionary_for_edit(self, id)?;
        match value {
            Some(value) => {
                dict.insert("Poster", value);
            }
            None => {
                dict.remove(b"Poster");
            }
        }
        check_entries(&dict, "a movie dictionary's entries")?;
        self.set_object(id, Object::Dictionary(dict));
        Ok(())
    }

    /// Add a `/Movie` annotation covering `rect` that plays the movie
    /// dictionary `movie`.
    ///
    /// The movie dictionary must already exist and satisfy Table 306. `/F` is
    /// written as 0; `title` and `contents` write `/T` and `/Contents` when
    /// present; `activation` writes `/A` as a boolean or activation dictionary
    /// when present. The rectangle must be finite with positive width and
    /// height, and text over the crate's text cap is refused before anything
    /// is added.
    pub fn add_movie_annotation(
        &mut self,
        index: usize,
        rect: Rect,
        movie: ObjectId,
        title: Option<&str>,
        contents: Option<&str>,
        activation: Option<&MovieAnnotationActivation>,
    ) -> Result<ObjectId> {
        let rect = validate_rect(rect)?;
        movie_dictionary_of(self, movie)?;
        let dict = movie_dict(rect, movie, title, contents, activation)?;
        check_entries(&dict, "a movie annotation dictionary's entries")?;
        self.built_annotation(
            index,
            BuiltAnnotation {
                dict,
                appearance: None,
            },
        )
    }

    /// Set or clear one `/Movie` annotation's `/T` title string.
    ///
    /// `None` removes `/T`; every other annotation key is preserved.
    pub fn set_movie_annotation_title(
        &mut self,
        index: usize,
        annotation_index: usize,
        title: Option<&str>,
    ) -> Result<()> {
        let value = match title {
            Some(text) => Some(text_object(text)?),
            None => None,
        };
        require_movie(self, index, annotation_index)?;
        self.update_annotation(index, annotation_index, |dict| match &value {
            Some(value) => {
                dict.insert("T", value.clone());
            }
            None => {
                dict.remove(b"T");
            }
        })
    }

    /// Set or clear one `/Movie` annotation's `/Contents` text.
    ///
    /// `None` removes `/Contents`; every other annotation key is preserved.
    pub fn set_movie_annotation_contents(
        &mut self,
        index: usize,
        annotation_index: usize,
        contents: Option<&str>,
    ) -> Result<()> {
        let value = match contents {
            Some(text) => Some(text_object(text)?),
            None => None,
        };
        require_movie(self, index, annotation_index)?;
        self.update_annotation(index, annotation_index, |dict| match &value {
            Some(value) => {
                dict.insert("Contents", value.clone());
            }
            None => {
                dict.remove(b"Contents");
            }
        })
    }

    /// Replace one `/Movie` annotation's `/Movie` dictionary reference.
    ///
    /// The movie dictionary must already exist and satisfy Table 306; every
    /// other annotation key is preserved.
    pub fn set_movie_annotation_movie(
        &mut self,
        index: usize,
        annotation_index: usize,
        movie: ObjectId,
    ) -> Result<()> {
        movie_dictionary_of(self, movie)?;
        require_movie(self, index, annotation_index)?;
        self.update_annotation(index, annotation_index, |dict| {
            dict.insert("Movie", Object::Reference(movie));
        })
    }

    /// Set or clear one `/Movie` annotation's `/A` activation entry.
    ///
    /// A boolean or activation dictionary is written when `Some`; `None`
    /// removes `/A`, restoring the default true. Every other annotation key is
    /// preserved.
    pub fn set_movie_annotation_activation(
        &mut self,
        index: usize,
        annotation_index: usize,
        activation: Option<&MovieAnnotationActivation>,
    ) -> Result<()> {
        let value = match activation {
            Some(activation) => Some(activation_object(activation)?),
            None => None,
        };
        require_movie(self, index, annotation_index)?;
        self.update_annotation(index, annotation_index, |dict| match &value {
            Some(value) => {
                dict.insert("A", value.clone());
            }
            None => {
                dict.remove(b"A");
            }
        })
    }
}
