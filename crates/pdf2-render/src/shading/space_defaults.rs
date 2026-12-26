//! Default colour spaces (`8.6.5.6`): `/DefaultGray`, `/DefaultRGB` and
//! `/DefaultCMYK` remap device colour spaces in content streams, images,
//! shadings and the bases of special colour spaces.

use super::space::{CmykFallback, Space, check_space_depth, color_in, parse_space};
use crate::Result;
use crate::canvas::Color;
use pdf2::{Document, Object};

/// The three device colour space families a default colour space can remap
/// (`8.6.5.6`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DeviceKind {
    Gray,
    Rgb,
    Cmyk,
}

impl DeviceKind {
    pub(crate) fn of_name(name: &[u8]) -> Option<Self> {
        match name {
            b"DeviceGray" | b"G" => Some(Self::Gray),
            b"DeviceRGB" | b"RGB" => Some(Self::Rgb),
            b"DeviceCMYK" | b"CMYK" => Some(Self::Cmyk),
            _ => None,
        }
    }

    pub(crate) fn space(self) -> Space {
        match self {
            Self::Gray => Space::Gray,
            Self::Rgb => Space::Rgb,
            Self::Cmyk => Space::Cmyk,
        }
    }

    pub(crate) fn components(self) -> usize {
        match self {
            Self::Gray => 1,
            Self::Rgb => 3,
            Self::Cmyk => 4,
        }
    }

    fn default_key(self) -> &'static [u8] {
        match self {
            Self::Gray => b"DefaultGray",
            Self::Rgb => b"DefaultRGB",
            Self::Cmyk => b"DefaultCMYK",
        }
    }

    /// The initial colour of a freshly selected device space (`8.6.8` Table 74).
    pub(crate) fn initial_colour(self) -> Color {
        match self {
            Self::Cmyk => Color::from_cmyk(0.0, 0.0, 0.0, 1.0),
            Self::Gray | Self::Rgb => Color::BLACK,
        }
    }
}

/// The `/Resources /ColorSpace` subdictionary, when the resources carry one.
fn colour_space_resources(
    document: &Document,
    resources: &pdf2::Dictionary,
) -> Option<pdf2::Dictionary> {
    let entry = crate::image::resolve(document, resources.get(b"ColorSpace")).ok()?;
    match entry {
        Object::Dictionary(spaces) => Some(spaces),
        _ => None,
    }
}

/// The default colour space for `kind` from the current resources (`8.6.5.6`),
/// parsed and checked for the component count the device space had. A default
/// that does not parse or does not match that count is ignored, leaving the
/// device space in place.
pub(crate) fn default_device_space(
    document: &Document,
    resources: &pdf2::Dictionary,
    kind: DeviceKind,
) -> Option<Space> {
    let spaces = colour_space_resources(document, resources)?;
    let entry = spaces.get(kind.default_key())?;
    let remapped = remap_at(document, Some(resources), entry, 0, &[None, None, None]).ok()?;
    let space = parse_space(document, &remapped).ok()?;
    (space.components() == kind.components()
        && !matches!(
            space,
            Space::Pattern | Space::Indexed { .. } | Space::Lab { .. }
        ))
    .then_some(space)
}

/// Whether the current resources name a default for one device space.
#[cfg(feature = "icc-default-cmyk")]
pub(crate) fn has_default_colour_space(
    document: &Document,
    resources: &pdf2::Dictionary,
    kind: DeviceKind,
) -> bool {
    colour_space_resources(document, resources)
        .is_some_and(|spaces| spaces.get(kind.default_key()).is_some())
}

/// Resolve the object-less CMYK fallback from the inputs already carried by a
/// shading parser. An explicit default or catalog CMYK profile wins first.
pub(crate) fn bundled_cmyk_fallback(
    document: &Document,
    resources: Option<&pdf2::Dictionary>,
    output_profiles: &[Option<pdf2::ObjectId>; 3],
) -> CmykFallback {
    #[cfg(feature = "icc-default-cmyk")]
    {
        if output_profiles[2].is_some()
            || resources.is_some_and(|resources| {
                has_default_colour_space(document, resources, DeviceKind::Cmyk)
            })
        {
            return None;
        }
        crate::icc::bundled_cmyk()
    }
    #[cfg(not(feature = "icc-default-cmyk"))]
    {
        let _ = (document, resources, output_profiles);
        None
    }
}

/// Whether the current resources remap any device colour space (8.6.5.6).
pub(crate) fn has_default_colour_spaces(document: &Document, resources: &pdf2::Dictionary) -> bool {
    let Some(spaces) = colour_space_resources(document, resources) else {
        return false;
    };
    [b"DefaultGray".as_slice(), b"DefaultRGB", b"DefaultCMYK"]
        .iter()
        .any(|key| spaces.get(key).is_some())
}

/// Replace device colour spaces with the current resource dictionary's
/// `/DefaultGray`, `/DefaultRGB` and `/DefaultCMYK` entries (`8.6.5.6`),
/// including the base of `/Indexed`, the alternate of `/Separation` and
/// `/DeviceN`, and the underlying space of `/Pattern`.
/// Remap device spaces, using catalog output-intent profile ids only where the
/// resources do not name an explicit `/Default*` space.
pub(crate) fn remap_device_space_with_profiles(
    document: &Document,
    resources: Option<&pdf2::Dictionary>,
    object: &Object,
    output_profiles: &[Option<pdf2::ObjectId>; 3],
) -> Result<Object> {
    remap_at(document, resources, object, 0, output_profiles)
}

fn remap_at(
    document: &Document,
    resources: Option<&pdf2::Dictionary>,
    object: &Object,
    depth: usize,
    output_profiles: &[Option<pdf2::ObjectId>; 3],
) -> Result<Object> {
    check_space_depth(depth)?;
    let object = match object {
        Object::Reference(id) => document.get_object(*id)?,
        other => other.clone(),
    };
    match object {
        Object::Name(name) => {
            if let Some(kind) = DeviceKind::of_name(&name) {
                if let Some(resources) = resources
                    && let Some(spaces) = colour_space_resources(document, resources)
                    && let Some(entry) = spaces.get(kind.default_key())
                {
                    return Ok(entry.clone());
                }
                let slot = match kind {
                    DeviceKind::Gray => 0,
                    DeviceKind::Rgb => 1,
                    DeviceKind::Cmyk => 2,
                };
                if let Some(id) = output_profiles[slot] {
                    return Ok(Object::Array(vec![
                        Object::Name(b"ICCBased".to_vec()),
                        Object::Reference(id),
                    ]));
                }
            }
            Ok(Object::Name(name))
        }
        Object::Array(mut items) => {
            let family = items
                .first()
                .and_then(Object::as_name)
                .unwrap_or(b"")
                .to_vec();
            let child = match family.as_slice() {
                b"Indexed" | b"I" => Some(1),
                b"Separation" | b"DeviceN" => Some(2),
                b"Pattern" => Some(1),
                _ => None,
            };
            if let Some(index) = child
                && let Some(inner) = items.get(index).cloned()
            {
                // A malformed or cyclic chain is left for `parse_space` to
                // refuse by name; remapping itself never makes a space fatal.
                let mapped = remap_at(document, resources, &inner, depth + 1, output_profiles)
                    .unwrap_or(inner);
                if let Some(slot) = items.get_mut(index) {
                    *slot = mapped;
                }
            }
            Ok(Object::Array(items))
        }
        other => Ok(other),
    }
}

/// The initial colour for a space reached from a device-space name. Preserve
/// that origin through default/output remapping so DeviceCMYK starts at K=1.
pub(crate) fn initial_device_colour(kind: Option<DeviceKind>, space: &Space) -> Color {
    #[cfg(feature = "icc-default-cmyk")]
    if kind == Some(DeviceKind::Cmyk) && matches!(space, Space::Icc(_)) {
        return color_in(space, &[0.0, 0.0, 0.0, 1.0]);
    }
    #[cfg(not(feature = "icc-default-cmyk"))]
    let _ = kind;
    initial_colour(space)
}

/// The initial colour a colour space starts with when `cs`/`CS` selects it
/// (`8.6.8` Table 74).
pub(crate) fn initial_colour(space: &Space) -> Color {
    match space {
        Space::Pattern => Color::BLACK,
        Space::Cmyk => DeviceKind::Cmyk.initial_colour(),
        Space::Gray | Space::Rgb | Space::CalGray(_) | Space::CalRgb(_) => Color::BLACK,
        Space::Separation { .. } | Space::DeviceN { .. } => {
            let values = vec![1.0; space.components()];
            color_in(space, &values)
        }
        Space::Indexed { .. } => color_in(space, &[0.0]),
        #[cfg(feature = "icc")]
        Space::Icc(_) => {
            let values = vec![0.0; space.components()];
            color_in(space, &values)
        }
        Space::Lab { .. } => {
            let values = vec![0.0; 3];
            color_in(space, &values)
        }
    }
}
