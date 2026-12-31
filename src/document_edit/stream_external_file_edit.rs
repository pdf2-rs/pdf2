//! Stream external-file dictionary entry authoring (§7.3.8.1, Table 5).

use crate::document_edit::authoring_text::text_object;
use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::filter::FilterSpec;
use crate::object::{Dictionary, Object, ObjectId, Stream};
use crate::stream_external_file::{
    EXTERNAL_STREAM_FILE_MAX_ENTRIES, ExternalStreamFile, validate_external_stream_file,
};

const EXTERNAL_FILE_KEYS: [&[u8]; 4] = [b"F", b"FFilter", b"FDecodeParms", b"DL"];

fn check_entries(dict: &Dictionary) -> Result<()> {
    if dict.entries().len() > EXTERNAL_STREAM_FILE_MAX_ENTRIES {
        return Err(Error::TooMany {
            what: "a stream dictionary's entries",
            limit: EXTERNAL_STREAM_FILE_MAX_ENTRIES,
        });
    }
    Ok(())
}

fn external_stream_for_edit(edit: &MutableDocument, id: ObjectId) -> Result<Stream> {
    let Object::Stream(stream) = edit.get_object(id)? else {
        return Err(Error::malformed(
            "a stream external file must be on a stream",
        ));
    };
    check_entries(stream.dict())?;
    Ok(stream)
}

fn filter_objects(filters: &[FilterSpec]) -> (Object, Option<Object>) {
    if filters.len() == 1 {
        let spec = &filters[0];
        let filter = Object::name(spec.filter.name());
        let parms = spec
            .parms
            .as_ref()
            .map(|dict| Object::Dictionary(dict.clone()));
        return (filter, parms);
    }
    let names = filters
        .iter()
        .map(|spec| Object::name(spec.filter.name()))
        .collect();
    let has_parms = filters.iter().any(|spec| spec.parms.is_some());
    let parms = has_parms.then(|| {
        Object::Array(
            filters
                .iter()
                .map(|spec| match &spec.parms {
                    Some(dict) => Object::Dictionary(dict.clone()),
                    None => Object::Null,
                })
                .collect(),
        )
    });
    (Object::Array(names), parms)
}

impl MutableDocument {
    /// Set or clear the external-file entries of the stream at `id`
    /// (§7.3.8.1, Table 5).
    ///
    /// `Some(file)` writes `/F`, `/FFilter`, `/FDecodeParms` and `/DL`,
    /// removing optional entries the model leaves absent; `None` (or
    /// [`clear_stream_external_file`](Self::clear_stream_external_file))
    /// removes all four entries. The file specification must be non-empty and
    /// within the text cap, the filter chain at most 64 filters with valid
    /// predictor and LZW parameters, each decode-parameters dictionary at most
    /// 4096 entries, and `/DL` non-negative. Unrelated stream dictionary keys
    /// and the raw stream bytes are preserved, the resulting dictionary is
    /// capped at 4096 entries, and validation completes before the overlay
    /// changes so a refusal leaves the document unchanged.
    pub fn set_stream_external_file<'a>(
        &mut self,
        id: ObjectId,
        file: impl Into<Option<&'a ExternalStreamFile>>,
    ) -> Result<()> {
        let file = file.into();
        if let Some(file) = file {
            validate_external_stream_file(file)?;
        }
        let mut stream = external_stream_for_edit(self, id)?;
        let dict = stream.dict_mut();
        match file {
            Some(file) => {
                dict.insert("F", text_object(&file.file)?);
                if file.filters.is_empty() {
                    dict.remove(b"FFilter");
                    dict.remove(b"FDecodeParms");
                } else {
                    let (filters, parms) = filter_objects(&file.filters);
                    dict.insert("FFilter", filters);
                    match parms {
                        Some(parms) => {
                            dict.insert("FDecodeParms", parms);
                        }
                        None => {
                            dict.remove(b"FDecodeParms");
                        }
                    }
                }
                match file.length {
                    Some(length) => {
                        dict.insert("DL", Object::Integer(length));
                    }
                    None => {
                        dict.remove(b"DL");
                    }
                }
            }
            None => {
                for key in EXTERNAL_FILE_KEYS {
                    dict.remove(key);
                }
            }
        }
        check_entries(stream.dict())?;
        self.set_object(id, Object::Stream(stream));
        Ok(())
    }

    /// Remove `/F`, `/FFilter`, `/FDecodeParms` and `/DL` from the stream at
    /// `id` (§7.3.8.1, Table 5).
    ///
    /// Unrelated stream dictionary keys and the raw stream bytes are
    /// preserved. The object must be a stream whose dictionary is at most 4096
    /// entries; a missing or non-stream object is refused before any change.
    pub fn clear_stream_external_file(&mut self, id: ObjectId) -> Result<()> {
        self.set_stream_external_file(id, None)
    }
}
