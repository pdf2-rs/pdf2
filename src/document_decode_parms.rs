//! Resolution of indirect scalar entries in a stream's `/DecodeParms`.

use crate::document::Document;
use crate::error::Result;
use crate::object::{Dictionary, Object};
use alloc::vec::Vec;

impl Document {
    /// Resolve indirect scalar values in `/DecodeParms` dictionaries.
    ///
    /// The filter decoders read `Predictor`, `Columns`, `Colors`,
    /// `BitsPerComponent`, `EarlyChange` and the fax parameters as direct
    /// integers or booleans, but PDF allows any dictionary entry to be an
    /// indirect reference. An unresolved `/Predictor` silently fell back to 1
    /// and returned predictor-coded rows as image or content bytes. Only
    /// scalar targets are fetched: cloning an arbitrary array or stream named
    /// by a parameter would turn a small stream into unbounded work.
    pub(crate) fn resolve_decode_parms_values(&self, object: Object) -> Result<Object> {
        match object {
            Object::Dictionary(dict) => {
                Ok(Object::Dictionary(self.resolve_decode_parms_dict(dict)?))
            }
            Object::Array(items) => {
                let mut resolved = Vec::with_capacity(items.len());
                for item in items {
                    resolved.push(match item {
                        Object::Dictionary(dict) => {
                            Object::Dictionary(self.resolve_decode_parms_dict(dict)?)
                        }
                        other => other,
                    });
                }
                Ok(Object::Array(resolved))
            }
            other => Ok(other),
        }
    }

    /// Clone one `/DecodeParms` dictionary, replacing scalar indirect entries
    /// with the values they name.
    fn resolve_decode_parms_dict(&self, dict: Dictionary) -> Result<Dictionary> {
        let mut resolved = Dictionary::new();
        for (key, value) in dict.entries() {
            let value = match value {
                Object::Reference(id) => {
                    let scalar = self.with_object(*id, |object| match object {
                        Object::Integer(number) => Ok(Some(Object::Integer(*number))),
                        Object::Real(number) => Ok(Some(Object::Real(*number))),
                        Object::Boolean(flag) => Ok(Some(Object::Boolean(*flag))),
                        Object::Name(name) => Ok(Some(Object::Name(name.clone()))),
                        Object::Null => Ok(Some(Object::Null)),
                        _ => Ok(None),
                    })?;
                    scalar.unwrap_or_else(|| value.clone())
                }
                other => other.clone(),
            };
            resolved.insert(key.clone(), value);
        }
        Ok(resolved)
    }
}
