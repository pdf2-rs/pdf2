//! Page `/Resources /Shading` shading resource details (§8.7.4 Table 77).
//!
//! [`Document::page_shading_resources`] reads each named `/Shading` resource
//! of a page's effective `/Resources`, resolving indirect resource maps,
//! shading dictionaries and values with the same entry, name and reference
//! bounds as the other page resource readers. [`ShadingResourceEntries`] is
//! the parallel authoring payload used by
//! [`set_page_shading_resource`](crate::MutableDocument::set_page_shading_resource)
//! and
//! [`clear_page_shading_resource`](crate::MutableDocument::clear_page_shading_resource).

use alloc::string::String;
use alloc::vec::Vec;

use crate::caps;
use crate::document::Document;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId, Stream};
use crate::page_inventory::{MAX_RESOURCE_ENTRIES, check_entries, resolve_subdict};
use crate::page_shading_function::shading_resolve;
use crate::page_shading_read::read_shading_dict;

/// Most entries in a `/Resources /Shading` dictionary, one shading dictionary
/// or a function dictionary.
pub(crate) const MAX_SHADING_ENTRIES: usize = MAX_RESOURCE_ENTRIES;
/// Most colour components in a `/Background` colour.
pub(crate) const MAX_BACKGROUND_COMPONENTS: usize = 32;
/// Largest `/VerticesPerRow` a type 5 lattice accepts.
pub(crate) const MAX_VERTICES_PER_ROW: u32 = 32_769;

/// A `/Function` carried by a shading resource (§8.7.4 Table 77).
///
/// A function value is a function dictionary or a function stream with
/// bounded entries; arrays and names are not valid shading function values.
#[derive(Debug, Clone, PartialEq)]
pub enum ShadingFunction {
    /// A function dictionary, bounded to 4096 entries.
    Dictionary(Dictionary),
    /// A function stream, bounded to 4096 dictionary entries.
    Stream(Stream),
}

/// One named `/Resources /Shading` resource of a page (§8.7.4 Table 77).
#[derive(Debug, Clone, PartialEq)]
pub struct ShadingResourceDetail {
    /// Resource name in `/Resources /Shading`.
    pub name: String,
    /// The shading's indirect object id, when the resource entry is a
    /// reference.
    pub object: Option<ObjectId>,
    /// `/ShadingType` (`1..=7`).
    pub shading_type: u8,
    /// `/ColorSpace`, resolved and validated as a colour-space name or array.
    pub color_space: Object,
    /// `/Background` colour components, each finite, at most 32.
    pub background: Option<Vec<f64>>,
    /// `/BBox` clipping rectangle `[x0, y0, x1, y1]`, each finite.
    pub bbox: Option<[f64; 4]>,
    /// `/AntiAlias` flag.
    pub anti_alias: Option<bool>,
    /// `/Domain` parameter domain: four finite values for type 1, two for
    /// types 2 and 3, an even-length array for mesh types.
    pub domain: Option<Vec<f64>>,
    /// `/Matrix` transformation matrix from shading space to user space.
    pub matrix: Option<[f64; 6]>,
    /// `/Function` mapping parameter values to colour; required for types 1,
    /// 2 and 3, optional for mesh types.
    pub function: Option<ShadingFunction>,
    /// `/Extend` flags for types 2 and 3.
    pub extend: Option<[bool; 2]>,
    /// `/Coords` coordinates: four finite values for type 2, six for type 3.
    pub coords: Option<Vec<f64>>,
    /// `/BitsPerCoordinate` (`1..=32`), required for types 4 to 7.
    pub bits_per_coordinate: Option<u32>,
    /// `/BitsPerComponent` (`1..=32`), required for types 4 to 7.
    pub bits_per_component: Option<u32>,
    /// `/BitsPerFlag` (`1..=32`), required for types 4, 6 and 7.
    pub bits_per_flag: Option<u32>,
    /// `/Decode` sample decoding ranges, required for types 4 to 7.
    pub decode: Option<Vec<f64>>,
    /// `/VerticesPerRow` (`2..=32769`), required for type 5.
    pub vertices_per_row: Option<u32>,
}

/// Alias for [`ShadingResourceDetail`].
pub type PageShadingResourceDetail = ShadingResourceDetail;

/// Shading entries to write into one named `/Resources /Shading` resource
/// (§8.7.4 Table 77).
///
/// Each `Some` value writes the matching entry and each `None` removes it
/// while preserving unrelated keys of the named shading dictionary, other
/// `/Shading` entries and unrelated resources and page entries. `shading_type`
/// and `color_space` are required and must be `Some`. A function stream is
/// embedded as a fresh indirect stream object.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ShadingResourceEntries {
    /// `/ShadingType` (`1..=7`); required.
    pub shading_type: Option<u8>,
    /// `/ColorSpace` colour-space name or array; required.
    pub color_space: Option<Object>,
    /// `/Background` colour components, each finite, at most 32.
    pub background: Option<Vec<f64>>,
    /// `/BBox` clipping rectangle of four finite numbers.
    pub bbox: Option<[f64; 4]>,
    /// `/AntiAlias` flag.
    pub anti_alias: Option<bool>,
    /// `/Domain` parameter domain.
    pub domain: Option<Vec<f64>>,
    /// `/Matrix` transformation matrix of six finite numbers.
    pub matrix: Option<[f64; 6]>,
    /// `/Function` mapping parameter values to colour.
    pub function: Option<ShadingFunction>,
    /// `/Extend` flags for types 2 and 3.
    pub extend: Option<[bool; 2]>,
    /// `/Coords` coordinates.
    pub coords: Option<Vec<f64>>,
    /// `/BitsPerCoordinate` in `1..=32`.
    pub bits_per_coordinate: Option<u32>,
    /// `/BitsPerComponent` in `1..=32`.
    pub bits_per_component: Option<u32>,
    /// `/BitsPerFlag` in `1..=32`.
    pub bits_per_flag: Option<u32>,
    /// `/Decode` sample decoding ranges.
    pub decode: Option<Vec<f64>>,
    /// `/VerticesPerRow` in `2..=32769`.
    pub vertices_per_row: Option<u32>,
}

impl Document {
    /// Read page `index`'s effective `/Resources /Shading` resource details
    /// (§8.7.4 Table 77).
    ///
    /// Returns one entry per named `/Shading` resource in dictionary order,
    /// resolving indirect resource maps, shading dictionaries, function
    /// references and values. An absent page `/Resources`, absent or null
    /// `/Shading`, or an entry whose value resolves to null yields no detail.
    /// A shading must declare `/ShadingType` `1..=7` and a valid `/ColorSpace`;
    /// `null` optional values are reported as absent. Types 1 to 3 require a
    /// `/Function`; types 2 and 3 require `/Coords` of four and six finite
    /// values; mesh types 4 to 7 require `/BitsPerCoordinate`,
    /// `/BitsPerComponent` and `/Decode`, with `/BitsPerFlag` for 4, 6 and 7
    /// and `/VerticesPerRow` in `2..=32769` for type 5. More than 4096
    /// `/Shading` entries, shading or function dictionary entries or array
    /// values, names over 4096 bytes, an over-deep or cyclic reference and any
    /// other malformed or out-of-range value are refused.
    pub fn page_shading_resources(&self, index: usize) -> Result<Vec<ShadingResourceDetail>> {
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
            let mut detail = read_shading_dict(self, dict)?;
            detail.name = name;
            detail.object = object;
            details.push(detail);
        }
        Ok(details)
    }
}
