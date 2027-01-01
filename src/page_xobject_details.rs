//! Page `/Resources /XObject` Form and PostScript XObject dictionary details
//! (§8.10.2, Tables 95 and 96).
//!
//! [`Document::page_xobject_details`] reads the dictionary entries of every
//! Form and PostScript XObject in a page's effective `/Resources /XObject`
//! dictionary, in dictionary order. Image XObjects, other subtypes and
//! non-stream entries are skipped. The reader is read-only: authoring Form
//! XObject `/Ref` dictionaries lives in
//! [`set_page_form_xobject_reference`](crate::MutableDocument::set_page_form_xobject_reference),
//! and the remaining entries are exposed here for inspection only.
//!
//! Reads are bounded like the other page resource readers: indirect reference
//! chains are followed with cycle detection, resource dictionaries and XObject
//! dictionary entries are capped at 4096, names and text at 4096 bytes, and a
//! Form XObject `/Ref` uses the same `/F`, `/Page` and `/ID` validation as
//! [`Document::page_form_xobject_references`].

use alloc::boxed::Box;
use alloc::string::String;
use alloc::vec::Vec;

use crate::caps;
use crate::date::PdfDate;
use crate::document::Document;
use crate::error::{Error, Result};
use crate::object::{Object, ObjectId};
use crate::page::Rect;
use crate::page_form_xobject_ref::{FormXObjectReference, resolve_value};
use crate::page_group::PageGroup;
use crate::page_inventory::{check_entries, resolve_subdict};

mod parse;

/// One `/Resources /XObject` entry that is a Form or PostScript XObject.
#[derive(Debug, Clone, PartialEq)]
pub enum XObjectDetail {
    /// A Form XObject (`/Subtype /Form`, §8.10.2 Table 95).
    Form(Box<FormXObjectDetail>),
    /// A PostScript XObject (`/Subtype /PS`, §8.10.2 Table 96).
    PostScript(PostScriptXObjectDetail),
}

/// Summary of a Form XObject's `/Resources` dictionary (§8.10.1 Table 95).
///
/// The resource sub-dictionaries are counted rather than copied: each named
/// category field holds the number of entries in that category, zero when the
/// category is absent or null. Unknown category keys count toward `entries`
/// only.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FormXObjectResources {
    /// Total number of entries in the form's `/Resources` dictionary.
    pub entries: usize,
    /// Number of named entries in `/ExtGState`.
    pub ext_gstates: usize,
    /// Number of named entries in `/ColorSpace`.
    pub color_spaces: usize,
    /// Number of named entries in `/Pattern`.
    pub patterns: usize,
    /// Number of named entries in `/Shading`.
    pub shadings: usize,
    /// Number of named entries in `/XObject`.
    pub xobjects: usize,
    /// Number of named entries in `/Font`.
    pub fonts: usize,
    /// Number of named entries in `/Properties`.
    pub properties: usize,
}

/// One Form XObject's dictionary details (§8.10.2 Table 95).
#[derive(Debug, Clone, PartialEq)]
pub struct FormXObjectDetail {
    /// Resource name in the page's `/Resources /XObject`.
    pub name: String,
    /// The XObject stream's indirect object id, when the resource entry is a
    /// reference.
    pub object: Option<ObjectId>,
    /// `/Type` entry name, when present and not null.
    pub object_type: Option<String>,
    /// `/FormType` entry, which must be the integer 1 when present.
    pub form_type: Option<i64>,
    /// `/BBox` rectangle, normalised to `x0 <= x1` and `y0 <= y1`; `None`
    /// when absent or null.
    pub bbox: Option<Rect>,
    /// `/Matrix` entries, or the identity matrix `[1, 0, 0, 1, 0, 0]` when
    /// absent or null.
    pub matrix: [f64; 6],
    /// `/Resources` summary; `None` when absent or null.
    pub resources: Option<FormXObjectResources>,
    /// `/Group` transparency group attributes; `None` when absent or null.
    pub group: Option<PageGroup>,
    /// `/Ref` reference dictionary; `None` when absent or null. Its `name`
    /// and `object` fields mirror the enclosing resource entry.
    pub reference: Option<FormXObjectReference>,
    /// Whether `/Metadata` is present and resolves to a stream.
    pub has_metadata: bool,
    /// Whether `/PieceInfo` is present and resolves to a dictionary.
    pub has_piece_info: bool,
    /// `/LastModified` date, when present.
    pub last_modified: Option<PdfDate>,
    /// `/StructParent` non-negative integer, when present.
    pub struct_parent: Option<i64>,
    /// `/StructParents` non-negative integer, when present.
    pub struct_parents: Option<i64>,
    /// Whether `/OPI` is present and resolves to a dictionary.
    pub has_opi: bool,
    /// `/OC` optional-content reference object id, when present. A direct
    /// value other than null is refused as malformed.
    pub oc: Option<ObjectId>,
    /// `/Name` entry name, when present and not null.
    pub xobject_name: Option<String>,
}

/// One PostScript XObject's dictionary details (§8.10.2 Table 96).
#[derive(Debug, Clone, PartialEq)]
pub struct PostScriptXObjectDetail {
    /// Resource name in the page's `/Resources /XObject`.
    pub name: String,
    /// The XObject stream's indirect object id, when the resource entry is a
    /// reference.
    pub object: Option<ObjectId>,
    /// `/Type` entry name, when present and not null.
    pub object_type: Option<String>,
    /// `/Level1` PostScript Level 1 compatibility flag, when present and not
    /// null.
    pub level1: Option<bool>,
}

impl Document {
    /// Read the dictionary details of page `index`'s Form and PostScript
    /// XObject resources (§8.10.2 Tables 95 and 96).
    ///
    /// Entries are returned in page `/Resources /XObject` dictionary order.
    /// The effective page resources are used, so inherited and indirect
    /// `/Resources` and `/XObject` dictionaries are followed. Entries that are
    /// not resolved streams and entries whose `/Subtype` is neither `/Form`
    /// nor `/PS` (image XObjects included) are skipped; a null value is
    /// skipped.
    ///
    /// Form XObject fields are validated when present: `/Type` and `/Name`
    /// must be names, `/FormType` must be the integer 1, `/BBox` an array of
    /// four finite numbers, `/Matrix` an array of six finite numbers,
    /// `/Resources` a dictionary whose named categories are dictionaries,
    /// `/Group` a transparency group with `/S /Transparency`, `/Ref` a
    /// reference dictionary accepted by
    /// [`Document::page_form_xobject_references`], `/Metadata` a stream,
    /// `/PieceInfo` and `/OPI` dictionaries, `/LastModified` a valid PDF
    /// date, `/StructParent`/`/StructParents` non-negative integers and `/OC`
    /// an indirect reference. A PostScript XObject's `/Level1` must be a
    /// boolean. Absent or null entries yield `None`, a default identity
    /// `/Matrix`, or `false` for the presence flags.
    ///
    /// An absent `/XObject` resource dictionary returns an empty list; a
    /// non-dictionary `/Resources` or `/XObject`, an empty resource name,
    /// more than 4096 resource, category or XObject dictionary entries, an
    /// over-long name, a cyclic or over-deep indirect reference and an
    /// out-of-range page index are refused.
    pub fn page_xobject_details(&self, index: usize) -> Result<Vec<XObjectDetail>> {
        self.with_page(index, |page| {
            let Some(xobjects) = resolve_subdict(
                self,
                page.resources.as_ref(),
                b"XObject",
                "a page /Resources /XObject dictionary",
            )?
            else {
                return Ok(Vec::new());
            };
            check_entries(xobjects.entries().len(), "page /XObject resource entries")?;
            let mut out = Vec::new();
            for (raw_name, value) in xobjects.entries() {
                if raw_name.is_empty() {
                    return Err(Error::malformed(
                        "an XObject resource name must not be empty",
                    ));
                }
                let (object, resolved) = resolve_value(self, value)?;
                let Object::Stream(stream) = resolved else {
                    continue;
                };
                let dict = stream.dict();
                let Some(subtype_value) = dict.get(b"Subtype") else {
                    continue;
                };
                let subtype = match resolve_value(self, subtype_value)?.1 {
                    Object::Name(name) => name,
                    _ => continue,
                };
                let name = caps::bytes(raw_name)?;
                match subtype.as_slice() {
                    b"Form" => out.push(XObjectDetail::Form(Box::new(parse::form(
                        self, name, object, dict,
                    )?))),
                    b"PS" => out.push(XObjectDetail::PostScript(parse::postscript(
                        self, name, object, dict,
                    )?)),
                    _ => {}
                }
            }
            Ok(out)
        })
    }
}
