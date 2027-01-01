//! Image `/Intent` rendering intent (§8.9.5 Table 87).
//!
//! [`Document::page_image_intents`] lists the `/Intent` of each image a page
//! uses, in the same order as [`Document::page_images`]: image XObjects in the
//! page's effective `/Resources /XObject` dictionary, then inline images in
//! content-stream order. [`crate::MutableDocument::set_page_image_intent`] and
//! [`crate::MutableDocument::clear_page_image_intent`] author the entry on one
//! image XObject resource.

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

/// Longest `/Resources /XObject` dictionary an image intent reader or author
/// accepts.
pub(crate) const MAX_IMAGE_XOBJECT_ENTRIES: usize = MAX_RESOURCE_ENTRIES;

/// One image's `/Intent` rendering intent (§8.9.5 Table 87).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageIntentDetail {
    /// Resource name in `/Resources /XObject`; `None` for an inline image.
    pub name: Option<String>,
    /// The XObject's indirect object id, when the resource entry is a
    /// reference.
    pub object: Option<ObjectId>,
    /// Whether the image is an inline image (`BI`/`ID`/`EI`) scanned from the
    /// page content streams.
    pub inline: bool,
    /// `/Intent` rendering-intent name, absent when the entry is missing or
    /// null.
    pub intent: Option<String>,
}

impl Document {
    /// Read the `/Intent` rendering intent of every image used by page
    /// `index` (§8.9.5 Table 87).
    ///
    /// Entries are returned in the same order as [`Document::page_images`]:
    /// image XObjects from the page's effective `/Resources /XObject` in
    /// dictionary order, followed by inline images in content-stream order.
    /// Non-image XObjects and non-dictionary entries are skipped. A missing or
    /// null `/Intent` is reported as `None`; a present `/Intent` must be the
    /// name `RelativeColorimetric`, `AbsoluteColorimetric`, `Saturation` or
    /// `Perceptual` and any other value is refused.
    ///
    /// An absent `/XObject` resource dictionary returns an empty list (except
    /// for inline images); a non-dictionary `/Resources /XObject`, more than
    /// 4096 resource entries, a cyclic or over-deep indirect reference, an
    /// over-long name, more than 4096 inline images, a malformed inline image
    /// dictionary and an out-of-range page index are refused.
    pub fn page_image_intents(&self, index: usize) -> Result<Vec<ImageIntentDetail>> {
        self.with_page(index, |page| {
            let mut intents = resource_image_intents(self, page)?;
            let content = self.page_content(page)?;
            for inline in inline_scan::inline_images(&content)? {
                intents.push(ImageIntentDetail {
                    name: None,
                    object: None,
                    inline: true,
                    intent: image_intent(self, &inline.dict)?,
                });
            }
            Ok(intents)
        })
    }
}

/// Image XObjects listed in the page's effective `/Resources /XObject`.
fn resource_image_intents(document: &Document, page: &Page) -> Result<Vec<ImageIntentDetail>> {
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
        entries.push(ImageIntentDetail {
            name: Some(name_text(name)?),
            object,
            inline: false,
            intent: image_intent(document, dict)?,
        });
    }
    Ok(entries)
}

/// The `/Intent` entry of one image dictionary, validated.
pub(crate) fn image_intent(document: &Document, dict: &Dictionary) -> Result<Option<String>> {
    let Some(value) = dict.get(b"Intent") else {
        return Ok(None);
    };
    match resolve(document, value)? {
        Object::Null => Ok(None),
        Object::Name(name) => {
            let intent = name_text(&name)?;
            validate_image_intent(&intent)?;
            Ok(Some(intent))
        }
        _ => Err(Error::malformed(
            "an image /Intent entry must be a rendering-intent name",
        )),
    }
}

/// Validate an image `/Intent` name against the four standard rendering
/// intents (§8.6.5.8).
pub(crate) fn validate_image_intent(intent: &str) -> Result<()> {
    if matches!(
        intent,
        "RelativeColorimetric" | "AbsoluteColorimetric" | "Saturation" | "Perceptual"
    ) {
        Ok(())
    } else {
        Err(Error::malformed(
            "an image /Intent rendering intent must be RelativeColorimetric, AbsoluteColorimetric, Saturation or Perceptual",
        ))
    }
}
