//! Page `/Resources /ExtGState` soft-mask entry (§8.4.5 Table 57,
//! §11.6.5.1 Table 143).
//!
//! [`Document::page_ext_gstate_soft_mask_states`] reads each named
//! `/ExtGState` resource's `/SMask` entry, resolving indirect resource maps,
//! state dictionaries and values with the same entry and name bounds as the
//! other page resource readers. [`ExtGStateSoftMaskEntries`] is the parallel
//! authoring payload used by
//! [`set_page_ext_gstate_soft_mask`](crate::MutableDocument::set_page_ext_gstate_soft_mask)
//! and
//! [`clear_page_ext_gstate_soft_mask`](crate::MutableDocument::clear_page_ext_gstate_soft_mask).

use alloc::string::String;
use alloc::vec::Vec;

use crate::caps;
use crate::document::{Document, ObjectSource};
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId};
use crate::page_extgstate::{MAX_EXTGSTATE_ENTRIES, extgstate_resolve};

/// Most colour components in a `/SMask` `/BC` backdrop colour.
const MAX_BACKDROP_COMPONENTS: usize = 4;

/// The `/S` subtype of a soft-mask dictionary (§11.6.5.1 Table 143).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExtGStateSoftMaskKind {
    /// `/S /Alpha`: mask values derive from the group's alpha.
    Alpha,
    /// `/S /Luminosity`: mask values derive from the group's luminosity.
    Luminosity,
}

impl ExtGStateSoftMaskKind {
    /// The `/S` name bytes.
    pub(crate) const fn name(self) -> &'static [u8] {
        match self {
            Self::Alpha => b"Alpha",
            Self::Luminosity => b"Luminosity",
        }
    }
}

/// A `/TR` transfer function to write into a soft-mask dictionary
/// (§11.6.5.1 Table 143).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExtGStateSoftMaskTransfer {
    /// `/TR /Identity`: the identity transfer function.
    Identity,
    /// `/TR n g R`: an indirect reference to a function dictionary or stream.
    Function(ObjectId),
}

/// A parsed `/SMask` soft-mask dictionary (§11.6.5.1 Table 143).
#[derive(Debug, Clone, PartialEq)]
pub struct ExtGStateSoftMaskDictionary {
    /// `/S` subtype (`Alpha` or `Luminosity`).
    pub kind: ExtGStateSoftMaskKind,
    /// Object number named by `/G` when it is an indirect reference; `None`
    /// when `/G` is a direct form XObject stream.
    pub group: Option<ObjectId>,
    /// `/BC` backdrop colour components, absent when the entry is missing or
    /// null.
    pub backdrop: Option<Vec<f64>>,
    /// Whether a validated `/TR` transfer entry is present, including
    /// `/TR /Identity`.
    pub has_transfer: bool,
}

/// The `/SMask` entry of one named page `/ExtGState` resource (§8.4.5
/// Table 57).
#[derive(Debug, Clone, PartialEq)]
pub enum ExtGStateSoftMask {
    /// `/SMask /None`: no soft mask.
    None,
    /// `/SMask << /S ... /G ... >>`: a soft-mask dictionary.
    Dictionary(ExtGStateSoftMaskDictionary),
}

/// Soft-mask entry of one named page `/ExtGState` resource (§8.4.5 Table 57).
#[derive(Debug, Clone, PartialEq)]
pub struct ExtGStateSoftMaskState {
    /// Resource name of the state in `/Resources /ExtGState`.
    pub name: String,
    /// `/SMask` value, absent when the entry is missing or null.
    pub soft_mask: Option<ExtGStateSoftMask>,
}

/// Alias for [`ExtGStateSoftMaskState`].
pub type PageExtGStateSoftMaskState = ExtGStateSoftMaskState;

/// A soft-mask dictionary to write into one named `/ExtGState` resource
/// (§11.6.5.1 Table 143).
#[derive(Debug, Clone, PartialEq)]
pub struct ExtGStateSoftMaskSpec {
    /// `/S` subtype (`Alpha` or `Luminosity`).
    pub kind: ExtGStateSoftMaskKind,
    /// Indirect reference to the `/G` form XObject stream.
    pub group: ObjectId,
    /// `/BC` backdrop colour components: 1, 3 or 4 finite numbers.
    pub backdrop: Option<Vec<f64>>,
    /// `/TR` transfer function, absent when the entry is omitted.
    pub transfer: Option<ExtGStateSoftMaskTransfer>,
}

/// A `/SMask` value to write into one named `/ExtGState` resource.
#[derive(Debug, Clone, PartialEq)]
pub enum ExtGStateSoftMaskSetting {
    /// `/SMask /None`: write the name `None`.
    None,
    /// `/SMask << ... >>`: write a soft-mask dictionary.
    Dictionary(ExtGStateSoftMaskSpec),
}

/// Soft-mask entry to write into one named `/ExtGState` resource (§8.4.5
/// Table 57).
///
/// A `Some` setting writes the matching `/SMask` value; `None` removes the
/// entry while preserving unrelated state keys.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ExtGStateSoftMaskEntries {
    /// `/SMask` value to write: `/None`, a soft-mask dictionary, or absent.
    pub soft_mask: Option<ExtGStateSoftMaskSetting>,
}

/// Validate a `/BC` backdrop colour: 1, 3 or 4 finite components.
pub(crate) fn validate_backdrop(backdrop: &[f64]) -> Result<()> {
    if matches!(backdrop.len(), 1 | 3 | 4) && backdrop.iter().all(|value| value.is_finite()) {
        Ok(())
    } else {
        Err(Error::malformed(
            "an /ExtGState /SMask /BC backdrop colour must have 1, 3 or 4 finite components",
        ))
    }
}

fn check_dictionary_entries(dict: &Dictionary, what: &'static str) -> Result<()> {
    if dict.entries().len() > MAX_EXTGSTATE_ENTRIES {
        return Err(Error::TooMany {
            what,
            limit: MAX_EXTGSTATE_ENTRIES,
        });
    }
    Ok(())
}

fn check_function_dictionary<S: ObjectSource + ?Sized>(
    source: &S,
    dict: &Dictionary,
    what: &'static str,
) -> Result<()> {
    check_dictionary_entries(dict, what)?;
    let Some(value) = dict.get(b"FunctionType") else {
        return Err(Error::malformed(
            "an /ExtGState /SMask /TR transfer function must carry /FunctionType",
        ));
    };
    match extgstate_resolve(source, value)? {
        Some(Object::Integer(kind)) if (0..=4).contains(&kind) => Ok(()),
        _ => Err(Error::malformed(
            "an /ExtGState /SMask /TR /FunctionType must be an integer between 0 and 4",
        )),
    }
}

fn check_form_stream<S: ObjectSource + ?Sized>(
    source: &S,
    stream: &crate::object::Stream,
) -> Result<()> {
    check_dictionary_entries(
        stream.dict(),
        "an /ExtGState /SMask /G form stream dictionary's entries",
    )?;
    if let Some(value) = stream.dict().get(b"Subtype") {
        match extgstate_resolve(source, value)? {
            None => {}
            Some(Object::Name(name)) if name.as_slice() == b"Form" => {}
            Some(_) => {
                return Err(Error::malformed(
                    "an /ExtGState /SMask /G stream must have /Subtype /Form",
                ));
            }
        }
    }
    Ok(())
}

/// Validate the object references and values of a soft-mask payload before the
/// page changes.
pub(crate) fn validate_extgstate_soft_mask_entries<S: ObjectSource + ?Sized>(
    source: &S,
    entries: &ExtGStateSoftMaskEntries,
) -> Result<()> {
    let Some(setting) = &entries.soft_mask else {
        return Ok(());
    };
    let setting = match setting {
        ExtGStateSoftMaskSetting::None => return Ok(()),
        ExtGStateSoftMaskSetting::Dictionary(spec) => spec,
    };
    if let Some(backdrop) = &setting.backdrop {
        validate_backdrop(backdrop)?;
    }
    let group = extgstate_resolve(source, &Object::Reference(setting.group))?;
    match group {
        Some(Object::Stream(stream)) => check_form_stream(source, &stream)?,
        _ => {
            return Err(Error::malformed(
                "an /ExtGState /SMask /G entry must reference a form XObject stream",
            ));
        }
    }
    if let Some(transfer) = &setting.transfer {
        match transfer {
            ExtGStateSoftMaskTransfer::Identity => {}
            ExtGStateSoftMaskTransfer::Function(id) => {
                match extgstate_resolve(source, &Object::Reference(*id))? {
                    Some(Object::Dictionary(dict)) => check_function_dictionary(
                        source,
                        &dict,
                        "an /ExtGState /SMask /TR function dictionary's entries",
                    )?,
                    Some(Object::Stream(stream)) => check_function_dictionary(
                        source,
                        stream.dict(),
                        "an /ExtGState /SMask /TR function stream dictionary's entries",
                    )?,
                    _ => {
                        return Err(Error::malformed(
                            "an /ExtGState /SMask /TR function must be a function dictionary or stream",
                        ));
                    }
                }
            }
        }
    }
    Ok(())
}

fn read_type<S: ObjectSource + ?Sized>(source: &S, dict: &Dictionary) -> Result<()> {
    let Some(value) = dict.get(b"Type") else {
        return Ok(());
    };
    match extgstate_resolve(source, value)? {
        None => Ok(()),
        Some(Object::Name(name)) if name.as_slice() == b"SoftMask" => Ok(()),
        Some(_) => Err(Error::malformed(
            "an /ExtGState /SMask /Type entry must be /SoftMask",
        )),
    }
}

fn read_kind<S: ObjectSource + ?Sized>(
    source: &S,
    dict: &Dictionary,
) -> Result<ExtGStateSoftMaskKind> {
    let Some(value) = dict.get(b"S") else {
        return Err(Error::malformed(
            "an /ExtGState /SMask dictionary is missing /S",
        ));
    };
    match extgstate_resolve(source, value)? {
        Some(Object::Name(name)) if name.as_slice() == b"Alpha" => Ok(ExtGStateSoftMaskKind::Alpha),
        Some(Object::Name(name)) if name.as_slice() == b"Luminosity" => {
            Ok(ExtGStateSoftMaskKind::Luminosity)
        }
        _ => Err(Error::malformed(
            "an /ExtGState /SMask /S entry must be /Alpha or /Luminosity",
        )),
    }
}

fn read_group<S: ObjectSource + ?Sized>(source: &S, dict: &Dictionary) -> Result<Option<ObjectId>> {
    let Some(value) = dict.get(b"G") else {
        return Err(Error::malformed(
            "an /ExtGState /SMask dictionary is missing /G",
        ));
    };
    let group_id = value.as_reference();
    match extgstate_resolve(source, value)? {
        None => Err(Error::malformed(
            "an /ExtGState /SMask dictionary is missing /G",
        )),
        Some(Object::Stream(stream)) => {
            check_form_stream(source, &stream)?;
            Ok(group_id)
        }
        Some(_) => Err(Error::malformed(
            "an /ExtGState /SMask /G entry must be a form XObject stream",
        )),
    }
}

fn read_backdrop<S: ObjectSource + ?Sized>(
    source: &S,
    dict: &Dictionary,
) -> Result<Option<Vec<f64>>> {
    let Some(value) = dict.get(b"BC") else {
        return Ok(None);
    };
    let Some(resolved) = extgstate_resolve(source, value)? else {
        return Ok(None);
    };
    let Object::Array(items) = resolved else {
        return Err(Error::malformed(
            "an /ExtGState /SMask /BC backdrop colour must be an array",
        ));
    };
    if items.len() > MAX_BACKDROP_COMPONENTS {
        return Err(Error::TooMany {
            what: "an /ExtGState /SMask /BC backdrop colour's components",
            limit: MAX_BACKDROP_COMPONENTS,
        });
    }
    let mut values = Vec::with_capacity(items.len());
    for item in &items {
        let number = match extgstate_resolve(source, item)? {
            Some(Object::Integer(value)) => value as f64,
            Some(Object::Real(value)) => value,
            _ => {
                return Err(Error::malformed(
                    "an /ExtGState /SMask /BC backdrop components must be finite numbers",
                ));
            }
        };
        if !number.is_finite() {
            return Err(Error::malformed(
                "an /ExtGState /SMask /BC backdrop components must be finite numbers",
            ));
        }
        values.push(number);
    }
    validate_backdrop(&values)?;
    Ok(Some(values))
}

fn read_transfer<S: ObjectSource + ?Sized>(source: &S, dict: &Dictionary) -> Result<bool> {
    let Some(value) = dict.get(b"TR") else {
        return Ok(false);
    };
    match extgstate_resolve(source, value)? {
        None => Ok(false),
        Some(Object::Name(name)) if name.as_slice() == b"Identity" => Ok(true),
        Some(Object::Dictionary(function)) => {
            check_function_dictionary(
                source,
                &function,
                "an /ExtGState /SMask /TR function dictionary's entries",
            )?;
            Ok(true)
        }
        Some(Object::Stream(stream)) => {
            check_function_dictionary(
                source,
                stream.dict(),
                "an /ExtGState /SMask /TR function stream dictionary's entries",
            )?;
            Ok(true)
        }
        Some(_) => Err(Error::malformed(
            "an /ExtGState /SMask /TR transfer function must be /Identity, a function dictionary or a stream",
        )),
    }
}

fn read_soft_mask_dictionary<S: ObjectSource + ?Sized>(
    source: &S,
    mask: &Dictionary,
) -> Result<ExtGStateSoftMaskDictionary> {
    check_dictionary_entries(mask, "an /ExtGState /SMask dictionary's entries")?;
    read_type(source, mask)?;
    let kind = read_kind(source, mask)?;
    let group = read_group(source, mask)?;
    let backdrop = read_backdrop(source, mask)?;
    let has_transfer = read_transfer(source, mask)?;
    Ok(ExtGStateSoftMaskDictionary {
        kind,
        group,
        backdrop,
        has_transfer,
    })
}

/// Read and validate one state dictionary's `/SMask` soft-mask entry.
pub(crate) fn extgstate_soft_mask<S: ObjectSource + ?Sized>(
    source: &S,
    dict: &Dictionary,
) -> Result<Option<ExtGStateSoftMask>> {
    let Some(value) = dict.get(b"SMask") else {
        return Ok(None);
    };
    match extgstate_resolve(source, value)? {
        None => Ok(None),
        Some(Object::Name(name)) => {
            if name.as_slice() == b"None" {
                Ok(Some(ExtGStateSoftMask::None))
            } else {
                Err(Error::malformed("an /ExtGState /SMask name must be /None"))
            }
        }
        Some(Object::Dictionary(mask)) => Ok(Some(ExtGStateSoftMask::Dictionary(
            read_soft_mask_dictionary(source, &mask)?,
        ))),
        Some(_) => Err(Error::malformed(
            "an /ExtGState /SMask entry must be /None or a soft-mask dictionary",
        )),
    }
}

impl Document {
    /// Read the `/SMask` soft-mask entry of page `index`'s effective
    /// `/Resources /ExtGState` dictionary (§8.4.5 Table 57, §11.6.5.1
    /// Table 143).
    ///
    /// Returns one entry per named `/ExtGState` resource in dictionary order,
    /// resolving indirect resource dictionaries, state dictionaries and
    /// values. An absent page `/Resources`, absent or null `/ExtGState`, or a
    /// named entry whose value resolves to null yields no state; a `null`
    /// `/SMask` value is reported as absent. A present `/SMask` must be the
    /// name `None` or a soft-mask dictionary whose `/S` is `Alpha` or
    /// `Luminosity`, whose `/G` is a form XObject stream, whose optional
    /// `/BC` is an array of 1, 3 or 4 finite numbers and whose optional `/TR`
    /// is `/Identity`, a function dictionary or a stream. The same entry,
    /// state, name and indirect-chain bounds as
    /// [`page_ext_gstate_print_states`](Self::page_ext_gstate_print_states)
    /// are enforced, and nested soft-mask, form and function dictionaries are
    /// bounded to 4096 entries each.
    pub fn page_ext_gstate_soft_mask_states(
        &self,
        index: usize,
    ) -> Result<Vec<ExtGStateSoftMaskState>> {
        let resources = match self.with_page(index, |page| Ok(page.resources.clone()))? {
            Some(resources) => resources,
            None => return Ok(Vec::new()),
        };
        let Some(extgstate) = resources.get(b"ExtGState") else {
            return Ok(Vec::new());
        };
        let states = match extgstate_resolve(self, extgstate)? {
            None => return Ok(Vec::new()),
            Some(Object::Dictionary(states)) => states,
            Some(_) => {
                return Err(Error::malformed(
                    "/Resources /ExtGState must be a dictionary",
                ));
            }
        };
        if states.entries().len() > MAX_EXTGSTATE_ENTRIES {
            return Err(Error::TooMany {
                what: "/ExtGState entries",
                limit: MAX_EXTGSTATE_ENTRIES,
            });
        }
        let mut result = Vec::with_capacity(states.entries().len());
        for (name, value) in states.iter() {
            if name.is_empty() {
                return Err(Error::malformed(
                    "an /ExtGState resource name must not be empty",
                ));
            }
            let name = caps::bytes(name)?;
            let dict = match extgstate_resolve(self, value)? {
                None => continue,
                Some(Object::Dictionary(dict)) => dict,
                Some(_) => {
                    return Err(Error::malformed("an /ExtGState entry must be a dictionary"));
                }
            };
            check_dictionary_entries(&dict, "an /ExtGState dictionary's entries")?;
            result.push(ExtGStateSoftMaskState {
                name,
                soft_mask: extgstate_soft_mask(self, &dict)?,
            });
        }
        Ok(result)
    }
}
