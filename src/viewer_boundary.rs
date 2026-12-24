//! Viewer page-boundary preferences (§12.2, Table 150): `/ViewArea`,
//! `/ViewClip`, `/PrintArea` and `/PrintClip`.

use alloc::string::String;

use crate::document::Document;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object};

/// Page boundary names accepted by the viewer boundary preferences.
pub const PAGE_BOUNDARY_NAMES: [&str; 5] = ["MediaBox", "CropBox", "BleedBox", "TrimBox", "ArtBox"];

/// The page-boundary viewer preferences (§12.2, Table 150).
///
/// Each field names the page boundary a viewer should use for the viewing
/// window (`/ViewArea`, `/ViewClip`) or printing (`/PrintArea`, `/PrintClip`).
/// `None` means the entry is absent; Table 150 defines the viewer default as
/// `CropBox`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ViewerBoundaryPreferences {
    /// `/ViewArea`, the page boundary used for the viewing window.
    pub view_area: Option<String>,
    /// `/ViewClip`, the page boundary used for clipping the viewing window.
    pub view_clip: Option<String>,
    /// `/PrintArea`, the page boundary used for the print area.
    pub print_area: Option<String>,
    /// `/PrintClip`, the page boundary used for clipping the printed page.
    pub print_clip: Option<String>,
}

fn validate_boundary(value: &str) -> Result<()> {
    if !PAGE_BOUNDARY_NAMES.contains(&value) {
        return Err(Error::malformed(
            "a viewer page-boundary preference must be MediaBox, CropBox, BleedBox, TrimBox or ArtBox",
        ));
    }
    Ok(())
}

/// Write the modeled boundary entries into `dict`, removing entries whose
/// field is `None`. Validation happens before any entry is inserted.
pub(crate) fn write_into(
    dict: &mut Dictionary,
    preferences: &ViewerBoundaryPreferences,
) -> Result<()> {
    let entries = [
        ("ViewArea", preferences.view_area.as_deref()),
        ("ViewClip", preferences.view_clip.as_deref()),
        ("PrintArea", preferences.print_area.as_deref()),
        ("PrintClip", preferences.print_clip.as_deref()),
    ];
    for (_, value) in entries {
        if let Some(name) = value {
            validate_boundary(name)?;
        }
    }
    for (key, value) in entries {
        match value {
            Some(name) => {
                dict.insert(key, Object::name(name));
            }
            None => {
                dict.remove(key.as_bytes());
            }
        }
    }
    Ok(())
}

impl Document {
    /// Read the page-boundary viewer preferences (§12.2, Table 150).
    ///
    /// Returns `None` when the catalog has no `/ViewerPreferences` dictionary.
    /// An absent boundary entry reads as `None` (the Table 150 default is
    /// `CropBox`); a non-name value or an empty/over-long name is refused.
    pub fn viewer_boundary_preferences(&self) -> Result<Option<ViewerBoundaryPreferences>> {
        let root = match self.trailer().get(b"Root") {
            Some(Object::Reference(id)) => *id,
            _ => return Err(Error::malformed("/Root must be an indirect object")),
        };
        let Some(value) = self.with_object(root, |object| {
            Ok(object
                .as_dict()
                .and_then(|dict| dict.get(b"ViewerPreferences").cloned()))
        })?
        else {
            return Ok(None);
        };
        let dict = match self.resolve_shallow(Some(&value))? {
            Some(Object::Dictionary(dict)) => dict,
            Some(Object::Null) | None => return Ok(None),
            _ => return Err(Error::malformed("/ViewerPreferences must be a dictionary")),
        };
        if dict.entries().len() > 4096 {
            return Err(Error::TooMany {
                what: "/ViewerPreferences entries",
                limit: 4096,
            });
        }
        let name = |key: &[u8]| -> Result<Option<String>> {
            let Some(value) = dict.get(key) else {
                return Ok(None);
            };
            match self.resolve_shallow(Some(value))? {
                Some(Object::Name(name)) => {
                    let value = crate::caps::bytes(&name)?;
                    validate_boundary(&value)?;
                    Ok(Some(value))
                }
                Some(Object::String(text)) => {
                    let value = crate::caps::text(&text)?;
                    validate_boundary(&value)?;
                    Ok(Some(value))
                }
                Some(Object::Null) | None => Ok(None),
                _ => Err(Error::malformed(
                    "a viewer page-boundary preference must be a name",
                )),
            }
        };
        Ok(Some(ViewerBoundaryPreferences {
            view_area: name(b"ViewArea")?,
            view_clip: name(b"ViewClip")?,
            print_area: name(b"PrintArea")?,
            print_clip: name(b"PrintClip")?,
        }))
    }
}
