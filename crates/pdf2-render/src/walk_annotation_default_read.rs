//! Bounded per-dictionary reads for reader-side annotation defaults.
//! These mirror the page-oriented public models without rescanning `/Annots`.

use super::super::*;
use super::default_content::{Colour, Style};

pub(super) const MAX_POINTS: usize = 4096;
const MAX_DASHES: usize = 4096;

impl Walker<'_> {
    /// Resolve a DeviceGray/RGB/CMYK `/C` or `/IC`. `/C` defaults to black;
    /// an absent `/IC` means no interior fill.
    pub(super) fn annotation_colour(
        &self,
        dict: &Dictionary,
        key: &[u8],
    ) -> crate::Result<Option<Colour>> {
        let Some(value) = dict.get(key) else {
            return Ok((key == b"C").then(Colour::black));
        };
        if let Object::Array(items) = value
            && items.len() > 4
        {
            return Ok(None);
        }
        let Object::Array(items) = resolve(self.document, Some(value))? else {
            return Ok(None);
        };
        if items.len() > 4 {
            return Ok(None);
        }
        let mut components = Vec::with_capacity(items.len());
        for item in &items {
            let Some(component) = resolve(self.document, Some(item))?
                .as_real()
                .filter(|value| value.is_finite())
            else {
                return Ok(None);
            };
            components.push(component);
        }
        Ok(Colour::new(&components))
    }

    /// Resolve one finite number through an indirect reference.
    fn annotation_number(&self, value: &Object) -> crate::Result<Option<f64>> {
        Ok(resolve(self.document, Some(value))?
            .as_real()
            .filter(|value| value.is_finite()))
    }

    /// `/BS` supplies width, style and dashes; `/Border` supplies corner radii
    /// and legacy width/dashes. A valid `/BS /W` wins; otherwise the legacy
    /// width remains, preserving Square/Line's existing fallback to one.
    pub(super) fn annotation_border(&self, dict: &Dictionary) -> crate::Result<Option<Style>> {
        let mut style = Style {
            width: 1.0,
            dashes: Vec::new(),
            style: b'S',
            radii: (0.0, 0.0),
        };
        if let Some(value) = dict.get(b"Border") {
            if let Object::Array(items) = value
                && items.len() > MAX_DASHES
            {
                return Err(Error::TooMany {
                    what: "annotation border entries",
                    limit: MAX_DASHES,
                });
            }
            let resolved = resolve(self.document, Some(value))?;
            match resolved {
                Object::Null => {}
                Object::Array(items) => {
                    if items.len() > MAX_DASHES {
                        return Err(Error::TooMany {
                            what: "annotation border entries",
                            limit: MAX_DASHES,
                        });
                    }
                    for (index, slot) in [&mut style.radii.0, &mut style.radii.1]
                        .into_iter()
                        .enumerate()
                    {
                        if let Some(value) = items.get(index) {
                            let Some(number) = self
                                .annotation_number(value)?
                                .filter(|number| *number >= 0.0)
                            else {
                                return Ok(None);
                            };
                            *slot = number;
                        }
                    }
                    if let Some(value) = items.get(2) {
                        let Some(width) =
                            self.annotation_number(value)?.filter(|width| *width >= 0.0)
                        else {
                            return Ok(None);
                        };
                        style.width = width;
                    }
                    if let Some(value) = items.get(3) {
                        let Some(dashes) = self.annotation_dashes(value)? else {
                            return Ok(None);
                        };
                        style.dashes = dashes;
                        if !style.dashes.is_empty() {
                            style.style = b'D';
                        }
                    }
                }
                _ => return Ok(None),
            }
        }
        if let Some(value) = dict.get(b"BS") {
            let resolved = resolve(self.document, Some(value))?;
            let bs = match resolved {
                Object::Dictionary(bs) => bs,
                Object::Null => return Ok(Some(style)),
                _ => return Ok(None),
            };
            if let Some(value) = bs.get(b"W") {
                let resolved = resolve(self.document, Some(value))?;
                if let Some(width) = resolved
                    .as_real()
                    .filter(|width| width.is_finite() && *width >= 0.0)
                {
                    style.width = width;
                }
            }
            style.style = match bs.get(b"S") {
                None => b'S',
                Some(value) => {
                    let resolved = resolve(self.document, Some(value))?;
                    match resolved {
                        Object::Null => b'S',
                        Object::Name(name)
                            if matches!(name.as_slice(), b"S" | b"D" | b"B" | b"I") =>
                        {
                            name[0]
                        }
                        _ => return Ok(None),
                    }
                }
            };
            style.dashes = match bs.get(b"D") {
                None => Vec::new(),
                Some(value) => {
                    let Some(dashes) = self.annotation_dashes(value)? else {
                        return Ok(None);
                    };
                    dashes
                }
            };
        }
        Ok(Some(style))
    }

    fn annotation_dashes(&self, value: &Object) -> crate::Result<Option<Vec<f64>>> {
        if let Object::Array(items) = value
            && items.len() > MAX_DASHES
        {
            return Err(Error::TooMany {
                what: "annotation border dash entries",
                limit: MAX_DASHES,
            });
        }
        let resolved = resolve(self.document, Some(value))?;
        if matches!(resolved, Object::Null) {
            return Ok(Some(Vec::new()));
        }
        let Object::Array(items) = resolved else {
            return Ok(None);
        };
        if items.len() > MAX_DASHES {
            return Err(Error::TooMany {
                what: "annotation border dash entries",
                limit: MAX_DASHES,
            });
        }
        let mut dashes = Vec::with_capacity(items.len());
        for item in &items {
            let Some(dash) = self.annotation_number(item)?.filter(|dash| *dash >= 0.0) else {
                return Ok(None);
            };
            dashes.push(dash);
        }
        Ok(Some(dashes))
    }

    /// Parse coordinate pairs while charging one shared 4096-point budget.
    pub(super) fn annotation_points(
        &self,
        value: &Object,
        budget: &mut usize,
    ) -> crate::Result<Option<Vec<(f64, f64)>>> {
        if let Object::Array(items) = value {
            if !items.len().is_multiple_of(2) {
                return Ok(None);
            }
            if items.len() / 2 > *budget {
                return Err(Error::TooMany {
                    what: "annotation points",
                    limit: MAX_POINTS,
                });
            }
        }
        let resolved = resolve(self.document, Some(value))?;
        if matches!(resolved, Object::Null) {
            return Ok(Some(Vec::new()));
        }
        let Object::Array(items) = resolved else {
            return Ok(None);
        };
        if !items.len().is_multiple_of(2) {
            return Ok(None);
        }
        let pairs = items.len() / 2;
        if pairs > *budget {
            return Err(Error::TooMany {
                what: "annotation points",
                limit: MAX_POINTS,
            });
        }
        *budget -= pairs;
        let mut points = Vec::with_capacity(pairs);
        for pair in items.as_chunks::<2>().0 {
            let Some(x) = self.annotation_number(&pair[0])? else {
                return Ok(None);
            };
            let Some(y) = self.annotation_number(&pair[1])? else {
                return Ok(None);
            };
            points.push((x, y));
        }
        Ok(Some(points))
    }
}
