//! Page `/Resources /Shading` function dictionary details (§7.10, §8.7.4).
//!
//! [`Document::page_shading_function_details`] reads each named `/Shading`
//! resource's `/Function` as a typed [`FunctionDetail`], resolving the
//! dictionary or stream, its type-specific entries and nested type 3
//! `/Functions` with the other page resource readers' caps. The raw
//! [`ShadingFunction`](crate::ShadingFunction) model is unchanged.

use alloc::string::String;
use alloc::vec::Vec;

use crate::caps;
use crate::document::Document;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId};
use crate::page_inventory::{check_entries, resolve_subdict};
use crate::page_shading_function::{number_array, shading_resolve};

/// Deepest nested type 3 stitching function followed.
pub(crate) const MAX_FUNCTION_DEPTH: usize = 8;
/// Most function objects one read may visit across a type 3 `/Functions` tree.
pub(crate) const MAX_FUNCTION_NODES: usize = 4096;
/// Most sampled-function dimensions accepted.
pub(crate) const MAX_FUNCTION_DIMENSIONS: usize = 32;
/// Largest sampled-function sample table accepted.
pub(crate) const MAX_FUNCTION_SAMPLES: usize = 1 << 24;
/// Most decoded calculator-program bytes retained.
pub(crate) const MAX_FUNCTION_PROGRAM_BYTES: usize = 1 << 20;

/// A `/Function` dictionary or stream (§7.10), read with its type-specific
/// entries.
///
/// Read by [`Document::page_shading_function_details`]. `/FunctionType` is
/// `0` (sampled), `2` (exponential), `3` (stitching) or `4` (PostScript
/// calculator); the deprecated type `1` is refused by name. Only the entries
/// of the function's type are populated.
#[derive(Debug, Clone, PartialEq)]
pub struct FunctionDetail {
    /// The function's indirect object id, when reached through a reference.
    pub object: Option<ObjectId>,
    /// `/FunctionType` (`0`, `2`, `3` or `4`).
    pub function_type: u8,
    /// `/Domain`: the function's input domain, at least one finite pair.
    pub domain: Vec<f64>,
    /// `/Range`: the function's output range, when present.
    pub range: Option<Vec<f64>>,
    /// Type 0: `/Size`, the sample table dimensions, each at least one.
    pub size: Option<Vec<u32>>,
    /// Type 0: `/BitsPerSample` (`1`, `2`, `4`, `8`, `12`, `16`, `24`, `32`).
    pub bits_per_sample: Option<u32>,
    /// Type 0: `/Order`, the interpolation order, when present.
    pub order: Option<u32>,
    /// Type 0 and 3: `/Encode`, the sample or stitching encode mapping.
    pub encode: Option<Vec<f64>>,
    /// Type 0: `/Decode`, the sample decoding ranges.
    pub decode: Option<Vec<f64>>,
    /// Type 0: `/Interpolate`, whether to interpolate between samples.
    pub interpolate: Option<bool>,
    /// Type 2: `/C0`, the constant result when the input is zero.
    pub c0: Option<Vec<f64>>,
    /// Type 2: `/C1`, the constant result when the input is one.
    pub c1: Option<Vec<f64>>,
    /// Type 2: `/N`, the exponent.
    pub n: Option<f64>,
    /// Type 3: `/Functions`, the nested functions in array order.
    pub functions: Vec<FunctionDetail>,
    /// Type 3: `/Bounds`, the stitching breakpoints.
    pub bounds: Option<Vec<f64>>,
    /// Type 4: the decoded PostScript calculator program, within the program cap.
    pub program: Option<String>,
}

/// One named `/Resources /Shading` resource's `/Function` (§7.10, Table 77).
#[derive(Debug, Clone, PartialEq)]
pub struct ShadingFunctionDetail {
    /// Resource name in `/Resources /Shading`.
    pub name: String,
    /// The shading's indirect object id, when the resource entry is a reference.
    pub object: Option<ObjectId>,
    /// The shading's `/Function`, resolved and read as a [`FunctionDetail`].
    pub function: FunctionDetail,
}

fn optional_array(
    document: &Document,
    dict: &Dictionary,
    key: &[u8],
    what: &'static str,
) -> Result<Option<Vec<f64>>> {
    let Some(value) = dict.get(key) else {
        return Ok(None);
    };
    if shading_resolve(document, value)?.is_none() {
        return Ok(None);
    }
    Ok(Some(number_array(document, value, what)?))
}

fn pairs_array(
    document: &Document,
    dict: &Dictionary,
    key: &[u8],
    what: &'static str,
) -> Result<Option<Vec<f64>>> {
    let Some(values) = optional_array(document, dict, key, what)? else {
        return Ok(None);
    };
    if values.len() % 2 != 0 || values.is_empty() {
        return Err(Error::malformed(what));
    }
    Ok(Some(values))
}

fn required_pairs(
    document: &Document,
    dict: &Dictionary,
    key: &[u8],
    what: &'static str,
) -> Result<Vec<f64>> {
    pairs_array(document, dict, key, what)?.ok_or_else(|| Error::malformed(what))
}

fn integer_entry(
    document: &Document,
    dict: &Dictionary,
    key: &[u8],
    what: &'static str,
) -> Result<Option<i64>> {
    let Some(value) = dict.get(key) else {
        return Ok(None);
    };
    match shading_resolve(document, value)? {
        None => Ok(None),
        Some(Object::Integer(number)) => Ok(Some(number)),
        Some(_) => Err(Error::malformed(what)),
    }
}

fn real_entry(
    document: &Document,
    dict: &Dictionary,
    key: &[u8],
    what: &'static str,
) -> Result<Option<f64>> {
    let Some(value) = dict.get(key) else {
        return Ok(None);
    };
    match shading_resolve(document, value)? {
        None => Ok(None),
        Some(Object::Integer(number)) => Ok(Some(number as f64)),
        Some(Object::Real(number)) if number.is_finite() => Ok(Some(number)),
        Some(_) => Err(Error::malformed(what)),
    }
}

fn boolean_entry(
    document: &Document,
    dict: &Dictionary,
    key: &[u8],
    what: &'static str,
) -> Result<Option<bool>> {
    let Some(value) = dict.get(key) else {
        return Ok(None);
    };
    match shading_resolve(document, value)? {
        None => Ok(None),
        Some(Object::Boolean(flag)) => Ok(Some(flag)),
        Some(_) => Err(Error::malformed(what)),
    }
}

fn sizes(document: &Document, dict: &Dictionary) -> Result<Vec<u32>> {
    let Some(value) = dict.get(b"Size") else {
        return Err(Error::malformed("a sampled function without /Size"));
    };
    let resolved = shading_resolve(document, value)?
        .ok_or_else(|| Error::malformed("a sampled function without /Size"))?;
    let Object::Array(items) = resolved else {
        return Err(Error::malformed(
            "a sampled function /Size must be an array",
        ));
    };
    if items.is_empty() {
        return Err(Error::malformed(
            "a sampled function /Size must not be empty",
        ));
    }
    if items.len() > MAX_FUNCTION_DIMENSIONS {
        return Err(Error::TooMany {
            what: "sampled function dimensions",
            limit: MAX_FUNCTION_DIMENSIONS,
        });
    }
    let mut sizes = Vec::with_capacity(items.len());
    let mut total: usize = 1;
    for item in &items {
        let Some(Object::Integer(size)) = shading_resolve(document, item)? else {
            return Err(Error::malformed(
                "a sampled function /Size entry must be a positive integer",
            ));
        };
        let size = u32::try_from(size)
            .ok()
            .filter(|size| *size >= 1)
            .ok_or_else(|| {
                Error::malformed("a sampled function /Size entry must be a positive integer")
            })?;
        total = total.checked_mul(size as usize).ok_or(Error::TooMany {
            what: "sampled function samples",
            limit: MAX_FUNCTION_SAMPLES,
        })?;
        if total > MAX_FUNCTION_SAMPLES {
            return Err(Error::TooMany {
                what: "sampled function samples",
                limit: MAX_FUNCTION_SAMPLES,
            });
        }
        sizes.push(size);
    }
    Ok(sizes)
}

fn read_function_detail(
    document: &Document,
    value: &Object,
    depth: usize,
    nodes: &mut usize,
) -> Result<FunctionDetail> {
    if depth > MAX_FUNCTION_DEPTH {
        return Err(Error::malformed("a stitching function nested too deeply"));
    }
    *nodes += 1;
    if *nodes > MAX_FUNCTION_NODES {
        return Err(Error::TooMany {
            what: "a stitching function's /Functions",
            limit: MAX_FUNCTION_NODES,
        });
    }
    let object = value.as_reference();
    let Some(resolved) = shading_resolve(document, value)? else {
        return Err(Error::malformed(
            "a /Function must be a function dictionary or stream",
        ));
    };
    let (dict, stream) = match &resolved {
        Object::Dictionary(dict) => (dict, None),
        Object::Stream(stream) => (stream.dict(), Some(stream)),
        _ => {
            return Err(Error::malformed(
                "a /Function must be a function dictionary or stream",
            ));
        }
    };
    check_entries(dict.entries().len(), "a function dictionary's entries")?;
    let function_type = match integer_entry(
        document,
        dict,
        b"FunctionType",
        "a /Function /FunctionType must be an integer",
    )? {
        Some(kind) => u8::try_from(kind)
            .ok()
            .filter(|kind| matches!(kind, 0 | 2 | 3 | 4))
            .ok_or_else(|| {
                if kind == 1 {
                    Error::Unsupported {
                        what: "type 1 (PDF 1.0 sampled) functions",
                    }
                } else {
                    Error::malformed("a /Function /FunctionType must be an integer from 0 to 4")
                }
            })?,
        None => return Err(Error::malformed("a /Function without /FunctionType")),
    };
    let domain = required_pairs(
        document,
        dict,
        b"Domain",
        "a /Function /Domain must be an array of finite number pairs",
    )?;
    let range = pairs_array(
        document,
        dict,
        b"Range",
        "a /Function /Range must be an array of finite number pairs",
    )?;
    let mut detail = FunctionDetail {
        object,
        function_type,
        domain,
        range,
        size: None,
        bits_per_sample: None,
        order: None,
        encode: None,
        decode: None,
        interpolate: None,
        c0: None,
        c1: None,
        n: None,
        functions: Vec::new(),
        bounds: None,
        program: None,
    };
    match function_type {
        0 => {
            detail.size = Some(sizes(document, dict)?);
            detail.bits_per_sample = match integer_entry(
                document,
                dict,
                b"BitsPerSample",
                "a /Function /BitsPerSample must be an integer",
            )? {
                Some(bits) => Some(
                    u32::try_from(bits)
                        .ok()
                        .filter(|bits| matches!(bits, 1 | 2 | 4 | 8 | 12 | 16 | 24 | 32))
                        .ok_or_else(|| {
                            Error::malformed(
                                "a /Function /BitsPerSample must be 1, 2, 4, 8, 12, 16, 24 or 32",
                            )
                        })?,
                ),
                None => None,
            };
            detail.order = match integer_entry(
                document,
                dict,
                b"Order",
                "a /Function /Order must be an integer",
            )? {
                Some(order) => Some(
                    u32::try_from(order)
                        .ok()
                        .filter(|order| *order >= 1)
                        .ok_or_else(|| {
                            Error::malformed("a /Function /Order must be a positive integer")
                        })?,
                ),
                None => None,
            };
            detail.encode = pairs_array(
                document,
                dict,
                b"Encode",
                "a /Function /Encode must be an array of finite number pairs",
            )?;
            detail.decode = pairs_array(
                document,
                dict,
                b"Decode",
                "a /Function /Decode must be an array of finite number pairs",
            )?;
            detail.interpolate = boolean_entry(
                document,
                dict,
                b"Interpolate",
                "a /Function /Interpolate must be a boolean",
            )?;
            if stream.is_none() {
                return Err(Error::malformed("a sampled function without a stream"));
            }
        }
        2 => {
            detail.c0 = optional_array(
                document,
                dict,
                b"C0",
                "a /Function /C0 must be an array of finite numbers",
            )?;
            detail.c1 = optional_array(
                document,
                dict,
                b"C1",
                "a /Function /C1 must be an array of finite numbers",
            )?;
            detail.n = Some(
                real_entry(
                    document,
                    dict,
                    b"N",
                    "a /Function /N must be a finite number",
                )?
                .ok_or_else(|| Error::malformed("an exponential function without /N"))?,
            );
        }
        3 => {
            detail.encode = pairs_array(
                document,
                dict,
                b"Encode",
                "a /Function /Encode must be an array of finite number pairs",
            )?;
            detail.bounds = optional_array(
                document,
                dict,
                b"Bounds",
                "a /Function /Bounds must be an array of finite numbers",
            )?;
            let Some(value) = dict.get(b"Functions") else {
                return Err(Error::malformed("a stitching function without /Functions"));
            };
            let resolved = shading_resolve(document, value)?
                .ok_or_else(|| Error::malformed("a stitching function without /Functions"))?;
            let Object::Array(items) = resolved else {
                return Err(Error::malformed(
                    "a stitching function /Functions must be an array",
                ));
            };
            check_entries(items.len(), "a stitching function's /Functions")?;
            let mut functions = Vec::with_capacity(items.len());
            for item in &items {
                functions.push(read_function_detail(document, item, depth + 1, nodes)?);
            }
            detail.functions = functions;
        }
        4 => {
            let Some(stream) = stream else {
                return Err(Error::malformed("a calculator function without a stream"));
            };
            let data = document.decode_stream_with_limit(stream, MAX_FUNCTION_PROGRAM_BYTES)?;
            detail.program = Some(String::from_utf8_lossy(&data).into_owned());
        }
        _ => unreachable!(),
    }
    Ok(detail)
}

impl Document {
    /// Read page `index`'s `/Resources /Shading` function dictionary details
    /// (§7.10, §8.7.4 Table 77).
    ///
    /// Returns one entry per named `/Shading` resource that carries a
    /// `/Function`, in dictionary order, resolving indirect resource maps,
    /// shading dictionaries, function references and nested type 3
    /// `/Functions`. An absent page `/Resources`, absent or null `/Shading`,
    /// a shading without a `/Function`, or a null `/Function` yields no
    /// detail. A function must be a dictionary or stream with `/FunctionType`
    /// `0`, `2`, `3` or `4` and a `/Domain` of finite number pairs; type 0
    /// requires `/Size` and a stream, type 2 requires `/N`, type 3 requires
    /// `/Functions`, and type 4 requires a stream. More than 4096 `/Shading`
    /// entries, function dictionary entries or `/Functions` values, names over
    /// 4096 bytes, a type 3 tree deeper than 8 or wider than 4096 nodes, and
    /// any other malformed or out-of-range value are refused.
    pub fn page_shading_function_details(
        &self,
        index: usize,
    ) -> Result<Vec<ShadingFunctionDetail>> {
        let resources = match self.with_page(index, |page| Ok(page.resources.clone()))? {
            Some(resources) => resources,
            None => return Ok(Vec::new()),
        };
        let Some(shadings) = resolve_subdict(
            self,
            Some(&resources),
            b"Shading",
            "/Resources /Shading must be a dictionary",
        )?
        else {
            return Ok(Vec::new());
        };
        check_entries(shadings.entries().len(), "/Shading entries")?;
        let mut details = Vec::with_capacity(shadings.entries().len());
        let mut nodes = 0;
        for (name, value) in shadings.iter() {
            if name.is_empty() {
                return Err(Error::malformed(
                    "a /Shading resource name must not be empty",
                ));
            }
            let name = caps::bytes(name)?;
            let object = value.as_reference();
            let Some(resolved) = shading_resolve(self, value)? else {
                continue;
            };
            let dict = match &resolved {
                Object::Dictionary(dict) => dict,
                Object::Stream(stream) => stream.dict(),
                _ => {
                    return Err(Error::malformed(
                        "a /Shading entry must be a dictionary or stream",
                    ));
                }
            };
            let Some(function) = dict.get(b"Function") else {
                continue;
            };
            if shading_resolve(self, function)?.is_none() {
                continue;
            }
            let function = read_function_detail(self, function, 0, &mut nodes)?;
            details.push(ShadingFunctionDetail {
                name,
                object,
                function,
            });
        }
        Ok(details)
    }
}
