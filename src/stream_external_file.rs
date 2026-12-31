//! Stream external-file dictionary entries (§7.3.8.1, Table 5).
//!
//! A stream whose data lives in an external file names that file with `/F`,
//! the filters applied to the file with `/FFilter`, their parameters with
//! `/FDecodeParms`, and the expected file length with `/DL`. The parallel
//! [`ExternalStreamFile`] model reads those four entries and is written back by
//! [`MutableDocument::set_stream_external_file`](crate::MutableDocument::set_stream_external_file)
//! and
//! [`MutableDocument::clear_stream_external_file`](crate::MutableDocument::clear_stream_external_file).

use alloc::string::String;
use alloc::vec::Vec;

use crate::caps;
use crate::document::Document;
use crate::error::{Error, Result};
use crate::filter::{Filter, FilterSpec, MAX_FILTER_CHAIN, Predictor};
use crate::object::{Dictionary, Object, ObjectId};

/// Maximum entries accepted in a stream dictionary carrying external-file
/// entries and in one `/FDecodeParms` dictionary.
pub const EXTERNAL_STREAM_FILE_MAX_ENTRIES: usize = 4096;

/// The external-file entries of a stream dictionary (§7.3.8.1, Table 5).
///
/// `/F` is required. `/FFilter` and `/FDecodeParms` are represented as one
/// [`FilterSpec`] chain, empty when `/FFilter` is absent; `/DL` is `None` when
/// absent.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ExternalStreamFile {
    /// `/F`: the file specification string naming the external file.
    pub file: String,
    /// `/FFilter` and `/FDecodeParms`: the filter chain applied to the file,
    /// with canonical filter names and paired decode parameters.
    pub filters: Vec<FilterSpec>,
    /// `/DL`: the expected length of the external file in bytes; absent when
    /// the entry is missing or null.
    pub length: Option<i64>,
}

fn check_entries(dict: &Dictionary, what: &'static str) -> Result<()> {
    if dict.entries().len() > EXTERNAL_STREAM_FILE_MAX_ENTRIES {
        return Err(Error::TooMany {
            what,
            limit: EXTERNAL_STREAM_FILE_MAX_ENTRIES,
        });
    }
    Ok(())
}

fn validate_filter_parms(spec: &FilterSpec) -> Result<()> {
    let Some(parms) = &spec.parms else {
        return Ok(());
    };
    check_entries(parms, "a /FDecodeParms dictionary's entries")?;
    validate_predictor(parms)?;
    if spec.filter == Filter::LzwDecode {
        match parms.get(b"EarlyChange") {
            None | Some(Object::Integer(0 | 1)) => {}
            Some(_) => return Err(Error::malformed("/EarlyChange must be 0 or 1")),
        }
    }
    Ok(())
}

fn validate_predictor(parms: &Dictionary) -> Result<()> {
    match parms.get(b"Predictor") {
        None | Some(Object::Null) => {}
        Some(Object::Integer(value)) => {
            let predictor =
                u8::try_from(*value).map_err(|_| Error::malformed("/Predictor out of range"))?;
            if !matches!(predictor, 1 | 2 | 10..=15) {
                return Err(Error::malformed("unsupported /Predictor"));
            }
        }
        Some(_) => return Err(Error::malformed("/Predictor must be an integer")),
    }
    Predictor::from_dict(Some(parms))?;
    Ok(())
}

/// Validate an external-file payload before any stream dictionary changes.
pub(crate) fn validate_external_stream_file(file: &ExternalStreamFile) -> Result<()> {
    if file.file.is_empty() {
        return Err(Error::malformed(
            "a stream external file /F must not be empty",
        ));
    }
    caps::check_text(&file.file)?;
    if file.filters.len() > MAX_FILTER_CHAIN {
        return Err(Error::TooMany {
            what: "a stream external file /FFilter entries",
            limit: MAX_FILTER_CHAIN,
        });
    }
    for spec in &file.filters {
        validate_filter_parms(spec)?;
    }
    if let Some(length) = file.length
        && length < 0
    {
        return Err(Error::malformed(
            "a stream external file /DL must be a non-negative integer",
        ));
    }
    Ok(())
}

fn file_spec_string(document: &Document, value: &Object) -> Result<String> {
    let resolved = document
        .resolve_shallow(Some(value))?
        .ok_or_else(|| Error::malformed("a stream external file needs /F"))?;
    let string = match resolved {
        Object::String(string) => string,
        Object::Dictionary(dict) => {
            check_entries(&dict, "a stream external file /F dictionary's entries")?;
            let Some(entry) = dict.get(b"UF").or_else(|| dict.get(b"F")) else {
                return Err(Error::malformed(
                    "a stream external file /F specification has no name",
                ));
            };
            match document.resolve_shallow(Some(entry))? {
                Some(Object::String(string)) => string,
                _ => {
                    return Err(Error::malformed(
                        "a stream external file /F specification name must be a string",
                    ));
                }
            }
        }
        _ => {
            return Err(Error::malformed(
                "a stream external file /F must be a string or file specification dictionary",
            ));
        }
    };
    let file = caps::text(&string)?;
    if file.is_empty() {
        return Err(Error::malformed(
            "a stream external file /F must not be empty",
        ));
    }
    Ok(file)
}

fn external_filters(document: &Document, dict: &Dictionary) -> Result<Vec<FilterSpec>> {
    let Some(filter) = dict.get(b"FFilter") else {
        return Ok(Vec::new());
    };
    let mut synthetic = Dictionary::new();
    synthetic.insert(b"Filter", filter.clone());
    if let Some(parms) = dict.get(b"FDecodeParms") {
        synthetic.insert(b"DecodeParms", parms.clone());
    }
    let resolved = document.resolve_stream_entries(&synthetic)?;
    let chain = FilterSpec::from_dict(&resolved)?;
    for spec in &chain {
        validate_filter_parms(spec)?;
    }
    Ok(chain)
}

impl Document {
    /// Read the external-file entries of the stream at `id` (§7.3.8.1,
    /// Table 5).
    ///
    /// The object must be a stream with `/F`; a missing, empty or non-string
    /// `/F` is refused, while a `/F` file specification dictionary is resolved
    /// preferring `/UF` over `/F`. `/FFilter` and `/FDecodeParms` are resolved
    /// through the document with the same filter-chain cap and predictor checks
    /// as stream decoding, `/DL` must be a non-negative integer, and a stream
    /// dictionary or decode-parameters dictionary over 4096 entries is refused.
    pub fn stream_external_file(&self, id: ObjectId) -> Result<ExternalStreamFile> {
        let object = self.get_object(id)?;
        let Object::Stream(stream) = &object else {
            return Err(Error::malformed(
                "a stream external file must be on a stream",
            ));
        };
        let dict = stream.dict();
        check_entries(dict, "a stream dictionary's entries")?;
        let Some(f_value) = dict.get(b"F") else {
            return Err(Error::malformed("a stream external file needs /F"));
        };
        let file = file_spec_string(self, f_value)?;
        let filters = external_filters(self, dict)?;
        let length = match dict.get(b"DL") {
            None => None,
            Some(value) => match self.resolve_shallow(Some(value))? {
                None | Some(Object::Null) => None,
                Some(Object::Integer(length)) if length >= 0 => Some(length),
                _ => {
                    return Err(Error::malformed(
                        "a stream external file /DL must be a non-negative integer",
                    ));
                }
            },
        };
        Ok(ExternalStreamFile {
            file,
            filters,
            length,
        })
    }
}
