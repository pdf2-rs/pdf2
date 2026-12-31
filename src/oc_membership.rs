//! Optional-content membership `/OCGs` and `/P` policy (§8.11.2.2,
//! Table 97).
//!
//! An optional content membership dictionary (`/Type /OCMD`) combines optional
//! content groups (`/Type /OCG`) with a policy name in `/P`: `/AllOn`,
//! `/AnyOn`, `/AnyOff` or `/AllOff`, defaulting to `/AnyOn`. `/OCGs` names one
//! OCG or an array of OCG references. A `/VE` visibility expression takes
//! precedence when present; this module only reads and authors `/OCGs` and
//! `/P` while preserving every other OCMD key.

use alloc::vec::Vec;

use crate::document::Document;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId};

/// Most entries one optional content membership `/OCGs` array may contain.
pub const MAX_OC_MEMBERSHIP_ENTRIES: usize = 4096;
/// Most indirect references followed while resolving one optional-content
/// value.
const MAX_OC_REFERENCE_DEPTH: usize = 32;

/// How an optional content membership dictionary combines its `/OCGs` groups
/// (§8.11.2.2, Table 97).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum OptionalContentMembershipPolicy {
    /// `/AllOn`: the group is visible when every member is visible.
    AllOn,
    /// `/AnyOn`: the group is visible when at least one member is visible;
    /// the default when `/P` is absent.
    #[default]
    AnyOn,
    /// `/AnyOff`: the group is visible when at least one member is hidden.
    AnyOff,
    /// `/AllOff`: the group is visible when every member is hidden.
    AllOff,
}

impl OptionalContentMembershipPolicy {
    /// The PDF name of this policy, without the leading slash.
    pub const fn as_name(self) -> &'static str {
        match self {
            Self::AllOn => "AllOn",
            Self::AnyOn => "AnyOn",
            Self::AnyOff => "AnyOff",
            Self::AllOff => "AllOff",
        }
    }

    fn from_name(name: &[u8]) -> Result<Self> {
        match name {
            b"AllOn" => Ok(Self::AllOn),
            b"AnyOn" => Ok(Self::AnyOn),
            b"AnyOff" => Ok(Self::AnyOff),
            b"AllOff" => Ok(Self::AllOff),
            _ => Err(Error::malformed(
                "an optional content membership /P must be AllOn, AnyOn, AnyOff or AllOff",
            )),
        }
    }
}

/// The `/OCGs` groups and `/P` policy of an optional content membership
/// dictionary (§8.11.2.2, Table 97).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct OptionalContentMembership {
    /// The `/P` combination policy; defaults to
    /// [`OptionalContentMembershipPolicy::AnyOn`].
    pub policy: OptionalContentMembershipPolicy,
    /// The optional content group ids named in `/OCGs`, in document order.
    pub groups: Vec<ObjectId>,
}

impl Document {
    /// Read an optional content membership dictionary's `/OCGs` groups and
    /// `/P` policy (§8.11.2.2, Table 97).
    ///
    /// `id` must name a dictionary whose `/Type`, when present, is `/OCMD`.
    /// An absent or null `/P` yields
    /// [`OptionalContentMembershipPolicy::AnyOn`]; otherwise `/P` must name
    /// `AllOn`, `AnyOn`, `AnyOff` or `AllOff`. An absent or null `/OCGs`
    /// yields no groups; otherwise `/OCGs` may be an indirect reference to one
    /// OCG dictionary or an array of indirect OCG references, and each
    /// resolved target must be a dictionary whose `/Type`, when present, is
    /// `/OCG`. Reference aliases resolve to the terminal OCG id.
    ///
    /// Malformed values, reference cycles, chains deeper than 32 and more
    /// than [`MAX_OC_MEMBERSHIP_ENTRIES`] array entries are refused.
    pub fn optional_content_membership(&self, id: ObjectId) -> Result<OptionalContentMembership> {
        let (resolved, _) = resolve_chain(self, &Object::Reference(id), &[])?;
        let Object::Dictionary(dict) = resolved else {
            return Err(Error::malformed(
                "an optional content membership dictionary must be a dictionary",
            ));
        };
        validate_membership_type(self, &dict)?;
        let policy = match dict.get(b"P") {
            Some(value) => parse_policy(self, value)?,
            None => OptionalContentMembershipPolicy::AnyOn,
        };
        let groups = match dict.get(b"OCGs") {
            Some(value) => parse_groups(self, value)?,
            None => Vec::new(),
        };
        Ok(OptionalContentMembership { policy, groups })
    }
}

fn parse_policy(document: &Document, value: &Object) -> Result<OptionalContentMembershipPolicy> {
    let (resolved, _) = resolve_chain(document, value, &[])?;
    match resolved {
        Object::Null => Ok(OptionalContentMembershipPolicy::AnyOn),
        Object::Name(name) => OptionalContentMembershipPolicy::from_name(&name),
        _ => Err(Error::malformed(
            "an optional content membership /P must be a name",
        )),
    }
}

fn parse_groups(document: &Document, value: &Object) -> Result<Vec<ObjectId>> {
    let (resolved, chain) = resolve_chain(document, value, &[])?;
    match resolved {
        Object::Null => Ok(Vec::new()),
        Object::Dictionary(dict) => {
            let Some(id) = chain.last().copied() else {
                return Err(Error::malformed(
                    "an optional content membership /OCGs entry must be an indirect reference to an OCG",
                ));
            };
            validate_ocg(document, &dict)?;
            Ok(alloc::vec![id])
        }
        Object::Array(items) => {
            if items.len() > MAX_OC_MEMBERSHIP_ENTRIES {
                return Err(Error::TooMany {
                    what: "an optional content membership /OCGs array",
                    limit: MAX_OC_MEMBERSHIP_ENTRIES,
                });
            }
            let mut groups = Vec::with_capacity(items.len());
            for item in &items {
                let (resolved, chain) = resolve_chain(document, item, &[])?;
                let Object::Dictionary(dict) = resolved else {
                    return Err(Error::malformed(
                        "an optional content membership /OCGs entry must be an indirect reference to an OCG",
                    ));
                };
                let Some(id) = chain.last().copied() else {
                    return Err(Error::malformed(
                        "an optional content membership /OCGs entry must be an indirect reference to an OCG",
                    ));
                };
                validate_ocg(document, &dict)?;
                groups.push(id);
            }
            Ok(groups)
        }
        _ => Err(Error::malformed(
            "an optional content membership /OCGs must be a dictionary or an array of OCG references",
        )),
    }
}

fn validate_membership_type(document: &Document, dict: &Dictionary) -> Result<()> {
    if let Some(kind) = dict.get(b"Type") {
        let (resolved, _) = resolve_chain(document, kind, &[])?;
        match resolved {
            Object::Name(name) if name.as_slice() == b"OCMD" => {}
            _ => {
                return Err(Error::malformed(
                    "an optional content membership dictionary /Type must be OCMD",
                ));
            }
        }
    }
    Ok(())
}

fn validate_ocg(document: &Document, dict: &Dictionary) -> Result<()> {
    if let Some(kind) = dict.get(b"Type") {
        let (resolved, _) = resolve_chain(document, kind, &[])?;
        match resolved {
            Object::Name(name) if name.as_slice() == b"OCG" => {}
            _ => {
                return Err(Error::malformed(
                    "an optional content membership /OCGs entry must reference an OCG",
                ));
            }
        }
    }
    Ok(())
}

/// Follow indirect references with cycle and depth guards, also refusing an id
/// already being resolved on the enclosing path.
fn resolve_chain(
    document: &Document,
    value: &Object,
    path: &[u32],
) -> Result<(Object, Vec<ObjectId>)> {
    let mut current = value.clone();
    let mut chain: Vec<ObjectId> = Vec::new();
    for _ in 0..MAX_OC_REFERENCE_DEPTH {
        match current {
            Object::Reference(raw_id) => {
                let id = document.canonical_id(raw_id);
                if path.contains(&id.number) || chain.iter().any(|seen| seen.number == id.number) {
                    return Err(Error::malformed(
                        "optional content membership reference cycle",
                    ));
                }
                chain.push(id);
                current = document.get_object(id)?;
            }
            other => return Ok((other, chain)),
        }
    }
    Err(Error::malformed(
        "optional content reference chain is too deep",
    ))
}
