//! Page `/Resources /ColorSpace` resource entries (§8.6.5 Tables 63–70).
//!
//! [`crate::Document::page_color_space_resources`] reads every named colour-space
//! resource in a page's effective `/Resources /ColorSpace` dictionary,
//! resolving indirect maps, entry values, profile streams and nested
//! references with the same bounds as the other page resource readers.
//! [`PageColorSpaceResource`] is the parallel authoring payload used by
//! [`crate::MutableDocument::set_page_color_space_resource`] and
//! [`crate::MutableDocument::clear_page_color_space_resource`].

use alloc::string::String;
use alloc::vec::Vec;

use crate::object::{Dictionary, Object, ObjectId};

/// Parsed details of one named page `/Resources /ColorSpace` entry.
#[derive(Debug, Clone, PartialEq)]
pub enum PageColorSpaceDetails {
    /// A bare colour-space name such as `/DeviceGray`, `/DeviceRGB`,
    /// `/DeviceCMYK` or `/Pattern`.
    Named,
    /// A `/CalGray` array (Table 63).
    CalGray(CalGrayColorSpace),
    /// A `/CalRGB` array (Table 64).
    CalRgb(CalRgbColorSpace),
    /// A `/Lab` array (Table 65).
    Lab(LabColorSpace),
    /// An `/ICCBased` array (Table 66).
    IccBased(IccBasedColorSpace),
    /// An `/Indexed` array (Table 67).
    Indexed(IndexedColorSpace),
    /// A `/Separation` array (Table 68).
    Separation(SeparationColorSpace),
    /// A `/DeviceN` array (Table 69).
    DeviceN(DeviceNColorSpace),
    /// A `/Pattern` array (Table 70).
    Pattern(PatternColorSpace),
    /// Any other family, preserved in [`PageColorSpaceResource::family`] and
    /// [`PageColorSpaceResource::color_space`].
    Other,
}

/// `/CalGray` colour space parameters (Table 63).
#[derive(Debug, Clone, PartialEq)]
pub struct CalGrayColorSpace {
    /// `/WhitePoint` CIE XYZ white point, absent when missing or null.
    pub white_point: Option<[f64; 3]>,
    /// `/BlackPoint` CIE XYZ black point, absent when missing or null.
    pub black_point: Option<[f64; 3]>,
    /// `/Gamma` gamma value, absent when missing or null.
    pub gamma: Option<f64>,
}

/// `/CalRGB` colour space parameters (Table 64).
#[derive(Debug, Clone, PartialEq)]
pub struct CalRgbColorSpace {
    /// `/WhitePoint` CIE XYZ white point, absent when missing or null.
    pub white_point: Option<[f64; 3]>,
    /// `/BlackPoint` CIE XYZ black point, absent when missing or null.
    pub black_point: Option<[f64; 3]>,
    /// `/Gamma` gamma values, absent when missing or null.
    pub gamma: Option<[f64; 3]>,
    /// `/Matrix` nine-entry linear transform, absent when missing or null.
    pub matrix: Option<[f64; 9]>,
}

/// `/Lab` colour space parameters (Table 65).
#[derive(Debug, Clone, PartialEq)]
pub struct LabColorSpace {
    /// `/WhitePoint` CIE XYZ white point, absent when missing or null.
    pub white_point: Option<[f64; 3]>,
    /// `/BlackPoint` CIE XYZ black point, absent when missing or null.
    pub black_point: Option<[f64; 3]>,
    /// `/Range` four bounds, absent when missing or null.
    pub range: Option<[f64; 4]>,
}

/// `/ICCBased` profile stream parameters (Table 66).
#[derive(Debug, Clone, PartialEq)]
pub struct IccBasedColorSpace {
    /// `/N` profile components: 1, 3 or 4.
    pub components: u8,
    /// `/Alternate` colour space, absent when missing or null.
    pub alternate: Option<Object>,
    /// `/Range` bounds, 2 × [`components`](Self::components) numbers, absent
    /// when missing or null.
    pub range: Option<Vec<f64>>,
    /// `/Metadata` metadata stream reference, absent when missing, null or
    /// a direct stream.
    pub metadata: Option<ObjectId>,
}

/// `/Indexed` colour space parameters (Table 67).
#[derive(Debug, Clone, PartialEq)]
pub struct IndexedColorSpace {
    /// Base colour space, resolved at the top level.
    pub base: Object,
    /// `/hival` maximum valid index in `0..=255`.
    pub hival: i64,
    /// Lookup table as written: a PDF string or a stream reference.
    pub lookup: Object,
}

/// `/Separation` colour space parameters (Table 68).
#[derive(Debug, Clone, PartialEq)]
pub struct SeparationColorSpace {
    /// Colorant name.
    pub colorant: String,
    /// Alternate colour space, resolved at the top level.
    pub alternate: Object,
    /// Tint transform as written: a function dictionary or stream reference.
    pub tint_transform: Object,
}

/// `/DeviceN` colour space parameters (Table 69).
#[derive(Debug, Clone, PartialEq)]
pub struct DeviceNColorSpace {
    /// Component colourant names.
    pub names: Vec<String>,
    /// Alternate colour space, resolved at the top level.
    pub alternate: Object,
    /// Tint transform as written: a function dictionary or stream reference.
    pub tint_transform: Object,
    /// `/Attributes` dictionary, absent when missing or null.
    pub attributes: Option<DeviceNAttributes>,
}

/// `/DeviceN` `/Attributes` dictionary entries (Table 84).
#[derive(Debug, Clone, PartialEq)]
pub struct DeviceNAttributes {
    /// `/Subtype`, such as `DeviceN` or `NChannel`.
    pub subtype: Option<String>,
    /// `/Colorants` dictionary, when present.
    pub colorants: Option<Dictionary>,
    /// `/Process` dictionary, when present.
    pub process: Option<Dictionary>,
}

/// `/Pattern` colour space parameters (Table 70).
#[derive(Debug, Clone, PartialEq)]
pub struct PatternColorSpace {
    /// Optional underlying colour space, resolved at the top level.
    pub base: Option<Object>,
}

/// One named page `/Resources /ColorSpace` resource (§8.6.5).
///
/// The entries are also the authoring payload for
/// [`crate::MutableDocument::set_page_color_space_resource`]: only
/// [`name`](Self::name) and [`color_space`](Self::color_space) are written;
/// [`object_id`](Self::object_id), [`family`](Self::family) and
/// [`details`](Self::details) are read-only and ignored when authoring.
#[derive(Debug, Clone, PartialEq)]
pub struct PageColorSpaceResource {
    /// Resource name in `/Resources /ColorSpace`.
    pub name: String,
    /// Object id the entry resolved through, when the entry value was an
    /// indirect reference.
    pub object_id: Option<ObjectId>,
    /// Colour-space family name: the bare name for a named space, or the
    /// first array element for a colour-space array.
    pub family: String,
    /// Resolved colour-space value: a name or an array whose nested
    /// references are preserved.
    pub color_space: Object,
    /// Family-specific parsed details.
    pub details: PageColorSpaceDetails,
}

mod families;
mod read;

pub(crate) use read::{validate_colour_space_value, validate_colour_space_values};
