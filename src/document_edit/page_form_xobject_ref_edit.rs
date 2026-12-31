//! Page `/Resources /XObject` Form XObject reference dictionary authoring
//! (§8.10.4, Table 97).

use crate::document::ObjectSource;
use crate::document_edit::authoring_text::name_bytes;
use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId, Stream};
use crate::page_form_xobject_ref::{
    FormXObjectReference, MAX_FORM_XOBJECT_ENTRIES, parse_reference_fields, reference_dictionary,
    resolve_value,
};

/// Validate an existing `/Ref` entry before the stream changes.
fn validate_existing_reference<S: ObjectSource + ?Sized>(
    source: &S,
    dict: &Dictionary,
) -> Result<()> {
    let Some(value) = dict.get(b"Ref") else {
        return Ok(());
    };
    match resolve_value(source, value)?.1 {
        Object::Null => Ok(()),
        Object::Dictionary(dict) => {
            if dict.entries().len() > MAX_FORM_XOBJECT_ENTRIES {
                return Err(Error::TooMany {
                    what: "a Form XObject reference dictionary's entries",
                    limit: MAX_FORM_XOBJECT_ENTRIES,
                });
            }
            parse_reference_fields(source, &dict)?;
            Ok(())
        }
        _ => Err(Error::malformed(
            "a Form XObject /Ref must be a reference dictionary",
        )),
    }
}

/// Resolve page `/Resources /XObject` entry `name` to its indirect Form
/// XObject stream, refusing malformed resource maps and non-Form entries.
/// Returns `Ok(None)` when the page has no such resource.
fn form_xobject_stream<S: ObjectSource + ?Sized>(
    source: &S,
    resources: Option<&Dictionary>,
    name: &[u8],
) -> Result<Option<(ObjectId, Stream)>> {
    let Some(resources) = resources else {
        return Ok(None);
    };
    let Some(value) = resources.get(b"XObject") else {
        return Ok(None);
    };
    let xobjects = match resolve_value(source, value)?.1 {
        Object::Null => return Ok(None),
        Object::Dictionary(dict) => dict,
        _ => {
            return Err(Error::malformed("a page /Resources /XObject dictionary"));
        }
    };
    if xobjects.entries().len() > MAX_FORM_XOBJECT_ENTRIES {
        return Err(Error::TooMany {
            what: "page /XObject resource entries",
            limit: MAX_FORM_XOBJECT_ENTRIES,
        });
    }
    let Some(entry) = xobjects.get(name) else {
        return Ok(None);
    };
    let (id, resolved) = resolve_value(source, entry)?;
    let Object::Stream(stream) = resolved else {
        return match resolved {
            Object::Null => Ok(None),
            _ => Err(Error::malformed(
                "a page /XObject entry must be a Form XObject stream",
            )),
        };
    };
    let Some(id) = id else {
        return Err(Error::malformed(
            "a Form XObject must be an indirect stream to edit it",
        ));
    };
    let dict = stream.dict();
    if dict.entries().len() > MAX_FORM_XOBJECT_ENTRIES {
        return Err(Error::TooMany {
            what: "a Form XObject dictionary's entries",
            limit: MAX_FORM_XOBJECT_ENTRIES,
        });
    }
    let Some(subtype) = dict.get(b"Subtype") else {
        return Err(Error::malformed("the named XObject is not a Form XObject"));
    };
    match resolve_value(source, subtype)?.1 {
        Object::Name(kind) if kind.as_slice() == b"Form" => {}
        _ => {
            return Err(Error::malformed("the named XObject is not a Form XObject"));
        }
    }
    Ok(Some((id, stream)))
}

impl MutableDocument {
    fn write_page_form_xobject_reference(
        &mut self,
        index: usize,
        resource_name: &str,
        reference: Option<&FormXObjectReference>,
    ) -> Result<()> {
        let key = name_bytes(
            resource_name,
            "a Form XObject resource name must not be empty",
        )?;
        let dict = match reference {
            Some(reference) => Some(reference_dictionary(reference)?),
            None => None,
        };
        let page = self.page(index)?;
        let Some((stream_id, mut stream)) =
            form_xobject_stream(self, page.resources.as_ref(), &key)?
        else {
            return if reference.is_some() {
                Err(Error::malformed(
                    "the page has no Form XObject resource with that name",
                ))
            } else {
                Ok(())
            };
        };
        validate_existing_reference(self, stream.dict())?;
        match dict {
            Some(dict) => {
                stream.dict_mut().insert("Ref", Object::Dictionary(dict));
            }
            None => {
                if stream.dict_mut().remove(b"Ref").is_none() {
                    return Ok(());
                }
            }
        }
        self.set_object(stream_id, Object::Stream(stream));
        Ok(())
    }

    /// Set or clear the `/Ref` reference dictionary of the named Form XObject
    /// on page `index` (§8.10.4, Table 97).
    ///
    /// `resource_name` is the page `/Resources /XObject` key and must be
    /// non-empty and at most 4096 bytes. `Some(reference)` replaces the Form
    /// XObject stream's `/Ref` with a dictionary carrying its `file` as `/F`,
    /// its `page` as `/Page` and its `id`, when present, as `/ID`; `None`
    /// removes `/Ref`. Every other key of the stream dictionary, the stream
    /// payload, the page's `/Resources` and `/XObject` dictionaries (direct or
    /// indirect, including page-local resources) are preserved.
    ///
    /// The Form XObject resource may be reached through an indirect stream
    /// reference or indirect `/XObject` map. An empty or over-4096-byte file
    /// specification, a negative page, an `/ID` string over 64 KiB, a
    /// malformed existing `/Ref`, the named resource being an Image or other
    /// non-Form XObject, an absent resource for a set, a direct stream, a
    /// cyclic or over-deep reference chain, an out-of-range page index and
    /// oversized resource or stream dictionaries are refused before the
    /// overlay changes. Clearing an absent page resource or a Form XObject
    /// without `/Ref` is a no-op.
    pub fn set_page_form_xobject_reference(
        &mut self,
        index: usize,
        resource_name: &str,
        reference: Option<&FormXObjectReference>,
    ) -> Result<()> {
        self.write_page_form_xobject_reference(index, resource_name, reference)
    }

    /// Clear the `/Ref` reference dictionary of the named Form XObject on
    /// page `index` (§8.10.4, Table 97).
    ///
    /// The resource name, existing dictionary shapes and bounds follow
    /// [`set_page_form_xobject_reference`](Self::set_page_form_xobject_reference).
    /// An absent page resource or Form XObject without `/Ref` is a no-op;
    /// every other stream dictionary key, the stream payload and the page
    /// resources are preserved.
    pub fn clear_page_form_xobject_reference(
        &mut self,
        index: usize,
        resource_name: &str,
    ) -> Result<()> {
        self.write_page_form_xobject_reference(index, resource_name, None)
    }
}
