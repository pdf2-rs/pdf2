//! Image XObject `/Alternates` alternate image entries (§8.9.5 Table 89).
//!
//! [`Document::page_image_alternates`] lists each page image's `/Alternates`
//! entries in the same order as [`Document::page_images`]: image XObjects in
//! the page's effective `/Resources /XObject` dictionary, then inline images
//! in content-stream order. [`crate::MutableDocument::set_page_image_alternates`]
//! and [`crate::MutableDocument::clear_page_image_alternates`] author the
//! `/Alternates` array of one image XObject resource.

use alloc::string::String;
use alloc::vec::Vec;

use crate::document::Document;
use crate::error::{Error, Result};
use crate::inline_scan;
use crate::object::{Dictionary, Object, ObjectId};
use crate::page::Page;

use crate::page_inventory::{
    MAX_RESOURCE_ENTRIES, check_entries, dict_name, name_text, resolve, resolve_subdict,
};

/// Most entries one image `/Alternates` array may carry.
pub const MAX_IMAGE_ALTERNATES: usize = MAX_RESOURCE_ENTRIES;

/// Most `/OC` references one alternate image entry may carry.
pub const MAX_IMAGE_ALTERNATE_OC_ENTRIES: usize = MAX_RESOURCE_ENTRIES;

/// One entry in an image XObject's `/Alternates` array (§8.9.5 Table 89).
///
/// Every field except [`direct`](Self::direct) is also the authoring payload
/// for [`crate::MutableDocument::set_page_image_alternates`]; authoring
/// refuses a direct stream and writes `/Image` as an indirect reference.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageAlternate {
    /// `/Image`: indirect object id of the alternate image stream, or `None`
    /// when the entry carries a direct stream.
    ///
    /// Authoring requires `Some(id)` and resolves `id` to an image XObject
    /// stream (`/Subtype /Image`).
    pub image: Option<ObjectId>,
    /// Whether `/Image` is a direct stream in the alternate entry rather than
    /// an indirect reference.
    pub direct: bool,
    /// `/DefaultForPrinting`; absent or null defaults to `false`.
    pub default_for_printing: bool,
    /// `/OC` optional content group or membership references in order;
    /// absent or null yields no references.
    ///
    /// A single `/OC` reference and an `/OC` array of references both read
    /// back as ids; authoring writes a non-empty list as an array.
    pub optional_content: Vec<ObjectId>,
}

/// One page image's `/Alternates` entries, aligned with
/// [`Document::page_images`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageAlternateEntry {
    /// Resource name in `/Resources /XObject`; `None` for an inline image.
    pub name: Option<String>,
    /// The XObject's indirect object id, when the resource entry is a
    /// reference.
    pub object: Option<ObjectId>,
    /// Whether the image is an inline image (`BI`/`ID`/`EI`) scanned from the
    /// page content streams.
    pub inline: bool,
    /// `/Alternates` entries in array order; inline images report none.
    pub alternates: Vec<ImageAlternate>,
}

impl Document {
    /// Read the alternate images of every image used by page `index`
    /// (§8.9.5 Table 89).
    ///
    /// Entries are returned in the same order as [`Document::page_images`]:
    /// image XObjects from the page's effective `/Resources /XObject` in
    /// dictionary order, followed by inline images in content-stream order.
    /// Non-image XObjects and non-dictionary entries are skipped. Inline
    /// images carry no alternate image XObjects and always report an empty
    /// `alternates` list. An image without `/Alternates` (or with a null
    /// value) reports an empty list.
    ///
    /// Each `/Alternates` entry must be a dictionary (or a reference to one)
    /// with an `/Image` entry resolving to an image stream, referenced
    /// indirectly or carried as a direct stream; an optional
    /// `/DefaultForPrinting` must be a boolean (default `false`); an optional
    /// `/OC` must be an indirect reference to an optional content group or
    /// membership dictionary, or an array of such references.
    ///
    /// An absent `/XObject` resource dictionary returns an empty list; a
    /// non-dictionary `/Resources /XObject`, more than 4096 resource entries,
    /// a malformed `/Alternates` array or entry, more than 4096 alternates or
    /// `/OC` references, more than 4096 entries in an alternate dictionary,
    /// a cyclic or over-deep indirect reference, an over-long name, more than
    /// 4096 inline images, a malformed inline image dictionary and an
    /// out-of-range page index are refused.
    pub fn page_image_alternates(&self, index: usize) -> Result<Vec<ImageAlternateEntry>> {
        self.with_page(index, |page| {
            let mut entries = resource_image_alternates(self, page)?;
            let content = self.page_content(page)?;
            for _inline in inline_scan::inline_images(&content)? {
                entries.push(ImageAlternateEntry {
                    name: None,
                    object: None,
                    inline: true,
                    alternates: Vec::new(),
                });
            }
            Ok(entries)
        })
    }
}

/// Image XObjects listed in the page's effective `/Resources /XObject`.
fn resource_image_alternates(document: &Document, page: &Page) -> Result<Vec<ImageAlternateEntry>> {
    let Some(xobjects) = resolve_subdict(
        document,
        page.resources.as_ref(),
        b"XObject",
        "a page /Resources /XObject dictionary",
    )?
    else {
        return Ok(Vec::new());
    };
    check_entries(xobjects.entries().len(), "page /XObject resource entries")?;
    let mut entries = Vec::new();
    for (name, value) in xobjects.entries() {
        let object = value.as_reference();
        let resolved = resolve(document, value)?;
        let (dict, is_image) = match &resolved {
            Object::Stream(stream) => {
                let dict = stream.dict();
                let subtype = dict_name(document, dict, b"Subtype")?;
                (dict, subtype.as_deref() == Some("Image"))
            }
            Object::Dictionary(dict) => {
                let subtype = dict_name(document, dict, b"Subtype")?;
                (dict, subtype.as_deref() == Some("Image"))
            }
            _ => continue,
        };
        if !is_image {
            continue;
        }
        entries.push(ImageAlternateEntry {
            name: Some(name_text(name)?),
            object,
            inline: false,
            alternates: image_alternates(document, dict)?,
        });
    }
    Ok(entries)
}

/// The `/Alternates` array of one image dictionary, validated.
fn image_alternates(document: &Document, dict: &Dictionary) -> Result<Vec<ImageAlternate>> {
    let Some(value) = dict.get(b"Alternates") else {
        return Ok(Vec::new());
    };
    let items = match resolve(document, value)? {
        Object::Null => return Ok(Vec::new()),
        Object::Array(items) => items,
        _ => {
            return Err(Error::malformed(
                "an image /Alternates entry must be an array",
            ));
        }
    };
    if items.len() > MAX_IMAGE_ALTERNATES {
        return Err(Error::TooMany {
            what: "image /Alternates entries",
            limit: MAX_IMAGE_ALTERNATES,
        });
    }
    let mut alternates = Vec::with_capacity(items.len());
    for item in &items {
        alternates.push(read_alternate(document, item)?);
    }
    Ok(alternates)
}

/// One `/Alternates` array entry, validated.
fn read_alternate(document: &Document, value: &Object) -> Result<ImageAlternate> {
    let dict = match resolve(document, value)? {
        Object::Dictionary(dict) => dict,
        _ => {
            return Err(Error::malformed(
                "an image alternate entry must be a dictionary",
            ));
        }
    };
    check_entries(
        dict.entries().len(),
        "an image alternate dictionary's entries",
    )?;
    let (image, direct) = alternate_image(document, &dict)?;
    Ok(ImageAlternate {
        image,
        direct,
        default_for_printing: alternate_default_for_printing(document, &dict)?,
        optional_content: alternate_optional_content(document, &dict)?,
    })
}

/// The required `/Image` entry of an alternate image dictionary.
///
/// Returns the indirect reference when the entry is a reference and `direct`
/// true when the entry is itself a stream.
fn alternate_image(document: &Document, dict: &Dictionary) -> Result<(Option<ObjectId>, bool)> {
    let Some(value) = dict.get(b"Image") else {
        return Err(Error::malformed(
            "an image alternate dictionary must carry an /Image stream",
        ));
    };
    match value {
        Object::Reference(id) => {
            let stream = match resolve(document, value)? {
                Object::Stream(stream) => stream,
                _ => {
                    return Err(Error::malformed(
                        "an image alternate /Image must be an image stream",
                    ));
                }
            };
            validate_alternate_stream(document, stream.dict())?;
            Ok((Some(*id), false))
        }
        Object::Stream(stream) => {
            validate_alternate_stream(document, stream.dict())?;
            Ok((None, true))
        }
        _ => Err(Error::malformed(
            "an image alternate /Image must be a stream or an indirect reference to one",
        )),
    }
}

/// An alternate `/Image` stream must be an image XObject when it states a
/// subtype.
fn validate_alternate_stream(document: &Document, dict: &Dictionary) -> Result<()> {
    if let Some(subtype) = dict_name(document, dict, b"Subtype")?
        && subtype != "Image"
    {
        return Err(Error::malformed(
            "an image alternate /Image stream must have /Subtype /Image",
        ));
    }
    Ok(())
}

/// `/DefaultForPrinting` of an alternate image entry, defaulting to `false`.
fn alternate_default_for_printing(document: &Document, dict: &Dictionary) -> Result<bool> {
    let Some(value) = dict.get(b"DefaultForPrinting") else {
        return Ok(false);
    };
    match resolve(document, value)? {
        Object::Null => Ok(false),
        Object::Boolean(flag) => Ok(flag),
        _ => Err(Error::malformed(
            "an image alternate /DefaultForPrinting must be a boolean",
        )),
    }
}

/// `/OC` of an alternate image entry: one indirect OCG/OCMD reference or an
/// array of them.
fn alternate_optional_content(document: &Document, dict: &Dictionary) -> Result<Vec<ObjectId>> {
    let Some(value) = dict.get(b"OC") else {
        return Ok(Vec::new());
    };
    match resolve(document, value)? {
        Object::Null => Ok(Vec::new()),
        Object::Dictionary(target) => {
            let Some(id) = value.as_reference() else {
                return Err(Error::malformed(
                    "an image alternate /OC must be an indirect reference to an OCG or OCMD dictionary",
                ));
            };
            validate_oc_dictionary(document, &target)?;
            Ok(alloc::vec![id])
        }
        Object::Array(items) => {
            if items.len() > MAX_IMAGE_ALTERNATE_OC_ENTRIES {
                return Err(Error::TooMany {
                    what: "an image alternate /OC array",
                    limit: MAX_IMAGE_ALTERNATE_OC_ENTRIES,
                });
            }
            let mut ids = Vec::with_capacity(items.len());
            for item in &items {
                let Object::Reference(id) = item else {
                    return Err(Error::malformed(
                        "an image alternate /OC entry must be an indirect reference to an OCG or OCMD dictionary",
                    ));
                };
                let target = match resolve(document, item)? {
                    Object::Dictionary(target) => target,
                    _ => {
                        return Err(Error::malformed(
                            "an image alternate /OC must reference an OCG or OCMD dictionary",
                        ));
                    }
                };
                validate_oc_dictionary(document, &target)?;
                ids.push(*id);
            }
            Ok(ids)
        }
        _ => Err(Error::malformed(
            "an image alternate /OC must be an indirect reference to an OCG or OCMD dictionary or an array of them",
        )),
    }
}

/// A referenced optional content dictionary's `/Type`, when present, must be
/// `/OCG` or `/OCMD`.
fn validate_oc_dictionary(document: &Document, dict: &Dictionary) -> Result<()> {
    let Some(kind) = dict.get(b"Type") else {
        return Ok(());
    };
    match resolve(document, kind)? {
        Object::Name(name) if name.as_slice() == b"OCG" || name.as_slice() == b"OCMD" => Ok(()),
        _ => Err(Error::malformed(
            "an image alternate /OC dictionary /Type must be OCG or OCMD",
        )),
    }
}
