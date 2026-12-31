//! Optional-content group `/Usage` dictionaries (8.11.4.4).
//!
//! A group dictionary may carry a `/Usage` dictionary describing when its
//! content is shown: `/View`, `/Print` and `/Export` usage application
//! dictionaries each carry an ON/OFF state, alongside `/CreatorInfo`,
//! `/Language` and `/PageElement` metadata, and a `/User` dictionary naming
//! the audience the content is intended for. Screen rendering only consults
//! `/View /ViewState`; the other entries are read, authored and preserved for
//! printing and export workflows.

use alloc::string::String;
use alloc::vec::Vec;

use crate::document::Document;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId};
use crate::optional_content::MAX_OC_ENTRIES;

/// An optional-content usage state (`/ON` or `/OFF`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum OptionalContentUsageState {
    /// `/ON`: the content is shown for this usage application.
    #[default]
    On,
    /// `/OFF`: the content is hidden for this usage application.
    Off,
}

/// The `/CreatorInfo` dictionary of an optional-content usage dictionary
/// (Table 103).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OptionalContentCreatorInfo {
    /// `/Creator`: the application that created the group; non-empty text.
    pub creator: String,
    /// `/Producer`: the producing application, when recorded.
    pub producer: Option<String>,
    /// `/CreationDate`: the creation date string, when recorded.
    pub creation_date: Option<String>,
}

/// One optional-content group's `/Usage` dictionary (8.11.4.4).
///
/// State fields default to [`On`](OptionalContentUsageState::On) when the
/// corresponding usage application dictionary or state entry is absent.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct OptionalContentUsage {
    /// `/View /ViewState`, the state for viewing applications.
    pub view_state: OptionalContentUsageState,
    /// `/Print /PrintState`, the state for printing.
    pub print_state: OptionalContentUsageState,
    /// `/Export /ExportState`, the state for exporting.
    pub export_state: OptionalContentUsageState,
    /// `/CreatorInfo`, the group's creating application metadata.
    pub creator_info: Option<OptionalContentCreatorInfo>,
    /// `/Language`, a language identifier for the group's content.
    pub language: Option<String>,
    /// `/PageElement`, the page element the group applies to.
    pub page_element: Option<String>,
}

/// How the names of an optional-content usage `/User` dictionary are
/// interpreted (`/Type`, Table 100).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OptionalContentUsageUserType {
    /// `/Ind`: the names identify individuals.
    Individual,
    /// `/Ttl`: the names identify positions or titles.
    Title,
    /// `/Org`: the names identify organizations.
    Organization,
}

/// The `/User` dictionary of an optional-content usage dictionary
/// (Table 100).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OptionalContentUsageUser {
    /// `/Type`: the kind of user the names identify.
    pub user_type: OptionalContentUsageUserType,
    /// `/Name`: the individuals, titles or organizations; non-empty entries.
    pub names: Vec<String>,
}

impl Document {
    /// Read a declared group's `/Usage` dictionary (8.11.4.4).
    ///
    /// `id` must match a group listed in `/OCProperties /OCGs`; an undeclared
    /// group is refused. Returns `None` when the group carries no `/Usage`.
    /// `/View /ViewState`, `/Print /PrintState` and `/Export /ExportState`
    /// map to the three state fields and default to `On` when absent;
    /// `/CreatorInfo`, `/Language` and `/PageElement` map to their matching
    /// fields. Malformed dictionaries, non-ON/OFF states, missing
    /// `/CreatorInfo /Creator`, reference cycles or chains deeper than 32
    /// and text past the 4096-byte cap are refused.
    pub fn optional_content_group_usage(
        &self,
        id: ObjectId,
    ) -> Result<Option<OptionalContentUsage>> {
        let groups = self.optional_content_groups()?;
        let Some(group) = groups.iter().find(|group| group.id.number == id.number) else {
            return Err(Error::form("the optional content group is not declared"));
        };
        let Object::Dictionary(dict) = self.get_object(group.id)? else {
            return Err(Error::malformed(
                "an optional content group must be a dictionary",
            ));
        };
        parse_usage(self, &dict)
    }

    /// Read a declared group's `/Usage /User` audience dictionary
    /// (8.11.4.4, Table 100).
    ///
    /// `id` must match a group listed in `/OCProperties /OCGs`; an undeclared
    /// group is refused. Returns `None` when the group carries no `/Usage` or
    /// its `/Usage` has no `/User` entry. `/Type` must be `/Ind`, `/Ttl` or
    /// `/Org`, and `/Name` must be a non-empty text string or a non-empty
    /// array of non-empty text strings. Malformed dictionaries, missing or
    /// unknown types, empty names, arrays past 4096 entries, reference cycles
    /// or chains deeper than 32 and text past the 4096-byte cap are refused.
    pub fn optional_content_group_usage_user(
        &self,
        id: ObjectId,
    ) -> Result<Option<OptionalContentUsageUser>> {
        let groups = self.optional_content_groups()?;
        let Some(group) = groups.iter().find(|group| group.id.number == id.number) else {
            return Err(Error::form("the optional content group is not declared"));
        };
        let Object::Dictionary(dict) = self.get_object(group.id)? else {
            return Err(Error::malformed(
                "an optional content group must be a dictionary",
            ));
        };
        let Some(usage) = usage_dictionary(self, &dict)? else {
            return Ok(None);
        };
        parse_usage_user(self, &usage)
    }
}

/// Whether a group or membership dictionary states `/Usage /View /ViewState
/// /OFF`, ignoring malformed entries so rendering never hides content on a
/// bad usage dictionary.
pub(crate) fn hides_view(document: &Document, dict: &Dictionary) -> bool {
    let Ok(Some(usage)) = usage_dictionary(document, dict) else {
        return false;
    };
    matches!(
        parse_state(document, &usage, b"View", b"ViewState"),
        Ok(Some(OptionalContentUsageState::Off))
    )
}

/// Parse a group dictionary's `/Usage`; `None` when absent or null.
pub(crate) fn parse_usage(
    document: &Document,
    dict: &Dictionary,
) -> Result<Option<OptionalContentUsage>> {
    let Some(usage) = usage_dictionary(document, dict)? else {
        return Ok(None);
    };
    Ok(Some(OptionalContentUsage {
        view_state: parse_state(document, &usage, b"View", b"ViewState")?.unwrap_or_default(),
        print_state: parse_state(document, &usage, b"Print", b"PrintState")?.unwrap_or_default(),
        export_state: parse_state(document, &usage, b"Export", b"ExportState")?.unwrap_or_default(),
        creator_info: parse_creator_info(document, &usage)?,
        language: parse_optional_text(document, &usage, b"Language")?,
        page_element: parse_optional_text(document, &usage, b"PageElement")?,
    }))
}

fn usage_dictionary(document: &Document, dict: &Dictionary) -> Result<Option<Dictionary>> {
    let Some(value) = dict.get(b"Usage") else {
        return Ok(None);
    };
    match document.resolve_oc(value)? {
        Object::Dictionary(usage) => Ok(Some(usage)),
        Object::Null => Ok(None),
        _ => Err(Error::malformed(
            "an optional content group /Usage must be a dictionary",
        )),
    }
}

fn parse_state(
    document: &Document,
    usage: &Dictionary,
    section: &[u8],
    state_key: &[u8],
) -> Result<Option<OptionalContentUsageState>> {
    let Some(value) = usage.get(section) else {
        return Ok(None);
    };
    let section = match document.resolve_oc(value)? {
        Object::Dictionary(section) => section,
        Object::Null => return Ok(None),
        _ => {
            return Err(Error::malformed(
                "an optional content usage application must be a dictionary",
            ));
        }
    };
    let Some(value) = section.get(state_key) else {
        return Ok(None);
    };
    match document.resolve_oc(value)? {
        Object::Name(name) => match name.as_slice() {
            b"ON" => Ok(Some(OptionalContentUsageState::On)),
            b"OFF" => Ok(Some(OptionalContentUsageState::Off)),
            _ => Err(Error::malformed(
                "an optional content usage state must be ON or OFF",
            )),
        },
        Object::Null => Ok(None),
        _ => Err(Error::malformed(
            "an optional content usage state must be a name",
        )),
    }
}

fn parse_creator_info(
    document: &Document,
    usage: &Dictionary,
) -> Result<Option<OptionalContentCreatorInfo>> {
    let Some(value) = usage.get(b"CreatorInfo") else {
        return Ok(None);
    };
    let info = match document.resolve_oc(value)? {
        Object::Dictionary(info) => info,
        Object::Null => return Ok(None),
        _ => {
            return Err(Error::malformed(
                "an optional content usage /CreatorInfo must be a dictionary",
            ));
        }
    };
    let Some(creator) = info.get(b"Creator") else {
        return Err(Error::malformed(
            "an optional content usage /CreatorInfo needs a /Creator string",
        ));
    };
    let creator = match document.resolve_oc(creator)? {
        Object::String(string) => crate::caps::text(&string)?,
        _ => {
            return Err(Error::malformed(
                "an optional content usage /CreatorInfo /Creator must be a string",
            ));
        }
    };
    Ok(Some(OptionalContentCreatorInfo {
        creator,
        producer: parse_optional_text(document, &info, b"Producer")?,
        creation_date: parse_optional_text(document, &info, b"CreationDate")?,
    }))
}

fn parse_usage_user(
    document: &Document,
    usage: &Dictionary,
) -> Result<Option<OptionalContentUsageUser>> {
    let Some(value) = usage.get(b"User") else {
        return Ok(None);
    };
    let user = match document.resolve_oc(value)? {
        Object::Dictionary(user) => user,
        Object::Null => return Ok(None),
        _ => {
            return Err(Error::malformed(
                "an optional content usage /User must be a dictionary",
            ));
        }
    };
    let Some(value) = user.get(b"Type") else {
        return Err(Error::malformed(
            "an optional content usage /User needs a /Type name",
        ));
    };
    let user_type = match document.resolve_oc(value)? {
        Object::Name(name) => match name.as_slice() {
            b"Ind" => OptionalContentUsageUserType::Individual,
            b"Ttl" => OptionalContentUsageUserType::Title,
            b"Org" => OptionalContentUsageUserType::Organization,
            _ => {
                return Err(Error::malformed(
                    "an optional content usage /User /Type must be Ind, Ttl or Org",
                ));
            }
        },
        _ => {
            return Err(Error::malformed(
                "an optional content usage /User /Type must be a name",
            ));
        }
    };
    let Some(value) = user.get(b"Name") else {
        return Err(Error::malformed(
            "an optional content usage /User needs a /Name",
        ));
    };
    let names = parse_user_names(document, value)?;
    Ok(Some(OptionalContentUsageUser { user_type, names }))
}

fn parse_user_names(document: &Document, value: &Object) -> Result<Vec<String>> {
    match document.resolve_oc(value)? {
        Object::String(string) => Ok(alloc::vec![parse_user_name(&string)?]),
        Object::Array(entries) => {
            if entries.is_empty() {
                return Err(Error::malformed(
                    "an optional content usage /User /Name must not be an empty array",
                ));
            }
            if entries.len() > MAX_OC_ENTRIES {
                return Err(Error::TooMany {
                    what: "optional content usage /User /Name entries",
                    limit: MAX_OC_ENTRIES,
                });
            }
            let mut names = Vec::with_capacity(entries.len());
            for entry in &entries {
                let Object::String(string) = document.resolve_oc(entry)? else {
                    return Err(Error::malformed(
                        "an optional content usage /User /Name entry must be a string",
                    ));
                };
                names.push(parse_user_name(&string)?);
            }
            Ok(names)
        }
        _ => Err(Error::malformed(
            "an optional content usage /User /Name must be a string or an array of strings",
        )),
    }
}

fn parse_user_name(string: &crate::object::PdfString) -> Result<String> {
    let name = crate::caps::text_named(string, "an optional content usage /User name")?;
    if name.is_empty() {
        return Err(Error::malformed(
            "an optional content usage /User name must not be empty",
        ));
    }
    Ok(name)
}

fn parse_optional_text(
    document: &Document,
    dict: &Dictionary,
    key: &[u8],
) -> Result<Option<String>> {
    let Some(value) = dict.get(key) else {
        return Ok(None);
    };
    match document.resolve_oc(value)? {
        Object::Null => Ok(None),
        Object::String(string) => Ok(Some(crate::caps::text(&string)?)),
        _ => Err(Error::malformed(
            "an optional content usage text must be a string",
        )),
    }
}

/// A `/Zoom` magnification range in an optional-content `/Usage` dictionary
/// (§8.11.4.4, Table 100).
///
/// `/min` defaults to `0.0` and `/max` defaults to [`f64::INFINITY`] (no upper
/// bound). Both bounds are non-negative magnification factors, and `/min`
/// shall not exceed `/max`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OptionalContentUsageZoom {
    /// `/min`: minimum magnification factor; defaults to `0.0`.
    pub min: f64,
    /// `/max`: maximum magnification factor; [`f64::INFINITY`] means no upper
    /// bound and writes no `/max` entry.
    pub max: f64,
}

impl Default for OptionalContentUsageZoom {
    fn default() -> Self {
        Self {
            min: 0.0,
            max: f64::INFINITY,
        }
    }
}

impl Document {
    /// Read a declared group's `/Usage /Zoom` magnification range
    /// (§8.11.4.4, Table 100).
    ///
    /// `id` must match a group listed in `/OCProperties /OCGs`; an undeclared
    /// group is refused. Returns `None` when the group carries no `/Usage` or
    /// no `/Zoom`. Missing `/min` defaults to `0.0` and missing `/max` to
    /// [`f64::INFINITY`]. A present `/min` or `/max` must be a finite
    /// non-negative integer or real, and `/min` must not exceed `/max`;
    /// malformed dictionaries, entries, reference cycles or chains deeper than
    /// 32 are refused.
    pub fn optional_content_group_usage_zoom(
        &self,
        id: ObjectId,
    ) -> Result<Option<OptionalContentUsageZoom>> {
        let groups = self.optional_content_groups()?;
        let Some(group) = groups.iter().find(|group| group.id.number == id.number) else {
            return Err(Error::form("the optional content group is not declared"));
        };
        let Object::Dictionary(dict) = self.get_object(group.id)? else {
            return Err(Error::malformed(
                "an optional content group must be a dictionary",
            ));
        };
        let Some(usage) = usage_dictionary(self, &dict)? else {
            return Ok(None);
        };
        parse_zoom(self, &usage)
    }
}

fn parse_zoom(document: &Document, usage: &Dictionary) -> Result<Option<OptionalContentUsageZoom>> {
    let Some(value) = usage.get(b"Zoom") else {
        return Ok(None);
    };
    let zoom = match document.resolve_oc(value)? {
        Object::Dictionary(zoom) => zoom,
        Object::Null => return Ok(None),
        _ => {
            return Err(Error::malformed(
                "an optional content usage /Zoom must be a dictionary",
            ));
        }
    };
    let min = parse_zoom_bound(document, &zoom, b"min")?.unwrap_or(0.0);
    let max = parse_zoom_bound(document, &zoom, b"max")?.unwrap_or(f64::INFINITY);
    if min > max {
        return Err(Error::malformed(
            "optional content usage /Zoom /min must not exceed /max",
        ));
    }
    Ok(Some(OptionalContentUsageZoom { min, max }))
}

fn parse_zoom_bound(document: &Document, zoom: &Dictionary, key: &[u8]) -> Result<Option<f64>> {
    let Some(value) = zoom.get(key) else {
        return Ok(None);
    };
    let number = match document.resolve_oc(value)? {
        Object::Null => return Ok(None),
        Object::Integer(value) => value as f64,
        Object::Real(value) if value.is_finite() => value,
        _ => {
            return Err(Error::malformed(
                "an optional content usage /Zoom bound must be a finite number",
            ));
        }
    };
    if !number.is_finite() || number < 0.0 {
        return Err(Error::malformed(
            "an optional content usage /Zoom bound must be a finite non-negative number",
        ));
    }
    Ok(Some(number))
}
