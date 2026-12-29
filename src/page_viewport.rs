//! Page viewport dictionaries `/VP` (§12.9.1, Table 265).
//!
//! A viewport is a rectangular region of a page carrying its own measurement
//! dictionary. The page's `/VP` array lists viewports in drawing order; when
//! viewports overlap, the last matching entry wins. `/PtData` (Table 272) is
//! carried as an opaque dictionary: its entries are preserved verbatim and
//! not interpreted by this crate.

use alloc::string::String;
use alloc::vec::Vec;

use crate::document::Document;
use crate::error::{Error, Result};
use crate::geospatial::Geospatial;
use crate::measure::Measurement;
use crate::object::{Dictionary, Object};
use crate::page::Rect;

/// Ceiling on `/VP` entries and viewport dictionary entries.
const MAX_ENTRIES: usize = 4096;

/// One page viewport dictionary from a page's `/VP` array (§12.9.1, Table 265).
///
/// `bbox` is the required `/BBox` rectangle normalised to lower-left and
/// upper-right corners. `measure` holds a rectilinear (or other non-`/GEO`)
/// `/Measure` dictionary; `geospatial` holds a `/GEO` `/Measure` dictionary.
/// The two are mutually exclusive in the model and at most one is `Some`.
/// `pt_data` carries the optional `/PtData` point data dictionary (Table 272)
/// verbatim, without interpreting its unknown entries.
#[derive(Debug, Clone, PartialEq)]
pub struct Viewport {
    /// `/BBox` rectangle in default user space, normalised like other boxes.
    pub bbox: Rect,
    /// `/Name` descriptive text string, when present.
    pub name: Option<String>,
    /// Rectilinear `/Measure` dictionary, when present and not `/GEO`.
    pub measure: Option<Measurement>,
    /// Geospatial `/GEO` `/Measure` dictionary, when present.
    pub geospatial: Option<Geospatial>,
    /// Opaque `/PtData` dictionary (Table 272), carried verbatim.
    pub pt_data: Option<Dictionary>,
}

/// Build one `/Type /Viewport` dictionary, validating every field before the
/// caller mutates the page.
pub(crate) fn dictionary(viewport: &Viewport) -> Result<Dictionary> {
    let bbox = viewport.bbox;
    if !bbox.x0.is_finite()
        || !bbox.y0.is_finite()
        || !bbox.x1.is_finite()
        || !bbox.y1.is_finite()
        || !bbox.width().is_finite()
        || !bbox.height().is_finite()
    {
        return Err(Error::malformed(
            "a page viewport /BBox must have finite coordinates and extents",
        ));
    }
    if viewport.measure.is_some() && viewport.geospatial.is_some() {
        return Err(Error::malformed(
            "a page viewport cannot carry both a rectilinear and a geospatial /Measure",
        ));
    }
    if let Some(measure) = &viewport.measure
        && measure.subtype == "GEO"
    {
        return Err(Error::malformed(
            "a page viewport /GEO measure belongs in Viewport::geospatial",
        ));
    }
    let name = match &viewport.name {
        Some(name) => Some(crate::document_edit::text_object(name)?),
        None => None,
    };
    let measure = match &viewport.measure {
        Some(measure) => Some(crate::document_edit::measurement_object(measure)?),
        None => None,
    };
    let geospatial = match &viewport.geospatial {
        Some(geospatial) => Some(crate::document_edit::geospatial_object(geospatial)?),
        None => None,
    };
    let pt_data = match &viewport.pt_data {
        Some(dict) => {
            if dict.entries().len() > MAX_ENTRIES {
                return Err(Error::TooMany {
                    what: "a page viewport /PtData dictionary's entries",
                    limit: MAX_ENTRIES,
                });
            }
            Some(Object::Dictionary(dict.clone()))
        }
        None => None,
    };
    let mut dict = Dictionary::new();
    dict.insert("Type", Object::name("Viewport"));
    dict.insert("BBox", crate::writer_support::rect_object(bbox));
    if let Some(name) = name {
        dict.insert("Name", name);
    }
    if let Some(measure) = measure {
        dict.insert("Measure", measure);
    }
    if let Some(geospatial) = geospatial {
        dict.insert("Measure", geospatial);
    }
    if let Some(pt_data) = pt_data {
        dict.insert("PtData", pt_data);
    }
    Ok(dict)
}

/// Build the page's `/VP` array, validating every viewport before mutation.
pub(crate) fn array(viewports: &[Viewport]) -> Result<Vec<Object>> {
    if viewports.len() > MAX_ENTRIES {
        return Err(Error::TooMany {
            what: "page /VP entries",
            limit: MAX_ENTRIES,
        });
    }
    let mut items = Vec::with_capacity(viewports.len());
    for viewport in viewports {
        items.push(Object::Dictionary(dictionary(viewport)?));
    }
    Ok(items)
}

fn is_geo_subtype(document: &Document, measure: &Dictionary) -> Result<bool> {
    let Some(subtype) = measure.get(b"Subtype") else {
        return Ok(false);
    };
    Ok(matches!(
        document.resolve_shallow(Some(subtype))?,
        Some(Object::Name(name)) if name.as_slice() == b"GEO"
    ))
}

impl Document {
    /// Read page `page_index`'s `/VP` array (Table 265) in declaration order.
    ///
    /// Returns an empty list when the page has no `/VP` entry, is direct, or
    /// the entry is `null`. A non-array `/VP`, more than 4096 entries, a
    /// non-dictionary viewport, a viewport with more than 4096 entries or a
    /// missing/wrong `/Type` (`Viewport`), a missing or non-finite `/BBox`,
    /// a non-string `/Name`, a non-dictionary `/Measure` or `/PtData`, or a
    /// malformed geospatial `/Measure` is refused. `/PtData` is returned
    /// verbatim without interpreting its entries.
    pub fn page_viewports(&self, page_index: usize) -> Result<Vec<Viewport>> {
        let Some(page_id) = self.with_pages(|pages| pages.get(page_index).map(|page| page.id))?
        else {
            return Err(Error::Malformed {
                what: "page index is past the last page",
                offset: None,
            });
        };
        let Some(id) = page_id else {
            return Ok(Vec::new());
        };
        let page_object = self.get_object(id)?;
        let Some(page) = page_object.as_dict() else {
            return Err(Error::malformed("the page object is not a dictionary"));
        };
        let Some(value) = page.get(b"VP") else {
            return Ok(Vec::new());
        };
        // Check a direct array's length before resolving clones every item.
        if let Object::Array(items) = value
            && items.len() > MAX_ENTRIES
        {
            return Err(Error::TooMany {
                what: "page /VP entries",
                limit: MAX_ENTRIES,
            });
        }
        let Some(resolved) = self.resolve_shallow(Some(value))? else {
            return Ok(Vec::new());
        };
        let Object::Array(items) = resolved else {
            if matches!(resolved, Object::Null) {
                return Ok(Vec::new());
            }
            return Err(Error::malformed("page /VP must be an array"));
        };
        if items.len() > MAX_ENTRIES {
            return Err(Error::TooMany {
                what: "page /VP entries",
                limit: MAX_ENTRIES,
            });
        }
        let mut viewports = Vec::with_capacity(items.len());
        for item in &items {
            viewports.push(self.parse_viewport(item)?);
        }
        Ok(viewports)
    }

    fn parse_viewport(&self, value: &Object) -> Result<Viewport> {
        let Some(Object::Dictionary(dict)) = self.resolve_shallow(Some(value))? else {
            return Err(Error::malformed("a page viewport must be a dictionary"));
        };
        if dict.entries().len() > MAX_ENTRIES {
            return Err(Error::TooMany {
                what: "a page viewport dictionary's entries",
                limit: MAX_ENTRIES,
            });
        }
        match dict.get(b"Type") {
            None => {
                return Err(Error::malformed(
                    "a page viewport is missing /Type /Viewport",
                ));
            }
            Some(kind) => match self.resolve_shallow(Some(kind))? {
                Some(Object::Name(name)) if name.as_slice() == b"Viewport" => {}
                _ => {
                    return Err(Error::malformed("a page viewport /Type must be /Viewport"));
                }
            },
        }
        let bbox_value = dict
            .get(b"BBox")
            .ok_or_else(|| Error::malformed("a page viewport is missing /BBox"))?;
        let bbox = self.viewport_bbox(bbox_value)?;
        let name = match dict.get(b"Name") {
            None => None,
            Some(value) => match self.resolve_shallow(Some(value))? {
                Some(Object::String(text)) => Some(crate::caps::text(&text)?),
                Some(Object::Name(name)) => Some(crate::caps::bytes(&name)?),
                Some(Object::Null) | None => None,
                _ => {
                    return Err(Error::malformed(
                        "a page viewport /Name must be a text string",
                    ));
                }
            },
        };
        let (measure, geospatial) = match dict.get(b"Measure") {
            None => (None, None),
            Some(value) => match self.resolve_shallow(Some(value))? {
                Some(Object::Dictionary(measure)) => {
                    if is_geo_subtype(self, &measure)? {
                        (None, self.parse_geospatial(value)?)
                    } else {
                        (self.parse_measurement(value)?, None)
                    }
                }
                Some(Object::Null) | None => (None, None),
                _ => {
                    return Err(Error::malformed(
                        "a page viewport /Measure must be a dictionary",
                    ));
                }
            },
        };
        let pt_data = match dict.get(b"PtData") {
            None => None,
            Some(value) => match self.resolve_shallow(Some(value))? {
                Some(Object::Dictionary(pt)) => {
                    if pt.entries().len() > MAX_ENTRIES {
                        return Err(Error::TooMany {
                            what: "a page viewport /PtData dictionary's entries",
                            limit: MAX_ENTRIES,
                        });
                    }
                    Some(pt)
                }
                Some(Object::Null) | None => None,
                _ => {
                    return Err(Error::malformed(
                        "a page viewport /PtData must be a dictionary",
                    ));
                }
            },
        };
        Ok(Viewport {
            bbox,
            name,
            measure,
            geospatial,
            pt_data,
        })
    }

    fn viewport_bbox(&self, value: &Object) -> Result<Rect> {
        let Some(Object::Array(items)) = self.resolve_shallow(Some(value))? else {
            return Err(Error::malformed(
                "a page viewport /BBox must be an array of four numbers",
            ));
        };
        if items.len() != 4 {
            return Err(Error::malformed(
                "a page viewport /BBox must be an array of four numbers",
            ));
        }
        let mut values = [0.0_f64; 4];
        for (slot, item) in values.iter_mut().zip(&items) {
            let value = match self.resolve_shallow(Some(item))? {
                Some(Object::Integer(number)) => number as f64,
                Some(Object::Real(number)) => number,
                _ => {
                    return Err(Error::malformed(
                        "a page viewport /BBox must be an array of four numbers",
                    ));
                }
            };
            if !value.is_finite() {
                return Err(Error::malformed(
                    "a page viewport /BBox must have finite coordinates",
                ));
            }
            *slot = value;
        }
        let bbox = Rect::new(values[0], values[1], values[2], values[3]);
        if !bbox.width().is_finite() || !bbox.height().is_finite() {
            return Err(Error::malformed(
                "a page viewport /BBox must have finite extents",
            ));
        }
        Ok(bbox)
    }
}
