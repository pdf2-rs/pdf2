//! Determining whether a page uses transparency (Annex Q).

use crate::document::Document;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object};

impl Document {
    /// Whether a page requests transparency in its content or resources.
    ///
    /// Checks a `/Group` with `/S /Transparency`, every `/ExtGState` for
    /// non-opaque `/CA`/`/ca`, a soft mask or a blend mode other than Normal,
    /// and every `/XObject` for a soft mask or transparency group. A page with
    /// none of these returns `false`; this is the Annex Q determination, so a
    /// page that paints fully opaque shapes with no transparency state is
    /// reported as opaque even if its graphics state mentions alpha 1.
    pub fn page_uses_transparency(&self, page_index: usize) -> Result<bool> {
        self.with_pages(|pages| -> Result<bool> {
            let Some(page) = pages.get(page_index) else {
                return Err(Error::Malformed {
                    what: "page index is past the last page",
                    offset: None,
                });
            };
            if let Some(id) = page.id
                && let Some(dict) = self.get_object(id)?.as_dict()
                && let Some(group) = dict.get(b"Group")
                && self.is_transparency_group(group)?
            {
                return Ok(true);
            }
            let Some(resources) = page.resources.as_ref() else {
                return Ok(false);
            };
            if let Some(states) = resources.get(b"ExtGState")
                && let Some(Object::Dictionary(states)) = self.resolve_shallow(Some(states))?
            {
                if states.entries().len() > 4096 {
                    return Err(Error::TooMany {
                        what: "/ExtGState entries",
                        limit: 4096,
                    });
                }
                for (_, value) in states.entries() {
                    if let Some(Object::Dictionary(state)) = self.resolve_shallow(Some(value))?
                        && self.transparent_graphics_state(&state)?
                    {
                        return Ok(true);
                    }
                }
            }
            if let Some(xobjects) = resources.get(b"XObject")
                && let Some(Object::Dictionary(xobjects)) = self.resolve_shallow(Some(xobjects))?
            {
                if xobjects.entries().len() > 4096 {
                    return Err(Error::TooMany {
                        what: "/XObject entries",
                        limit: 4096,
                    });
                }
                for (_, value) in xobjects.entries() {
                    match self.resolve_shallow(Some(value))? {
                        Some(Object::Stream(stream)) => {
                            let dict = stream.dict();
                            if let Some(group) = dict.get(b"Group")
                                && self.is_transparency_group(group)?
                            {
                                return Ok(true);
                            }
                            if let Some(mask) = dict.get(b"SMask")
                                && self.is_mask(mask)?
                            {
                                return Ok(true);
                            }
                        }
                        Some(Object::Dictionary(dict)) => {
                            if let Some(group) = dict.get(b"Group")
                                && self.is_transparency_group(group)?
                            {
                                return Ok(true);
                            }
                            if let Some(mask) = dict.get(b"SMask")
                                && self.is_mask(mask)?
                            {
                                return Ok(true);
                            }
                        }
                        _ => {}
                    }
                }
            }
            Ok(false)
        })?
    }

    fn transparent_graphics_state(&self, state: &Dictionary) -> Result<bool> {
        for key in [b"CA".as_slice(), b"ca".as_slice()] {
            if let Some(value) = state.get(key) {
                let alpha = match self.resolve_shallow(Some(value))? {
                    Some(Object::Integer(value)) => value as f64,
                    Some(Object::Real(value)) => value,
                    _ => 1.0,
                };
                if alpha < 1.0 {
                    return Ok(true);
                }
            }
        }
        if let Some(mask) = state.get(b"SMask")
            && self.is_mask(mask)?
        {
            return Ok(true);
        }
        if let Some(mode) = state.get(b"BM") {
            match self.resolve_shallow(Some(mode))? {
                Some(Object::Name(name)) => {
                    if name != b"Normal" && name != b"Compatible" {
                        return Ok(true);
                    }
                }
                Some(Object::Array(names)) => {
                    if names.len() > 4096 {
                        return Err(Error::TooMany {
                            what: "/BM entries",
                            limit: 4096,
                        });
                    }
                    for name in &names {
                        let non_normal = match name {
                            Object::Name(name) => name != b"Normal" && name != b"Compatible",
                            _ => matches!(
                                self.resolve_shallow(Some(name))?,
                                Some(Object::Name(name))
                                    if name != b"Normal" && name != b"Compatible"
                            ),
                        };
                        if non_normal {
                            return Ok(true);
                        }
                    }
                }
                _ => {}
            }
        }
        Ok(false)
    }

    fn is_mask(&self, value: &Object) -> Result<bool> {
        match self.resolve_shallow(Some(value))? {
            Some(Object::Name(name)) => Ok(name != b"None"),
            Some(Object::Dictionary(_) | Object::Stream(_)) => Ok(true),
            _ => Ok(false),
        }
    }

    fn is_transparency_group(&self, value: &Object) -> Result<bool> {
        let Some(Object::Dictionary(group)) = self.resolve_shallow(Some(value))? else {
            return Ok(false);
        };
        let Some(subtype) = group.get(b"S") else {
            return Ok(false);
        };
        Ok(match self.resolve_shallow(Some(subtype))? {
            Some(Object::Name(name)) => name.as_slice() == b"Transparency",
            _ => false,
        })
    }
}
