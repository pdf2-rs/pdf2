//! Structured image and font inventory for a page.
//!
//! [`Document::page_images`] lists the image XObjects in a page's effective
//! `/Resources /XObject` plus the inline images in its content streams, and
//! [`Document::page_image_data`] extracts one of those images' bytes in the
//! same order, decoding generic filters while preserving terminal image codecs.
//! [`Document::page_fonts`] lists the font resources in `/Resources /Font`,
//! including composite-font descendants and embedded program types.
//! [`Document::page_font_program`] decodes one font resource's embedded
//! `/FontFile`/`/FontFile2`/`/FontFile3` program (or its composite descendant's).
//! [`Document::page_inventory`] returns both lists together.
//!
//! The readers are bounded like the rest of the crate: indirect reference
//! chains are followed to at most 16 hops with cycle detection, resource,
//! descendant and filter arrays are capped at 4096 entries, `/DeviceN`
//! colourant arrays at 32 entries, and names are capped at 4096 bytes. Absent
//! resource dictionaries return empty lists;
//! malformed resource dictionaries and over-cap entries are refused with
//! [`Error::Malformed`] and [`Error::TooMany`].

use alloc::string::String;
use alloc::vec::Vec;

use crate::document::Document;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId};

mod fonts;
mod image_data;
mod images;

pub use fonts::{FontDescendant, PageFont};
pub use image_data::ImageData;
pub use images::PageImage;
pub(crate) use images::{color_space_label, filter_names};

const MAX_RESOURCE_ENTRIES: usize = 4096;
const MAX_INDIRECT_DEPTH: usize = 16;

/// The image and font resources used by one page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageInventory {
    /// Image XObjects and inline images in page order: resource images first,
    /// then inline images in content-stream order.
    pub images: Vec<PageImage>,
    /// Font resources in `/Resources /Font` order.
    pub fonts: Vec<PageFont>,
}

impl Document {
    /// Image XObjects and inline images used by a page.
    ///
    /// Image XObjects are read from the page's effective `/Resources /XObject`
    /// in dictionary order, followed by inline images scanned from the decoded
    /// page content streams. Non-image XObjects and non-dictionary entries are
    /// skipped. An absent `/XObject` resource dictionary returns an empty
    /// list; a non-dictionary `/Resources /XObject`, more than 4096 resource
    /// entries, a cyclic or over-deep indirect reference, an over-cap filter
    /// chain, a `/DeviceN` colourant array with more than 32 entries, more than
    /// 4096 inline images, a malformed inline image dictionary and an
    /// out-of-range page index are refused.
    pub fn page_images(&self, index: usize) -> Result<Vec<PageImage>> {
        images::page_images(self, index)
    }

    /// Font resources used by a page.
    ///
    /// Fonts are read from the page's effective `/Resources /Font` in
    /// dictionary order, summarizing each font's subtype, base font, encoding,
    /// embedded program, `/ToUnicode` presence, widths and, for composite
    /// fonts, `/DescendantFonts` entries. An absent `/Font` resource
    /// dictionary returns an empty list; a non-dictionary `/Resources /Font`,
    /// a font entry that is not a dictionary, more than 4096 font or
    /// descendant entries, a cyclic or over-deep indirect reference and an
    /// out-of-range page index are refused.
    pub fn page_fonts(&self, index: usize) -> Result<Vec<PageFont>> {
        fonts::page_fonts(self, index)
    }

    /// Decoded embedded font program bytes for one page font resource.
    ///
    /// `resource_name` is the name in the page's effective `/Resources /Font`
    /// (for example `F1`, without the leading slash). Simple fonts are
    /// followed through `/FontDescriptor` to `/FontFile`, `/FontFile2` or
    /// `/FontFile3`; a composite (`Type0`) font is followed through
    /// `/DescendantFonts` in array order to the first descendant with an
    /// embedded program. The stream is decoded through the document's
    /// decryption and filter pipeline and bounded by
    /// [`Document::decoded_limit`], returning [`Error::Limit`] or a malformed
    /// filter error when decoding fails.
    ///
    /// Returns `None` when the page has no `/Font` resources, the name is
    /// absent or null, or the font and its descendants have no embedded
    /// program. A non-dictionary `/Resources /Font` or entry, more than 4096
    /// resource or descendant entries, a cyclic or over-deep indirect
    /// reference and an out-of-range page index are refused.
    pub fn page_font_program(&self, index: usize, resource_name: &str) -> Result<Option<Vec<u8>>> {
        fonts::page_font_program(self, index, resource_name)
    }

    /// The image and font resources used by one page.
    ///
    /// Reads [`Document::page_images`] and [`Document::page_fonts`] for the
    /// same page in one call, with the same absence and refusal rules.
    pub fn page_inventory(&self, index: usize) -> Result<PageInventory> {
        Ok(PageInventory {
            images: self.page_images(index)?,
            fonts: self.page_fonts(index)?,
        })
    }
}

/// Follow indirect references to their final value, refusing cycles and deep
/// chains instead of looping or recursing without bound.
pub(super) fn resolve(document: &Document, value: &Object) -> Result<Object> {
    let mut current = value.clone();
    let mut seen: Vec<ObjectId> = Vec::new();
    loop {
        let Object::Reference(id) = current else {
            return Ok(current);
        };
        if seen.contains(&id) {
            return Err(Error::malformed("a cyclic indirect reference"));
        }
        if seen.len() >= MAX_INDIRECT_DEPTH {
            return Err(Error::malformed(
                "an indirect reference chain deeper than 16",
            ));
        }
        seen.push(id);
        current = document.get_object(id)?;
    }
}

/// Resolve a `/Resources` sub-dictionary such as `/XObject` or `/Font`.
pub(super) fn resolve_subdict(
    document: &Document,
    resources: Option<&Dictionary>,
    key: &[u8],
    what: &'static str,
) -> Result<Option<Dictionary>> {
    let Some(resources) = resources else {
        return Ok(None);
    };
    let Some(value) = resources.get(key) else {
        return Ok(None);
    };
    match resolve(document, value)? {
        Object::Null => Ok(None),
        Object::Dictionary(dict) => Ok(Some(dict)),
        _ => Err(Error::malformed(what)),
    }
}

/// Refuse a resource or attribute array with an unreasonable number of entries.
pub(super) fn check_entries(count: usize, what: &'static str) -> Result<()> {
    if count > MAX_RESOURCE_ENTRIES {
        return Err(Error::TooMany {
            what,
            limit: MAX_RESOURCE_ENTRIES,
        });
    }
    Ok(())
}

/// PDF names as text; valid UTF-8 passes through, other bytes are replaced.
pub(super) fn name_text(name: &[u8]) -> Result<String> {
    crate::caps::bytes(name)
}

/// A name entry at `key`, resolved, or `None` when absent/null/not a name.
pub(super) fn dict_name(
    document: &Document,
    dict: &Dictionary,
    key: &[u8],
) -> Result<Option<String>> {
    let Some(value) = dict.get(key) else {
        return Ok(None);
    };
    match resolve(document, value)? {
        Object::Name(name) => Ok(Some(name_text(&name)?)),
        _ => Ok(None),
    }
}

/// An integer entry at `key`, resolved, or `None` when absent/not an integer.
pub(super) fn dict_int(document: &Document, dict: &Dictionary, key: &[u8]) -> Result<Option<i64>> {
    let Some(value) = dict.get(key) else {
        return Ok(None);
    };
    Ok(match resolve(document, value)? {
        Object::Integer(value) => Some(value),
        _ => None,
    })
}

/// A boolean entry at `key`, resolved, or `None` when absent/not a boolean.
pub(super) fn dict_bool(
    document: &Document,
    dict: &Dictionary,
    key: &[u8],
) -> Result<Option<bool>> {
    let Some(value) = dict.get(key) else {
        return Ok(None);
    };
    Ok(match resolve(document, value)? {
        Object::Boolean(value) => Some(value),
        _ => None,
    })
}
