//! Colour spaces used by shadings, content streams and images (`8.6`).

use super::fast::clamped;
use super::lab::lab_color;
use crate::canvas::Color;
use crate::function::{EvalScratch, Function};
use crate::{Error, Result};
use pdf2::{Document, Object};

#[cfg(feature = "icc")]
pub(crate) type CmykFallback = Option<std::rc::Rc<crate::icc::Icc>>;
#[cfg(not(feature = "icc"))]
pub(crate) type CmykFallback = Option<()>;

#[derive(Debug, Clone)]
pub(crate) enum Space {
    Gray,
    Rgb,
    Cmyk,
    /// `/CalGray` (`8.6.5.3`): one gamma curve against a white point.
    CalGray(crate::cie::CalGray),
    /// `/CalRGB` (`8.6.5.4`): gamma-decoded components and a XYZ matrix.
    CalRgb(crate::cie::CalRgb),
    /// `/Lab` (`8.6.5.5`): CIE L*a*b* against the dictionary's white point.
    Lab {
        white: [f64; 3],
        range: [f64; 4],
    },
    /// `/ICCBased` (`8.6.5.5`), managed by `moxcms` with the `icc` feature.
    #[cfg(feature = "icc")]
    Icc(std::rc::Rc<crate::icc::Icc>),
    /// `/Separation` (8.6.6.4): one tint through its function.
    Separation {
        alternate: Box<Space>,
        tint: Function,
    },
    /// `/DeviceN` (8.6.6.5): N tint values through one function.
    DeviceN {
        alternate: Box<Space>,
        tint: Function,
        components: usize,
    },
    /// `/Indexed` (8.6.6.3): one index into a colour table in a base space.
    Indexed {
        base: Box<Space>,
        hival: usize,
        lookup: Vec<u8>,
    },
    /// `/Pattern` (8.6.6.2): paints nothing until `scn` names a pattern.
    Pattern,
}

impl Space {
    /// The number of components a colour in this space carries.
    pub(crate) fn components(&self) -> usize {
        match self {
            Self::Gray | Self::CalGray(_) | Self::Separation { .. } => 1,
            Self::Rgb | Self::CalRgb(_) | Self::Lab { .. } => 3,
            Self::Cmyk => 4,
            #[cfg(feature = "icc")]
            Self::Icc(profile) => profile.components(),
            Self::DeviceN { components, .. } => *components,
            Self::Indexed { .. } | Self::Pattern => 1,
        }
    }
}

/// Maximum nesting of `/Separation`, `/DeviceN` and `/ICCBased` alternates.
pub(crate) const MAX_SPACE_DEPTH: usize = 32;

/// Most colourants one `/DeviceN` space may carry (Table 133's measured limit).
pub(crate) const MAX_DEVICEN_COMPONENTS: usize = 32;

pub(crate) fn check_space_depth(depth: usize) -> Result<()> {
    if depth > MAX_SPACE_DEPTH {
        return Err(Error::malformed("a colour space nested too deeply"));
    }
    Ok(())
}

/// Resolve a colour space object, including the array forms a shading may use.
pub(crate) fn parse_space(document: &Document, object: &Object) -> Result<Space> {
    parse_space_at(document, object, 0, None)
}

/// Resolve a colour space with a direct, object-less fallback for DeviceCMYK.
/// Explicit ICCBased arrays never consult this fallback.
pub(crate) fn parse_space_with_fallback(
    document: &Document,
    object: &Object,
    fallback: CmykFallback,
) -> Result<Space> {
    parse_space_at(document, object, 0, fallback)
}

fn parse_space_at(
    document: &Document,
    object: &Object,
    depth: usize,
    fallback: CmykFallback,
) -> Result<Space> {
    check_space_depth(depth)?;
    let object = match object {
        Object::Reference(id) => document.get_object(*id)?,
        other => other.clone(),
    };
    match object {
        Object::Name(name) => match name.as_slice() {
            b"DeviceGray" | b"CalGray" => Ok(Space::Gray),
            b"DeviceRGB" | b"CalRGB" => Ok(Space::Rgb),
            b"DeviceCMYK" => {
                #[cfg(feature = "icc-default-cmyk")]
                if let Some(profile) = fallback {
                    return Ok(Space::Icc(profile));
                }
                Ok(Space::Cmyk)
            }
            _ => Err(Error::Unsupported {
                what: "a colour space other than Gray, RGB, CMYK, Separation or DeviceN",
            }),
        },
        Object::Array(items) => {
            let family = items
                .first()
                .and_then(Object::as_name)
                .unwrap_or(b"")
                .to_vec();
            match family.as_slice() {
                b"ICCBased" => return icc_based(document, &items, depth),
                b"Indexed" | b"I" => {
                    return parse_indexed(document, &items, depth, fallback);
                }
                b"Lab" => {
                    let (white, range) = crate::cie::lab_space(document, &items)?;
                    return Ok(Space::Lab { white, range });
                }
                b"CalGray" => {
                    return crate::cie::CalGray::from_array(document, &items).map(Space::CalGray);
                }
                b"CalRGB" => {
                    return crate::cie::CalRgb::from_array(document, &items).map(Space::CalRgb);
                }
                b"Separation" | b"DeviceN" => {}
                _ => {
                    return Err(Error::Unsupported {
                        what: "an array colour space other than ICCBased, Lab, Separation or DeviceN",
                    });
                }
            }
            let alternate_at = 2;
            let Some(alternate) = items.get(alternate_at) else {
                return Err(Error::malformed(
                    "a colour space array without an alternate",
                ));
            };
            let alternate = Box::new(parse_space_at(document, alternate, depth + 1, fallback)?);
            let Some(tint_object) = items.last() else {
                return Err(Error::malformed("a colour space array without a function"));
            };
            let tint = Function::parse(document, tint_object)?;
            let components = if family == b"DeviceN" {
                let Some(names) = items.get(1).and_then(Object::as_array) else {
                    return Err(Error::malformed("a /DeviceN space without colourants"));
                };
                if names.is_empty() {
                    return Err(Error::malformed("a /DeviceN space without colourants"));
                }
                if names.len() > MAX_DEVICEN_COMPONENTS {
                    return Err(Error::TooMany {
                        what: "a /DeviceN colour space's colourants",
                        limit: MAX_DEVICEN_COMPONENTS,
                    });
                }
                names.len()
            } else {
                1
            };
            match family.as_slice() {
                b"Separation" => Ok(Space::Separation { alternate, tint }),
                b"DeviceN" => Ok(Space::DeviceN {
                    alternate,
                    tint,
                    components,
                }),
                _ => Err(Error::Unsupported {
                    what: "an array colour space other than ICCBased, Separation or DeviceN",
                }),
            }
        }
        _ => Err(Error::malformed(
            "a colour space that is neither a name nor an array",
        )),
    }
}

/// How many components an `/ICCBased` profile declares, and the space that means.
pub(crate) fn icc_components(document: &Document, items: &[Object]) -> Result<Space> {
    icc_components_at(document, items, 0)
}

fn icc_components_at(document: &Document, items: &[Object], depth: usize) -> Result<Space> {
    check_space_depth(depth)?;
    let Some(Object::Reference(id)) = items.get(1) else {
        return Err(Error::malformed("an /ICCBased space without a stream"));
    };
    let profile = document.stream(*id)?;
    match profile.dict().get(b"N").and_then(Object::as_integer) {
        Some(1) => Ok(Space::Gray),
        Some(3) => Ok(Space::Rgb),
        Some(4) => Ok(Space::Cmyk),
        _ => match profile.dict().get(b"Alternate") {
            Some(alternate) => parse_space_at(document, alternate, depth + 1, None),
            None => Err(Error::Unsupported {
                what: "an /ICCBased colour space of a component count it cannot name",
            }),
        },
    }
}

fn icc_based(document: &Document, items: &[Object], depth: usize) -> Result<Space> {
    #[cfg(feature = "icc")]
    if let Some(profile) = crate::icc::parse(document, items, intent_of(document, items))? {
        return Ok(Space::Icc(std::rc::Rc::new(profile)));
    }
    icc_components_at(document, items, depth)
}

/// The `/Intent` an `/ICCBased` array states (`8.6.5.8`), defaulting to Perceptual.
#[cfg(feature = "icc")]
fn intent_of(document: &Document, items: &[Object]) -> i64 {
    let Some(Object::Reference(id)) = items.get(1) else {
        return 0;
    };
    document
        .stream(*id)
        .ok()
        .and_then(|stream| stream.dict().get(b"Intent").and_then(Object::as_integer))
        .filter(|value| (0..=3).contains(value))
        .unwrap_or(0)
}

/// Reusable buffers for the per-pixel tint evaluation `/Separation` and
/// `/DeviceN` paint with: the tint function's output and its evaluator scratch.
#[derive(Default)]
pub(crate) struct ColorScratch {
    value: Vec<f64>,
    eval: EvalScratch,
}

/// A colour in `space` from `values` (tints for `/Separation` and `/DeviceN`).
pub(crate) fn color_in(space: &Space, values: &[f64]) -> Color {
    color_in_intent(space, values, None)
}

/// A colour in `space` from `values`, converted through the ICC profile's
/// transform for `intent` when the space is `/ICCBased` and the caller states
/// one — the graphics state's current rendering intent (`8.6.5.8`). `None`
/// uses the intent the space was parsed with.
pub(crate) fn color_in_intent(space: &Space, values: &[f64], intent: Option<i64>) -> Color {
    match space {
        Space::Separation { .. } | Space::DeviceN { .. } | Space::Indexed { .. } => {
            let mut scratch = ColorScratch::default();
            color_in_scratch_intent(space, values, intent, &mut scratch)
        }
        _ => color_in_direct(space, values, intent),
    }
}

/// [`color_in`], reusing `scratch` across calls instead of allocating the tint
/// function's output and evaluator state per pixel.
pub(crate) fn color_in_scratch(space: &Space, values: &[f64], scratch: &mut ColorScratch) -> Color {
    color_in_scratch_intent(space, values, None, scratch)
}

/// [`color_in_scratch`] with the rendering intent the ICC transform reads.
fn color_in_scratch_intent(
    space: &Space,
    values: &[f64],
    intent: Option<i64>,
    scratch: &mut ColorScratch,
) -> Color {
    match space {
        Space::Separation { alternate, tint } => {
            tint.eval_into_scratch(&[clamped(values, 0)], &mut scratch.value, &mut scratch.eval);
            color_in_alternate(alternate, &scratch.value, intent)
        }
        Space::DeviceN {
            alternate, tint, ..
        } => {
            tint.eval_into_scratch(values, &mut scratch.value, &mut scratch.eval);
            color_in_alternate(alternate, &scratch.value, intent)
        }
        Space::Indexed {
            base,
            hival,
            lookup,
        } => indexed_color(base, *hival, lookup, values, scratch, intent),
        _ => color_in_direct(space, values, intent),
    }
}

/// Resolve an `/Indexed` colour component (8.6.6.3): a single value, rounded
/// to the nearest integer and clamped to `0..=hival`, selects one entry of
/// the colour table in the base space. A short table paints black.
fn indexed_color(
    base: &Space,
    hival: usize,
    lookup: &[u8],
    values: &[f64],
    scratch: &mut ColorScratch,
    intent: Option<i64>,
) -> Color {
    let raw = values.first().copied().unwrap_or(0.0);
    let clamped = if raw.is_finite() {
        raw.round().clamp(0.0, hival as f64)
    } else {
        0.0
    };
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let index = clamped as usize;
    let count = base.components();
    let start = index.saturating_mul(count);
    let table = lookup
        .get(start..start.saturating_add(count))
        .unwrap_or(&[]);
    if table.len() < count {
        return Color::BLACK;
    }
    if count <= 4 {
        let mut components = [0.0_f64; 4];
        for (slot, byte) in table.iter().enumerate() {
            components[slot] = f64::from(*byte) / 255.0;
        }
        color_in_scratch_intent(base, &components[..count], intent, scratch)
    } else {
        let mut components = vec![0.0_f64; count];
        for (slot, byte) in table.iter().enumerate() {
            components[slot] = f64::from(*byte) / 255.0;
        }
        color_in_scratch_intent(base, &components, intent, scratch)
    }
}

/// The `/hival` of an image's `/Indexed` array, defaulting to 255 when absent
/// or malformed so clamping keeps the permissive index range.
pub(crate) fn indexed_hival(document: &Document, object: Option<&Object>) -> usize {
    object
        .and_then(|object| resolve_object(document, object).ok())
        .and_then(|object| object.as_integer())
        .filter(|value| (0..=255).contains(value))
        .map_or(255, |value| usize::try_from(value).unwrap_or(255))
}

/// Read an `/Indexed` colour table: a string or a stream (`8.6.6.3`).
fn parse_indexed(
    document: &Document,
    items: &[Object],
    depth: usize,
    fallback: CmykFallback,
) -> Result<Space> {
    let Some(base_object) = items.get(1) else {
        return Err(Error::malformed("an /Indexed space without a base"));
    };
    let base = parse_space_at(document, base_object, depth + 1, fallback)?;
    if matches!(base, Space::Indexed { .. }) {
        return Err(Error::malformed(
            "an /Indexed space whose base is another /Indexed space",
        ));
    }
    let Some(hival_object) = items.get(2) else {
        return Err(Error::malformed("an /Indexed space without a /hival"));
    };
    let hival_object = resolve_object(document, hival_object)?;
    let hival = hival_object
        .as_integer()
        .filter(|value| (0..=255).contains(value))
        .ok_or_else(|| Error::malformed("an /Indexed /hival outside 0 to 255"))?;
    let hival = usize::try_from(hival).unwrap_or(0);
    let Some(lookup_object) = items.get(3) else {
        return Err(Error::malformed("an /Indexed space without a colour table"));
    };
    let mut lookup = indexed_lookup(document, lookup_object)?;
    let needed = (hival + 1)
        .checked_mul(base.components())
        .ok_or_else(|| Error::malformed("an /Indexed colour table overflow"))?;
    if lookup.len() < needed {
        return Err(Error::malformed(
            "an /Indexed colour table shorter than its /hival",
        ));
    }
    lookup.truncate(needed);
    Ok(Space::Indexed {
        base: Box::new(base),
        hival,
        lookup,
    })
}

/// Follow one indirect reference, as a colour space entry may be indirect.
fn resolve_object(document: &Document, object: &Object) -> Result<Object> {
    match object {
        Object::Reference(id) => document.get_object(*id),
        other => Ok(other.clone()),
    }
}

/// The bytes of an `/Indexed` colour table, a string or a stream.
fn indexed_lookup(document: &Document, object: &Object) -> Result<Vec<u8>> {
    match object {
        Object::String(string) => Ok(string.as_bytes().to_vec()),
        Object::Reference(id) => match document.get_object(*id)? {
            Object::String(string) => Ok(string.as_bytes().to_vec()),
            Object::Stream(_) => document.stream_data(*id),
            _ => Err(Error::malformed(
                "an /Indexed colour table that is neither a string nor a stream",
            )),
        },
        Object::Stream(stream) => Ok(stream.data().to_vec()),
        _ => Err(Error::malformed(
            "an /Indexed colour table that is neither a string nor a stream",
        )),
    }
}

/// The alternate of a separation's tint is a device or CIE space in practice;
/// a malformed nested tint falls back to [`color_in`] so it stays bounded.
fn color_in_alternate(space: &Space, values: &[f64], intent: Option<i64>) -> Color {
    match space {
        Space::Separation { .. } | Space::DeviceN { .. } | Space::Indexed { .. } => {
            color_in_intent(space, values, intent)
        }
        _ => color_in_direct(space, values, intent),
    }
}

fn color_in_direct(space: &Space, values: &[f64], intent: Option<i64>) -> Color {
    #[cfg(not(feature = "icc"))]
    let _ = intent;
    let at = |index: usize| clamped(values, index);
    match space {
        Space::Gray => Color::rgb(at(0), at(0), at(0)),
        Space::Rgb => Color::rgb(at(0), at(1), at(2)),
        Space::Cmyk => Color::from_cmyk(at(0), at(1), at(2), at(3)),
        Space::CalGray(cal) => cal.color(values),
        Space::CalRgb(cal) => cal.color(values),
        Space::Lab { white, range } => lab_color(values, *white, *range),
        #[cfg(feature = "icc")]
        Space::Icc(profile) => profile.color_with_intent(values, intent),
        Space::Separation { .. } | Space::DeviceN { .. } | Space::Indexed { .. } => {
            color_in_intent(space, values, intent)
        }
        Space::Pattern => Color::BLACK,
    }
}
