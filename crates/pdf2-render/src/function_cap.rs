//! Bound sampled-function table sizes before evaluation.

use pdf2::{Dictionary, Document, Stream};

use crate::{Error, Result};

/// The sample values of a sampled function, packed at `bits` per sample.
///
/// The `u32` sample table and the `f64` values `decode_table` will build scale
/// with the stream's decoded bytes; refuse that allocation once it exceeds the
/// document's decoded-bytes budget, before allocating either vector.
pub(crate) fn unpack_samples(
    document: &Document,
    stream: &Stream,
    bits: u8,
    limit: usize,
    outputs: usize,
) -> Result<Vec<u32>> {
    let data = document.decode_stream(stream)?;
    if bits == 0 || bits > 32 {
        return Err(Error::malformed("a /BitsPerSample outside 1 to 32"));
    }
    let bits = u32::from(bits);
    let count = limit.min(data.len().saturating_mul(8) / usize::try_from(bits).unwrap_or(1));
    let table_bytes = count
        .checked_mul(4 + 8)
        .and_then(|bytes| bytes.checked_add(outputs.saturating_mul(8)))
        .ok_or_else(|| crate::decode_util::limit_error(document, "a sampled function table"))?;
    crate::decode_util::check_allocation(document, Some(table_bytes), "a sampled function table")?;
    let mut samples = Vec::with_capacity(count);
    let mut accumulator: u64 = 0;
    let mut held = 0u32;
    let mask = if bits == 32 {
        u64::from(u32::MAX)
    } else {
        (1u64 << bits) - 1
    };
    for byte in &data {
        accumulator = (accumulator << 8) | u64::from(*byte);
        held += 8;
        while held >= bits {
            if samples.len() >= limit {
                return Ok(samples);
            }
            let shift = held - bits;
            samples.push(((accumulator >> shift) & mask) as u32);
            held -= bits;
        }
    }
    Ok(samples)
}

const MAX_SAMPLE_COUNT: usize = 1 << 24;
const MAX_DIMENSIONS: usize = 32;

pub(crate) fn sizes(dict: &Dictionary) -> Result<Vec<usize>> {
    let sizes = crate::function::integers(dict, b"Size")?;
    if sizes.len() > MAX_DIMENSIONS {
        return Err(Error::TooMany {
            what: "sampled function dimensions",
            limit: MAX_DIMENSIONS,
        });
    }
    let mut total = 1_usize;
    for &size in &sizes {
        if size == 0 {
            return Err(Error::malformed("a sampled function /Size entry is zero"));
        }
        total = total.checked_mul(size).ok_or(Error::TooMany {
            what: "sampled function samples",
            limit: MAX_SAMPLE_COUNT,
        })?;
        if total > MAX_SAMPLE_COUNT {
            return Err(Error::TooMany {
                what: "sampled function samples",
                limit: MAX_SAMPLE_COUNT,
            });
        }
    }
    Ok(sizes)
}

#[cfg(test)]
mod tests {
    use super::sizes;
    use pdf2::{Dictionary, Object};

    #[test]
    fn oversized_dimension_list_is_refused() {
        let mut dict = Dictionary::new();
        dict.insert(
            "Size",
            Object::Array((0..33).map(|_| Object::Integer(1)).collect()),
        );
        assert!(matches!(
            sizes(&dict),
            Err(crate::Error::TooMany {
                what: "sampled function dimensions",
                limit: 32
            })
        ));
    }

    #[test]
    fn oversized_sample_table_is_refused() {
        let mut dict = Dictionary::new();
        dict.insert(
            "Size",
            Object::Array(vec![Object::Integer(100_000), Object::Integer(100_000)]),
        );
        assert!(matches!(
            sizes(&dict),
            Err(crate::Error::TooMany {
                what: "sampled function samples",
                limit: 16_777_216
            })
        ));
    }
}
