//! Optional-content group `/Usage` dictionaries (8.11.4.4).
//!
//! A group dictionary may carry a `/Usage` dictionary describing when its
//! content is shown: `/View`, `/Print` and `/Export` usage application
//! dictionaries each carry an ON/OFF state, alongside `/CreatorInfo`,
//! `/Language` and `/PageElement` metadata. Screen rendering only consults
//! `/View /ViewState`; the other entries are read, authored and preserved for
//! printing and export workflows.

use alloc::string::String;

use crate::document::Document;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId};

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
