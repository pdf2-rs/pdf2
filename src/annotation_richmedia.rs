//! RichMedia annotation details (§12.5.6.19, Tables 333–345).

use alloc::string::String;
use alloc::vec::Vec;

use crate::action_detail::MAX_ACTION_ENTRIES;
use crate::caps;
use crate::document::{Document, ObjectSource};
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId};
use crate::page::Rect;

/// The `/Condition` of a RichMedia activation dictionary (Table 335).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RichMediaActivationCondition {
    /// `/XA`: explicitly activated by a user action or script.
    Explicit,
    /// `/PO`: activated when the page receives focus.
    PageFocused,
    /// `/PV`: activated when any part of the page becomes visible.
    PageVisible,
}

/// The `/Condition` of a RichMedia deactivation dictionary (Table 336).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RichMediaDeactivationCondition {
    /// `/XD`: explicitly deactivated by a user action or script.
    Explicit,
    /// `/PC`: deactivated when the page loses focus.
    PageLostFocus,
    /// `/PI`: deactivated when the page is no longer visible.
    PageInvisible,
}

/// One `/RichMedia` annotation's details from Table 333.
#[derive(Debug, Clone, PartialEq)]
pub struct RichMediaAnnotation {
    /// The annotation object id, when it is indirect.
    pub id: Option<ObjectId>,
    /// The annotation rectangle in page user space.
    pub rect: Rect,
    /// The `/T` title text, when present.
    pub title: Option<String>,
    /// The `/Contents` text, when present.
    pub contents: Option<String>,
    /// The `/F` annotation flags, defaulting to 0.
    pub flags: i64,
    /// The indirect reference to the RichMedia content dictionary (Table 341).
    pub content: ObjectId,
    /// The indirect reference to the RichMedia settings dictionary
    /// (Table 334), when present.
    pub settings: Option<ObjectId>,
}

/// A RichMedia content dictionary (Table 341).
#[derive(Debug, Clone, PartialEq)]
pub struct RichMediaContent {
    /// The content dictionary object id.
    pub id: ObjectId,
    /// `/Assets`: the embedded file specification name tree, in name order.
    pub assets: Vec<RichMediaAsset>,
    /// `/Configurations`: the indirect references to configuration
    /// dictionaries (Table 342), in array order.
    pub configurations: Vec<ObjectId>,
    /// `/Views`: the indirect references to 3D view dictionaries, in array
    /// order.
    pub views: Vec<ObjectId>,
}

/// One `/Assets` name-tree entry (Table 341).
#[derive(Debug, Clone, PartialEq)]
pub struct RichMediaAsset {
    /// The name-tree key: the file name.
    pub name: String,
    /// The indirect reference to the file specification dictionary.
    pub file: ObjectId,
}

/// A RichMedia settings dictionary (Table 334).
#[derive(Debug, Clone, PartialEq)]
pub struct RichMediaSettings {
    /// The settings dictionary object id.
    pub id: ObjectId,
    /// `/Activation`: the activation dictionary (Table 335), when present.
    pub activation: Option<RichMediaActivation>,
    /// `/Deactivation`: the deactivation dictionary (Table 336), when present.
    pub deactivation: Option<RichMediaDeactivation>,
}

/// A RichMedia activation dictionary (Table 335).
#[derive(Debug, Clone, PartialEq)]
pub struct RichMediaActivation {
    /// `/Condition`: the activation condition, defaulting to `Explicit`.
    pub condition: RichMediaActivationCondition,
    /// `/Animation`: the raw animation dictionary (Table 337), when present.
    pub animation: Option<Dictionary>,
    /// `/View`: the indirect reference to the default 3D view, when present.
    pub view: Option<ObjectId>,
    /// `/Configuration`: the indirect reference to the default configuration,
    /// when present.
    pub configuration: Option<ObjectId>,
    /// `/Presentation`: the raw presentation dictionary (Table 338), when
    /// present.
    pub presentation: Option<Dictionary>,
    /// `/Scripts`: the indirect references to script file specifications, in
    /// array order.
    pub scripts: Vec<ObjectId>,
}

/// A RichMedia deactivation dictionary (Table 336).
#[derive(Debug, Clone, PartialEq)]
pub struct RichMediaDeactivation {
    /// `/Condition`: the deactivation condition, defaulting to `Explicit`.
    pub condition: RichMediaDeactivationCondition,
}

fn too_many(what: &'static str) -> Error {
    Error::TooMany {
        what,
        limit: MAX_ACTION_ENTRIES,
    }
}

fn check(dict: &Dictionary, what: &'static str) -> Result<()> {
    if dict.len() > MAX_ACTION_ENTRIES {
        return Err(too_many(what));
    }
    Ok(())
}

fn dict_of(src: &impl ObjectSource, id: ObjectId, what: &'static str) -> Result<Dictionary> {
    match src.get_object(id).map_err(|_| Error::malformed(what))? {
        Object::Dictionary(dict) => Ok(dict),
        _ => Err(Error::malformed(what)),
    }
}

fn ref_to_dict(src: &impl ObjectSource, value: &Object, what: &'static str) -> Result<ObjectId> {
    match src.resolve_shallow(Some(value))? {
        Some(Object::Dictionary(_)) => value.as_reference().ok_or_else(|| Error::malformed(what)),
        _ => Err(Error::malformed(what)),
    }
}

fn opt_ref(
    src: &impl ObjectSource,
    dict: &Dictionary,
    key: &[u8],
    what: &'static str,
) -> Result<Option<ObjectId>> {
    let Some(value) = dict.get(key) else {
        return Ok(None);
    };
    match src.resolve_shallow(Some(value))? {
        Some(Object::Null) | None => Ok(None),
        Some(Object::Dictionary(_)) => Ok(Some(
            value.as_reference().ok_or_else(|| Error::malformed(what))?,
        )),
        _ => Err(Error::malformed(what)),
    }
}

fn ref_array(
    src: &impl ObjectSource,
    dict: &Dictionary,
    key: &[u8],
    what: &'static str,
) -> Result<Vec<ObjectId>> {
    let Some(value) = dict.get(key) else {
        return Ok(Vec::new());
    };
    let items = match src.resolve_shallow(Some(value))? {
        Some(Object::Array(items)) => items,
        Some(Object::Null) | None => return Ok(Vec::new()),
        _ => return Err(Error::malformed(what)),
    };
    if items.len() > MAX_ACTION_ENTRIES {
        return Err(too_many(what));
    }
    let mut out = Vec::with_capacity(items.len());
    for item in &items {
        out.push(ref_to_dict(src, item, what)?);
    }
    Ok(out)
}

fn text(
    src: &impl ObjectSource,
    value: Option<&Object>,
    what: &'static str,
) -> Result<Option<String>> {
    let Some(value) = value else { return Ok(None) };
    match src.resolve_shallow(Some(value))? {
        Some(Object::Null) | None => Ok(None),
        Some(Object::String(string)) => Ok(Some(caps::text(&string)?)),
        _ => Err(Error::malformed(what)),
    }
}

fn opt_dict(
    src: &impl ObjectSource,
    dict: &Dictionary,
    key: &[u8],
    what: &'static str,
) -> Result<Option<Dictionary>> {
    let Some(value) = dict.get(key) else {
        return Ok(None);
    };
    match src.resolve_shallow(Some(value))? {
        Some(Object::Null) | None => Ok(None),
        Some(Object::Dictionary(inner)) => {
            check(&inner, what)?;
            Ok(Some(inner))
        }
        _ => Err(Error::malformed(what)),
    }
}

fn condition(src: &impl ObjectSource, dict: &Dictionary, activation: bool) -> Result<u8> {
    let Some(value) = dict.get(b"Condition") else {
        return Ok(0);
    };
    let name = match src.resolve_shallow(Some(value))? {
        Some(Object::Null) | None => return Ok(0),
        Some(Object::Name(name)) => name,
        _ => return Err(Error::malformed("malformed RichMedia /Condition")),
    };
    let valid = if activation {
        matches!(name.as_slice(), b"XA" | b"PO" | b"PV")
    } else {
        matches!(name.as_slice(), b"XD" | b"PC" | b"PI")
    };
    if !valid {
        return Err(Error::malformed("malformed RichMedia /Condition"));
    }
    Ok(match name.as_slice() {
        b"PO" | b"PC" => 1,
        b"PV" | b"PI" => 2,
        _ => 0,
    })
}

fn assets(src: &impl ObjectSource, value: Option<&Object>) -> Result<Vec<RichMediaAsset>> {
    let Some(value) = value else {
        return Ok(Vec::new());
    };
    let mut out = Vec::new();
    let mut used = 0usize;
    collect_assets(src, value, &mut out, 0, &mut used)?;
    Ok(out)
}

fn collect_assets(
    src: &impl ObjectSource,
    node: &Object,
    out: &mut Vec<RichMediaAsset>,
    depth: usize,
    used: &mut usize,
) -> Result<()> {
    if depth > 64 {
        return Err(Error::malformed(
            "RichMedia /Assets name tree is nested too deeply",
        ));
    }
    *used += 1;
    if *used > MAX_ACTION_ENTRIES {
        return Err(too_many("RichMedia /Assets name tree nodes"));
    }
    let dict = match src.resolve_shallow(Some(node))? {
        Some(Object::Dictionary(dict)) => dict,
        Some(Object::Null) | None => return Ok(()),
        _ => return Err(Error::malformed("malformed RichMedia /Assets node")),
    };
    check(&dict, "RichMedia /Assets node entries")?;
    if let Some(names) = dict.get(b"Names") {
        let items = match src.resolve_shallow(Some(names))? {
            Some(Object::Array(items)) => items,
            Some(Object::Null) | None => return Ok(()),
            _ => return Err(Error::malformed("malformed RichMedia /Assets /Names")),
        };
        if items.len() % 2 != 0 {
            return Err(Error::malformed(
                "RichMedia /Assets /Names has an unmatched key",
            ));
        }
        *used = used.saturating_add(items.len());
        if *used > MAX_ACTION_ENTRIES {
            return Err(too_many("RichMedia /Assets entries"));
        }
        for pair in items.chunks(2) {
            let name = match src.resolve_shallow(pair.first())? {
                Some(Object::String(string)) => caps::text(&string)?,
                _ => return Err(Error::malformed("RichMedia /Assets key must be a string")),
            };
            let file = match pair.get(1) {
                Some(Object::Reference(id)) => *id,
                _ => {
                    return Err(Error::malformed(
                        "RichMedia /Assets value must be a reference",
                    ));
                }
            };
            if out.len() >= MAX_ACTION_ENTRIES {
                return Err(too_many("RichMedia /Assets entries"));
            }
            out.push(RichMediaAsset { name, file });
        }
    }
    if let Some(kids) = dict.get(b"Kids") {
        let items = match src.resolve_shallow(Some(kids))? {
            Some(Object::Array(items)) => items,
            Some(Object::Null) | None => return Ok(()),
            _ => return Err(Error::malformed("malformed RichMedia /Assets /Kids")),
        };
        *used = used.saturating_add(items.len());
        if *used > MAX_ACTION_ENTRIES {
            return Err(too_many("RichMedia /Assets entries"));
        }
        for kid in &items {
            collect_assets(src, kid, out, depth + 1, used)?;
        }
    }
    Ok(())
}

fn content(src: &impl ObjectSource, id: ObjectId) -> Result<RichMediaContent> {
    let dict = dict_of(src, id, "RichMedia content dictionary does not resolve")?;
    check(&dict, "RichMedia content entries")?;
    let assets = assets(src, dict.get(b"Assets"))?;
    let configurations = ref_array(
        src,
        &dict,
        b"Configurations",
        "malformed RichMedia /Configurations",
    )?;
    let views = ref_array(src, &dict, b"Views", "malformed RichMedia /Views")?;
    Ok(RichMediaContent {
        id,
        assets,
        configurations,
        views,
    })
}

fn activation_dict(src: &impl ObjectSource, dict: &Dictionary) -> Result<RichMediaActivation> {
    check(dict, "RichMedia activation entries")?;
    let condition = match condition(src, dict, true)? {
        1 => RichMediaActivationCondition::PageFocused,
        2 => RichMediaActivationCondition::PageVisible,
        _ => RichMediaActivationCondition::Explicit,
    };
    let animation = opt_dict(src, dict, b"Animation", "malformed RichMedia /Animation")?;
    let view = opt_ref(src, dict, b"View", "malformed RichMedia /View")?;
    let configuration = opt_ref(
        src,
        dict,
        b"Configuration",
        "malformed RichMedia /Configuration",
    )?;
    let presentation = opt_dict(
        src,
        dict,
        b"Presentation",
        "malformed RichMedia /Presentation",
    )?;
    let scripts = ref_array(src, dict, b"Scripts", "malformed RichMedia /Scripts")?;
    Ok(RichMediaActivation {
        condition,
        animation,
        view,
        configuration,
        presentation,
        scripts,
    })
}

fn deactivation_dict(src: &impl ObjectSource, dict: &Dictionary) -> Result<RichMediaDeactivation> {
    check(dict, "RichMedia deactivation entries")?;
    let condition = match condition(src, dict, false)? {
        1 => RichMediaDeactivationCondition::PageLostFocus,
        2 => RichMediaDeactivationCondition::PageInvisible,
        _ => RichMediaDeactivationCondition::Explicit,
    };
    Ok(RichMediaDeactivation { condition })
}

fn settings(src: &impl ObjectSource, id: ObjectId) -> Result<RichMediaSettings> {
    let dict = dict_of(src, id, "RichMedia settings dictionary does not resolve")?;
    check(&dict, "RichMedia settings entries")?;
    let activation = match opt_dict(src, &dict, b"Activation", "malformed RichMedia /Activation")? {
        Some(inner) => Some(activation_dict(src, &inner)?),
        None => None,
    };
    let deactivation = match opt_dict(
        src,
        &dict,
        b"Deactivation",
        "malformed RichMedia /Deactivation",
    )? {
        Some(inner) => Some(deactivation_dict(src, &inner)?),
        None => None,
    };
    Ok(RichMediaSettings {
        id,
        activation,
        deactivation,
    })
}

impl Document {
    /// Read every `/RichMedia` annotation on page `index`, in `/Annots` order.
    ///
    /// Only `/RichMedia` annotations contribute an entry. `/Rect` is required;
    /// `/RichMediaContent` is required and must reference a content dictionary
    /// (Table 341) through an indirect reference. `/RichMediaSettings` is
    /// optional and, when present, must reference a settings dictionary
    /// (Table 334) through an indirect reference. An absent or null `/T` or
    /// `/Contents` reads as `None`; a present non-string value is refused as
    /// malformed, and text over the crate's text cap is refused with
    /// [`Error::TooMany`]. `/F` defaults to 0 and must be an integer when
    /// present.
    pub fn richmedia_annotations(&self, index: usize) -> Result<Vec<RichMediaAnnotation>> {
        let mut out = Vec::new();
        for (id, dict) in self.annotation_dicts(index)? {
            if dict.subtype() != "RichMedia" {
                continue;
            }
            check(&dict, "RichMedia annotation entries")?;
            let rect = match dict.get(b"Rect") {
                Some(value) => crate::navigate::rect_from_array(self, value)?,
                None => continue,
            };
            let content = match dict.get(b"RichMediaContent") {
                Some(value) => ref_to_dict(self, value, "malformed RichMedia /RichMediaContent")?,
                None => {
                    return Err(Error::malformed(
                        "a RichMedia annotation needs /RichMediaContent",
                    ));
                }
            };
            let settings = opt_ref(
                self,
                &dict,
                b"RichMediaSettings",
                "malformed RichMedia /RichMediaSettings",
            )?;
            let title = text(self, dict.get(b"T"), "malformed RichMedia /T")?;
            let contents = text(self, dict.get(b"Contents"), "malformed RichMedia /Contents")?;
            let flags = match dict.get(b"F") {
                Some(value) => match self.resolve_shallow(Some(value))? {
                    Some(Object::Null) | None => 0,
                    Some(Object::Integer(flags)) => flags,
                    _ => return Err(Error::malformed("malformed RichMedia /F")),
                },
                None => 0,
            };
            out.push(RichMediaAnnotation {
                id,
                rect,
                title,
                contents,
                flags,
                content,
                settings,
            });
        }
        Ok(out)
    }

    /// Read one RichMedia content dictionary (Table 341).
    ///
    /// `/Assets`, when present, is a name tree of embedded file specification
    /// dictionaries; `/Configurations`, when present, is an array of indirect
    /// references to configuration dictionaries (Table 342); `/Views`, when
    /// present, is an array of indirect references to 3D view dictionaries.
    pub fn richmedia_content(&self, id: ObjectId) -> Result<RichMediaContent> {
        content(self, id)
    }

    /// Read one RichMedia settings dictionary (Table 334).
    ///
    /// `/Activation`, when present, is an activation dictionary (Table 335);
    /// `/Deactivation`, when present, is a deactivation dictionary (Table
    /// 336). Both may be direct dictionaries or indirect references.
    pub fn richmedia_settings(&self, id: ObjectId) -> Result<RichMediaSettings> {
        settings(self, id)
    }
}
