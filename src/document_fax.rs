//! `/CCITTFaxDecode` as the terminal stage of a filter chain (`7.4.6`).
//!
//! The byte filters before it (ASCIIHex, ASCII85, Flate, LZW, RunLength) are
//! plain stream filters; the fax decoder is a bitmap codec dispatched last,
//! after those have produced the compressed fax bytes.

use alloc::vec;
use alloc::vec::Vec;

use crate::document::Document;
use crate::error::Result;
use crate::filter::{self, Filter, FilterSpec};
use crate::object::{Dictionary, Object};

impl Document {
    /// Decode a stream whose terminal `/Filter` is `/CCITTFaxDecode`, after
    /// unwinding any byte filters ahead of it. `None` when the chain does not
    /// end in a fax decoder.
    pub(crate) fn decode_fax_chain(
        &self,
        resolved: &Dictionary,
        data: &[u8],
        limit: usize,
    ) -> Result<Option<Vec<u8>>> {
        let names = match resolved.get(b"Filter") {
            None | Some(Object::Null) => return Ok(None),
            Some(Object::Name(name)) => vec![name.clone()],
            Some(Object::Array(items)) => {
                let mut names = Vec::with_capacity(items.len());
                for item in items {
                    let Object::Name(name) = item else {
                        return Ok(None);
                    };
                    names.push(name.clone());
                }
                names
            }
            Some(_) => return Ok(None),
        };
        let Some((last, prefix)) = names.split_last() else {
            return Ok(None);
        };
        if last.as_slice() != b"CCITTFaxDecode" && last.as_slice() != b"CCF" {
            return Ok(None);
        }
        let parms_object = resolved.get(b"DecodeParms");
        let parms_at = |index: usize| -> Option<Dictionary> {
            match parms_object {
                Some(Object::Dictionary(dict)) if index == 0 => Some(dict.clone()),
                Some(Object::Array(items)) => match items.get(index) {
                    Some(Object::Dictionary(dict)) => Some(dict.clone()),
                    _ => None,
                },
                _ => None,
            }
        };
        let mut specs = Vec::with_capacity(prefix.len());
        for (index, name) in prefix.iter().enumerate() {
            let filter = Filter::from_name(name)?;
            if matches!(
                filter,
                Filter::FlateDecode
                    | Filter::LzwDecode
                    | Filter::AsciiHexDecode
                    | Filter::Ascii85Decode
                    | Filter::RunLengthDecode
            ) {
                specs.push(FilterSpec {
                    filter,
                    parms: parms_at(index),
                });
            } else {
                return Ok(None);
            }
        }
        let fax_data = if specs.is_empty() {
            data.to_vec()
        } else {
            filter::decode_chain_with_limit(data, &specs, limit)?
        };
        let fax_parms = parms_at(prefix.len());
        filter::fax_decode(&fax_data, fax_parms.as_ref(), limit).map(Some)
    }
}
