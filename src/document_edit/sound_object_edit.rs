//! Sound object stream dictionary authoring (§13.3, Table 305).

use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId, Stream};
use crate::sound_object::{SOUND_OBJECT_MAX_ENTRIES, SoundObject};

const SOUND_OBJECT_KEYS: [&[u8]; 7] = [b"Type", b"R", b"C", b"B", b"E", b"CO", b"CP"];

fn check_entries(dict: &Dictionary) -> Result<()> {
    if dict.entries().len() > SOUND_OBJECT_MAX_ENTRIES {
        return Err(Error::TooMany {
            what: "a sound object dictionary's entries",
            limit: SOUND_OBJECT_MAX_ENTRIES,
        });
    }
    Ok(())
}

fn sound_stream_for_edit(edit: &MutableDocument, id: ObjectId) -> Result<Stream> {
    let Object::Stream(stream) = edit.get_object(id)? else {
        return Err(Error::malformed("a sound object must be a stream"));
    };
    check_entries(stream.dict())?;
    Ok(stream)
}

impl MutableDocument {
    /// Replace the Table 305 entries of the sound object stream at `id`
    /// (§13.3).
    ///
    /// `/Type`, `/R`, `/C`, `/B` and `/E` are written and absent `/CO` and
    /// `/CP` are removed. The model is validated first; unrelated stream
    /// dictionary keys and the raw stream bytes are preserved, and the
    /// dictionary may not grow past 4096 entries. Validation failures leave
    /// the document unchanged.
    pub fn set_sound_object(&mut self, id: ObjectId, sound: &SoundObject) -> Result<()> {
        sound.validate()?;
        let mut stream = sound_stream_for_edit(self, id)?;
        let dict = stream.dict_mut();
        dict.insert("Type", Object::name("Sound"));
        dict.insert("R", Object::Real(sound.rate));
        dict.insert("C", Object::Integer(i64::from(sound.channels)));
        dict.insert("B", Object::Integer(i64::from(sound.bits_per_sample)));
        dict.insert("E", Object::name(sound.encoding.as_str()));
        match &sound.compression {
            Some(compression) => {
                dict.insert("CO", Object::name(compression.as_str()));
            }
            None => {
                dict.remove(b"CO");
            }
        }
        match &sound.compression_parameters {
            Some(params) => {
                dict.insert("CP", Object::Dictionary(params.clone()));
            }
            None => {
                dict.remove(b"CP");
            }
        }
        check_entries(stream.dict())?;
        self.set_object(id, Object::Stream(stream));
        Ok(())
    }

    /// Remove every Table 305 entry from the sound object stream at `id`
    /// (§13.3).
    ///
    /// Removes `/Type`, `/R`, `/C`, `/B`, `/E`, `/CO` and `/CP`, preserving
    /// unrelated stream dictionary keys and the raw stream bytes. A missing or
    /// non-stream object and a dictionary over 4096 entries are refused.
    pub fn clear_sound_object(&mut self, id: ObjectId) -> Result<()> {
        let mut stream = sound_stream_for_edit(self, id)?;
        let dict = stream.dict_mut();
        for key in SOUND_OBJECT_KEYS {
            dict.remove(key);
        }
        check_entries(stream.dict())?;
        self.set_object(id, Object::Stream(stream));
        Ok(())
    }
}
