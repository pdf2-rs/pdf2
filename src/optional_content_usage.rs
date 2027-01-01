//! Optional-content groups together with their `/Usage` dictionaries
//! (§8.11.4.4), read from a single parse of `/OCProperties`.
//!
//! [`Document::optional_content_with_usage`] reads the declaration once and
//! returns each group's default visibility alongside its parsed `/Usage`
//! dictionary, avoiding one full `/OCProperties` re-read per group that
//! [`Document::optional_content_group_usage`] performs.

use alloc::vec::Vec;

use crate::document::Document;
use crate::error::{Error, Result};
use crate::object::{Object, ObjectId};
use crate::oc_usage::{OptionalContentUsage, OptionalContentUsageState, parse_usage};
use crate::optional_content::{
    MAX_OC_CONFIG_ENTRIES, OcGroupEntry, OptionalContentBaseState, OptionalContentGroup,
};

/// One optional content group together with its `/Usage` dictionary
/// (8.11.4.4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OptionalContentGroupWithUsage {
    /// The group declaration, including its default visibility.
    pub group: OptionalContentGroup,
    /// The group's `/Usage` dictionary, `None` when the group carries none.
    pub usage: Option<OptionalContentUsage>,
}

/// The catalog's optional content properties with each group's `/Usage`
/// dictionary (8.11.4.4).
///
/// Parallel to [`OptionalContent`](crate::OptionalContent); both
/// [`Document::optional_content_with_usage`] and
/// [`Document::optional_content`] read `/OCProperties` once.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OptionalContentWithUsage {
    /// Every group declared in `/OCGs`, in declaration order, with its
    /// `/Usage` dictionary.
    pub groups: Vec<OptionalContentGroupWithUsage>,
    /// `/BaseState` of the configuration the reader starts from.
    pub base_state: OptionalContentBaseState,
    /// The groups the selected configuration lists in `/ON`.
    pub on: Vec<ObjectId>,
    /// The groups the selected configuration lists in `/OFF`.
    pub off: Vec<ObjectId>,
}

/// The groups and selected configuration read from `/OCProperties` before
/// default visibility is applied.
pub(crate) struct OcPropertiesRead {
    /// Groups in `/OCGs` order paired with their dictionaries.
    pub(crate) groups: Vec<OcGroupEntry>,
    /// The selected configuration, `None` when `/OCProperties` has no `/D`.
    pub(crate) config: Option<OcConfigRead>,
}

/// The parsed entries of the selected `/D` configuration.
pub(crate) struct OcConfigRead {
    /// `/BaseState` of the selected configuration.
    pub(crate) base_state: OptionalContentBaseState,
    /// Group ids listed in `/ON`.
    pub(crate) on: Vec<ObjectId>,
    /// Group ids listed in `/OFF`.
    pub(crate) off: Vec<ObjectId>,
}

impl Document {
    /// Read the catalog's `/OCProperties` optional content declaration together
    /// with each group's `/Usage` dictionary (8.11.4.4) in one pass.
    ///
    /// Returns `None` when the catalog carries no `/OCProperties` (or its
    /// value is null). The groups, default visibility and selected
    /// configuration are exactly those [`Document::optional_content`] reports,
    /// and each group's `usage` is what
    /// [`Document::optional_content_group_usage`] reports for that group, but
    /// the declaration is read and each group dictionary resolved only once.
    ///
    /// Malformed `/OCProperties`, configuration and `/Usage` dictionaries are
    /// refused with the same errors as the per-group readers; configuration
    /// errors take precedence over `/Usage` errors, which are reported in
    /// `/OCGs` declaration order.
    pub fn optional_content_with_usage(&self) -> Result<Option<OptionalContentWithUsage>> {
        let Some(read) = self.read_oc_properties()? else {
            return Ok(None);
        };
        let Some(config) = read.config else {
            let mut groups = Vec::with_capacity(read.groups.len());
            for entry in read.groups {
                let usage = self.group_usage(&entry)?;
                groups.push(OptionalContentGroupWithUsage {
                    group: entry.group,
                    usage,
                });
            }
            return Ok(Some(OptionalContentWithUsage {
                groups,
                base_state: OptionalContentBaseState::On,
                on: Vec::new(),
                off: Vec::new(),
            }));
        };
        let base_visible = !matches!(config.base_state, OptionalContentBaseState::Off);
        let mut groups = Vec::with_capacity(read.groups.len());
        for mut entry in read.groups {
            let usage = self.group_usage(&entry)?;
            let mut visible = base_visible;
            if config
                .off
                .iter()
                .any(|id| id.number == entry.group.id.number)
            {
                visible = false;
            }
            if config
                .on
                .iter()
                .any(|id| id.number == entry.group.id.number)
            {
                visible = true;
            }
            if usage
                .as_ref()
                .is_some_and(|usage| usage.view_state == OptionalContentUsageState::Off)
            {
                visible = false;
            }
            entry.group.visible_by_default = visible;
            groups.push(OptionalContentGroupWithUsage {
                group: entry.group,
                usage,
            });
        }
        Ok(Some(OptionalContentWithUsage {
            groups,
            base_state: config.base_state,
            on: config.on,
            off: config.off,
        }))
    }

    /// Parse one group's `/Usage`, refusing a group object that is not itself
    /// a dictionary like [`Document::optional_content_group_usage`].
    fn group_usage(&self, entry: &OcGroupEntry) -> Result<Option<OptionalContentUsage>> {
        if !entry.direct {
            return Err(Error::malformed(
                "an optional content group must be a dictionary",
            ));
        }
        parse_usage(self, &entry.dict)
    }

    /// Read the catalog's `/OCProperties` groups and selected configuration
    /// once; `None` when the catalog declares no `/OCProperties`.
    pub(crate) fn read_oc_properties(&self) -> Result<Option<OcPropertiesRead>> {
        let root = match self.trailer().get(b"Root") {
            Some(Object::Reference(id)) => *id,
            _ => {
                return Err(Error::Malformed {
                    what: "trailer /Root must be an indirect reference",
                    offset: None,
                });
            }
        };
        let Some(value) = self.with_object(root, |object| {
            let Object::Dictionary(catalog) = object else {
                return Err(Error::Malformed {
                    what: "catalog /Root is not a dictionary",
                    offset: None,
                });
            };
            Ok(catalog.get(b"OCProperties").cloned())
        })?
        else {
            return Ok(None);
        };
        let properties = self.resolve_oc(&value)?;
        let Object::Dictionary(properties) = properties else {
            if matches!(properties, Object::Null) {
                return Ok(None);
            }
            return Err(Error::malformed("/OCProperties must be a dictionary"));
        };

        let groups = self.oc_groups(&properties)?;
        let config = match self.oc_config(&properties)? {
            None => None,
            Some(config) => {
                let base_state = match config.get(b"BaseState") {
                    Some(value) => match self.resolve_oc(value)? {
                        Object::Name(name) => match name.as_slice() {
                            b"ON" => OptionalContentBaseState::On,
                            b"OFF" => OptionalContentBaseState::Off,
                            b"Unchanged" => OptionalContentBaseState::Unchanged,
                            _ => {
                                return Err(Error::malformed(
                                    "optional content /BaseState must be ON, OFF or Unchanged",
                                ));
                            }
                        },
                        _ => {
                            return Err(Error::malformed(
                                "optional content /BaseState must be a name",
                            ));
                        }
                    },
                    None => OptionalContentBaseState::On,
                };
                let mut budget = MAX_OC_CONFIG_ENTRIES;
                let on = self.oc_config_entries(&config, b"ON", &mut budget)?;
                let off = self.oc_config_entries(&config, b"OFF", &mut budget)?;
                Some(OcConfigRead {
                    base_state,
                    on,
                    off,
                })
            }
        };
        Ok(Some(OcPropertiesRead { groups, config }))
    }
}
