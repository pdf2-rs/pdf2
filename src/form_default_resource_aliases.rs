//! AcroForm `/DR` non-font resource aliases (§12.7.2, Table 218).
//!
//! Beyond `/DR /Font` and `/DR /ColorSpace`, a form's default resources bind
//! `/ExtGState`, `/Pattern`, `/Shading`, `/XObject` and `/Properties` aliases.
//! [`Document::form_default_resource_aliases`] reads those five categories
//! with the same bounded reference chains, entry caps and malformed-dictionary
//! refusals as [`Document::form_default_resources`].

use alloc::collections::BTreeMap;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use crate::caps;
use crate::document::{Document, ObjectSource};
use crate::error::{Error, Result};
use crate::form_authoring::MAX_FORM_AUTHORING_ENTRIES;
use crate::object::{Dictionary, Object, ObjectId};

/// Longest chain of indirect references followed for one value.
const MAX_REFERENCE_DEPTH: usize = 32;

/// One non-font `/AcroForm /DR` resource alias and its target summary.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormDefaultResourceAlias {
    /// The resource alias the content stream refers to, without the leading
    /// `/`.
    pub alias: String,
    /// The target's indirect object id, or `None` when the target is stored
    /// directly in `/DR`.
    pub object_id: Option<ObjectId>,
    /// Subtype summary for the category: `/ExtGState` reports its `/Type`
    /// name; `/Pattern` reports `Tiling` or `Shading` from `/PatternType`;
    /// `/Shading` reports its `/ShadingType` integer; `/XObject` reports its
    /// `/Subtype` name; `/Properties` reports its `/Type` name, or `/Subtype`
    /// when `/Type` is absent. `None` when the target omits the entry.
    pub subtype: Option<String>,
}

/// The non-font `/AcroForm /DR` resource aliases (Table 218).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FormDefaultResourceDetail {
    /// `/DR /ExtGState` aliases in dictionary order.
    pub ext_gstates: Vec<FormDefaultResourceAlias>,
    /// `/DR /Pattern` aliases in dictionary order.
    pub patterns: Vec<FormDefaultResourceAlias>,
    /// `/DR /Shading` aliases in dictionary order.
    pub shadings: Vec<FormDefaultResourceAlias>,
    /// `/DR /XObject` aliases in dictionary order.
    pub xobjects: Vec<FormDefaultResourceAlias>,
    /// `/DR /Properties` aliases in dictionary order.
    pub properties: Vec<FormDefaultResourceAlias>,
}

fn resource_name(key: &[u8], what: &'static str) -> Result<String> {
    if key.is_empty() {
        return Err(Error::malformed(what));
    }
    caps::bytes(key)
}

fn bounded_count(count: usize, what: &'static str) -> Result<()> {
    if count > MAX_FORM_AUTHORING_ENTRIES {
        return Err(Error::TooMany {
            what,
            limit: MAX_FORM_AUTHORING_ENTRIES,
        });
    }
    Ok(())
}

/// The next object an indirect chain points at, or the inspected terminal.
enum Step<T> {
    Next(ObjectId),
    Terminal(T),
    Uninspected,
}

/// Follow an indirect reference chain, borrowing each object through
/// [`ObjectSource::with_object`] and inspecting only the terminal object.
fn resolve_chain<S, T>(
    source: &S,
    value: &Object,
    mut inspect: impl FnMut(&Object) -> Result<T>,
) -> Result<T>
where
    S: ObjectSource + ?Sized,
{
    let mut id = match value {
        Object::Reference(id) => *id,
        other => return inspect(other),
    };
    let mut seen = [ObjectId::new(0, 0); MAX_REFERENCE_DEPTH];
    for hop in 0..MAX_REFERENCE_DEPTH {
        if seen[..hop].contains(&id) {
            return Err(Error::malformed(
                "an indirect reference chain contains a cycle",
            ));
        }
        seen[hop] = id;
        let step = source.with_object(id, |object| match object {
            Object::Reference(next) => Ok(Step::Next(*next)),
            other if hop + 1 < MAX_REFERENCE_DEPTH => Ok(Step::Terminal(inspect(other)?)),
            _ => Ok(Step::Uninspected),
        })?;
        match step {
            Step::Next(next) => id = next,
            Step::Terminal(value) => return Ok(value),
            Step::Uninspected => break,
        }
    }
    Err(Error::malformed("an indirect reference chain is too deep"))
}

/// The `/DR` resource categories this reader summarises.
#[derive(Clone, Copy)]
enum Kind {
    ExtGState,
    Pattern,
    Shading,
    XObject,
    Properties,
}

impl Kind {
    fn category_message(self) -> &'static str {
        match self {
            Self::ExtGState => "an /AcroForm /DR /ExtGState must be a dictionary",
            Self::Pattern => "an /AcroForm /DR /Pattern must be a dictionary",
            Self::Shading => "an /AcroForm /DR /Shading must be a dictionary",
            Self::XObject => "an /AcroForm /DR /XObject must be a dictionary",
            Self::Properties => "an /AcroForm /DR /Properties must be a dictionary",
        }
    }

    fn entries_what(self) -> &'static str {
        match self {
            Self::ExtGState => "/AcroForm /DR /ExtGState entries",
            Self::Pattern => "/AcroForm /DR /Pattern entries",
            Self::Shading => "/AcroForm /DR /Shading entries",
            Self::XObject => "/AcroForm /DR /XObject entries",
            Self::Properties => "/AcroForm /DR /Properties entries",
        }
    }

    fn empty_alias(self) -> &'static str {
        match self {
            Self::ExtGState => "an /AcroForm /DR /ExtGState alias must not be empty",
            Self::Pattern => "an /AcroForm /DR /Pattern alias must not be empty",
            Self::Shading => "an /AcroForm /DR /Shading alias must not be empty",
            Self::XObject => "an /AcroForm /DR /XObject alias must not be empty",
            Self::Properties => "an /AcroForm /DR /Properties alias must not be empty",
        }
    }

    fn duplicate_alias(self) -> &'static str {
        match self {
            Self::ExtGState => "an /AcroForm /DR /ExtGState alias appears more than once",
            Self::Pattern => "an /AcroForm /DR /Pattern alias appears more than once",
            Self::Shading => "an /AcroForm /DR /Shading alias appears more than once",
            Self::XObject => "an /AcroForm /DR /XObject alias appears more than once",
            Self::Properties => "an /AcroForm /DR /Properties alias appears more than once",
        }
    }

    fn entry_message(self) -> &'static str {
        match self {
            Self::ExtGState => "an /AcroForm /DR /ExtGState entry must be a dictionary",
            Self::Pattern => "an /AcroForm /DR /Pattern entry must be a dictionary or stream",
            Self::Shading => "an /AcroForm /DR /Shading entry must be a dictionary or stream",
            Self::XObject => "an /AcroForm /DR /XObject entry must be a dictionary or stream",
            Self::Properties => "an /AcroForm /DR /Properties entry must be a dictionary",
        }
    }
}

/// A shallow view of one summary field, enough to follow a reference without
/// cloning the resource dictionary.
#[derive(Clone)]
enum Field {
    Missing,
    Null,
    Reference(ObjectId),
    Name(Vec<u8>),
    Integer(i64),
    Other,
}

fn field(dict: &Dictionary, key: &[u8]) -> Field {
    match dict.get(key) {
        None => Field::Missing,
        Some(Object::Null) => Field::Null,
        Some(Object::Reference(id)) => Field::Reference(*id),
        Some(Object::Name(name)) => Field::Name(name.clone()),
        Some(Object::Integer(value)) => Field::Integer(*value),
        Some(_) => Field::Other,
    }
}

/// The summary fields of one `/DR` resource target.
#[derive(Clone)]
struct Target {
    type_field: Field,
    subtype: Field,
    pattern_type: Field,
    shading_type: Field,
}

fn target_of(dict: &Dictionary) -> Target {
    Target {
        type_field: field(dict, b"Type"),
        subtype: field(dict, b"Subtype"),
        pattern_type: field(dict, b"PatternType"),
        shading_type: field(dict, b"ShadingType"),
    }
}

/// One direct `/DR` category entry: a reference to follow, an inline target's
/// summary fields, or a value that is not a dictionary or stream.
enum Entry {
    Reference(ObjectId),
    Target(Target),
    Other,
}

fn entry_of(object: &Object, kind: Kind) -> Entry {
    match object {
        Object::Reference(id) => Entry::Reference(*id),
        Object::Dictionary(dict) => Entry::Target(target_of(dict)),
        Object::Stream(stream) if !matches!(kind, Kind::ExtGState | Kind::Properties) => {
            Entry::Target(target_of(stream.dict()))
        }
        _ => Entry::Other,
    }
}

/// One `/DR` resource category: missing, null, a reference to resolve, an
/// inline dictionary already snapshotted, or a non-dictionary value.
enum Category {
    Missing,
    Null,
    Reference(ObjectId),
    Entries(Vec<(Vec<u8>, Entry)>),
    Other,
}

fn category_of(value: Option<&Object>, kind: Kind) -> Category {
    match value {
        None => Category::Missing,
        Some(Object::Null) => Category::Null,
        Some(Object::Reference(id)) => Category::Reference(*id),
        Some(Object::Dictionary(dict)) => Category::Entries(snapshot(dict, kind)),
        Some(_) => Category::Other,
    }
}

fn snapshot(dict: &Dictionary, kind: Kind) -> Vec<(Vec<u8>, Entry)> {
    dict.entries()
        .iter()
        .map(|(key, value)| (key.clone(), entry_of(value, kind)))
        .collect()
}

fn category_entries<S: ObjectSource + ?Sized>(
    source: &S,
    category: Category,
    kind: Kind,
) -> Result<Vec<(Vec<u8>, Entry)>> {
    let entries = match category {
        Category::Missing | Category::Null => return Ok(Vec::new()),
        Category::Entries(entries) => entries,
        Category::Other => return Err(Error::malformed(kind.category_message())),
        Category::Reference(id) => {
            let resolved = resolve_chain(source, &Object::Reference(id), |object| match object {
                Object::Dictionary(dict) => Ok(Some(snapshot(dict, kind))),
                Object::Null => Ok(None),
                _ => Err(Error::malformed(kind.category_message())),
            })?;
            match resolved {
                Some(entries) => entries,
                None => return Ok(Vec::new()),
            }
        }
    };
    bounded_count(entries.len(), kind.entries_what())?;
    Ok(entries)
}

fn summary_name<S: ObjectSource + ?Sized>(
    source: &S,
    value: &Field,
    message: &'static str,
) -> Result<Option<String>> {
    match value {
        Field::Missing | Field::Null => Ok(None),
        Field::Name(name) => Ok(Some(caps::bytes(name)?)),
        Field::Reference(id) => {
            resolve_chain(source, &Object::Reference(*id), |object| match object {
                Object::Name(name) => Ok(Some(caps::bytes(name)?)),
                Object::Null => Ok(None),
                _ => Err(Error::malformed(message)),
            })
        }
        _ => Err(Error::malformed(message)),
    }
}

fn summary_integer<S: ObjectSource + ?Sized>(
    source: &S,
    value: &Field,
    message: &'static str,
) -> Result<Option<i64>> {
    match value {
        Field::Missing | Field::Null => Ok(None),
        Field::Integer(number) => Ok(Some(*number)),
        Field::Reference(id) => {
            resolve_chain(source, &Object::Reference(*id), |object| match object {
                Object::Integer(number) => Ok(Some(*number)),
                Object::Null => Ok(None),
                _ => Err(Error::malformed(message)),
            })
        }
        _ => Err(Error::malformed(message)),
    }
}

fn subtype_of<S: ObjectSource + ?Sized>(
    source: &S,
    target: &Target,
    kind: Kind,
) -> Result<Option<String>> {
    match kind {
        Kind::ExtGState => summary_name(
            source,
            &target.type_field,
            "an /AcroForm /DR /ExtGState /Type must be a name",
        ),
        Kind::Pattern => {
            let message = "an /AcroForm /DR /Pattern /PatternType must be an integer";
            match summary_integer(source, &target.pattern_type, message)? {
                None => Ok(None),
                Some(1) => Ok(Some("Tiling".to_string())),
                Some(2) => Ok(Some("Shading".to_string())),
                Some(_) => Err(Error::malformed(
                    "an /AcroForm /DR /Pattern /PatternType must be 1 or 2",
                )),
            }
        }
        Kind::Shading => {
            let message = "an /AcroForm /DR /Shading /ShadingType must be an integer";
            match summary_integer(source, &target.shading_type, message)? {
                None => Ok(None),
                Some(value @ 1..=7) => Ok(Some(value.to_string())),
                Some(_) => Err(Error::malformed(
                    "an /AcroForm /DR /Shading /ShadingType must be between 1 and 7",
                )),
            }
        }
        Kind::XObject => summary_name(
            source,
            &target.subtype,
            "an /AcroForm /DR /XObject /Subtype must be a name",
        ),
        Kind::Properties => {
            let message = "an /AcroForm /DR /Properties /Type must be a name";
            match summary_name(source, &target.type_field, message)? {
                Some(name) => Ok(Some(name)),
                None => summary_name(
                    source,
                    &target.subtype,
                    "an /AcroForm /DR /Properties /Subtype must be a name",
                ),
            }
        }
    }
}

fn alias_entry<S: ObjectSource + ?Sized>(
    source: &S,
    alias: String,
    entry: &Entry,
    kind: Kind,
) -> Result<FormDefaultResourceAlias> {
    let (object_id, target) = match entry {
        Entry::Target(target) => (None, target.clone()),
        Entry::Reference(id) => {
            let target = resolve_chain(source, &Object::Reference(*id), |object| match object {
                Object::Dictionary(dict) => Ok(target_of(dict)),
                Object::Stream(stream) if !matches!(kind, Kind::ExtGState | Kind::Properties) => {
                    Ok(target_of(stream.dict()))
                }
                _ => Err(Error::malformed(kind.entry_message())),
            })?;
            (Some(*id), target)
        }
        Entry::Other => return Err(Error::malformed(kind.entry_message())),
    };
    Ok(FormDefaultResourceAlias {
        alias,
        object_id,
        subtype: subtype_of(source, &target, kind)?,
    })
}

fn aliases<S: ObjectSource + ?Sized>(
    source: &S,
    entries: &[(Vec<u8>, Entry)],
    kind: Kind,
) -> Result<Vec<FormDefaultResourceAlias>> {
    let mut seen: BTreeMap<&[u8], ()> = BTreeMap::new();
    let mut out = Vec::with_capacity(entries.len());
    for (key, entry) in entries {
        if seen.insert(key.as_slice(), ()).is_some() {
            return Err(Error::malformed(kind.duplicate_alias()));
        }
        let alias = resource_name(key, kind.empty_alias())?;
        out.push(alias_entry(source, alias, entry, kind)?);
    }
    Ok(out)
}

impl Document {
    /// Read the `/AcroForm /DR` non-font resource aliases (§12.7.2,
    /// Table 218).
    ///
    /// Returns `/DR /ExtGState`, `/DR /Pattern`, `/DR /Shading`,
    /// `/DR /XObject` and `/DR /Properties` aliases in dictionary order, each
    /// with its direct or indirect target object id and subtype summary. A
    /// missing `/AcroForm`, `/DR` or resource category, and a `null` `/DR` or
    /// category, yields an empty category. Non-dictionary `/DR` or categories,
    /// empty or duplicate aliases, non-dictionary entries, malformed subtype
    /// summaries, cyclic or over-deep reference chains, missing objects,
    /// entries past [`crate::form_authoring::MAX_FORM_AUTHORING_ENTRIES`] and
    /// over-cap `/DR` dictionaries are refused.
    pub fn form_default_resource_aliases(&self) -> Result<FormDefaultResourceDetail> {
        let Some(acro) = crate::forms::acro_form(self)? else {
            return Ok(FormDefaultResourceDetail::default());
        };
        let Some(value) = acro.get(b"DR") else {
            return Ok(FormDefaultResourceDetail::default());
        };
        let categories = resolve_chain(self, value, |object| match object {
            Object::Dictionary(dr) => {
                bounded_count(dr.entries().len(), "/AcroForm /DR entries")?;
                Ok(Some((
                    category_of(dr.get(b"ExtGState"), Kind::ExtGState),
                    category_of(dr.get(b"Pattern"), Kind::Pattern),
                    category_of(dr.get(b"Shading"), Kind::Shading),
                    category_of(dr.get(b"XObject"), Kind::XObject),
                    category_of(dr.get(b"Properties"), Kind::Properties),
                )))
            }
            Object::Null => Ok(None),
            _ => Err(Error::malformed("/AcroForm /DR must be a dictionary")),
        })?;
        let Some((ext_gstates, patterns, shadings, xobjects, properties)) = categories else {
            return Ok(FormDefaultResourceDetail::default());
        };
        let ext_gstates = aliases(
            self,
            &category_entries(self, ext_gstates, Kind::ExtGState)?,
            Kind::ExtGState,
        )?;
        let patterns = aliases(
            self,
            &category_entries(self, patterns, Kind::Pattern)?,
            Kind::Pattern,
        )?;
        let shadings = aliases(
            self,
            &category_entries(self, shadings, Kind::Shading)?,
            Kind::Shading,
        )?;
        let xobjects = aliases(
            self,
            &category_entries(self, xobjects, Kind::XObject)?,
            Kind::XObject,
        )?;
        let properties = aliases(
            self,
            &category_entries(self, properties, Kind::Properties)?,
            Kind::Properties,
        )?;
        Ok(FormDefaultResourceDetail {
            ext_gstates,
            patterns,
            shadings,
            xobjects,
            properties,
        })
    }
}
