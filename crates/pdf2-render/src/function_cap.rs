//! Bound sampled-function table sizes before evaluation.

use pdf2::Dictionary;

use crate::{Error, Result};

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
