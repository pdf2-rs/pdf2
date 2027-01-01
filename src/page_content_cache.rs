//! Decoded page-content cache for repeated reads of the same page.
//!
//! A page's content stream is decoded by every render, text extraction and
//! search, and a filtered stream costs an inflate on every call. The cache
//! keeps small decoded page contents on the document, keyed by the page's
//! `/Contents` stream ids, until the decoded-byte ceiling changes or the
//! byte budget evicts the oldest entry. Unfiltered single-stream pages are not
//! cached: reading one borrows the payload already in the object cache, and the
//! generated stress documents in the benchmark would only pay for cache
//! bookkeeping.

use crate::document::Document;
use crate::error::{Error, Result};
use crate::object::{Object, ObjectId};
use crate::page::Page;
use alloc::collections::{BTreeMap, VecDeque};
use alloc::vec::Vec;

/// Largest decoded page content kept in the cache.
pub(crate) const MAX_CACHED_ENTRY: usize = 64 * 1024;
/// Total decoded bytes held across cached pages.
const MAX_CACHED_BYTES: usize = 4 * 1024 * 1024;

/// Decoded page contents held by one document, keyed by `/Contents` ids.
#[derive(Debug, Default)]
pub(crate) struct PageContentCache {
    entries: BTreeMap<Vec<ObjectId>, Vec<u8>>,
    order: VecDeque<Vec<ObjectId>>,
    bytes: usize,
}

impl PageContentCache {
    /// Drop every cached page content.
    pub(crate) fn clear(&mut self) {
        self.entries.clear();
        self.order.clear();
        self.bytes = 0;
    }

    /// The cached content for `ids`, when present.
    fn get(&self, ids: &[ObjectId]) -> Option<&[u8]> {
        self.entries.get(ids).map(Vec::as_slice)
    }

    /// Store `data` for `ids`, evicting the oldest entries past the budget.
    fn insert(&mut self, ids: &[ObjectId], data: Vec<u8>) {
        if data.len() > MAX_CACHED_ENTRY {
            return;
        }
        let key = ids.to_vec();
        if let Some(old) = self.entries.remove(&key) {
            self.bytes = self.bytes.saturating_sub(old.len());
            self.order.retain(|entry| entry != &key);
        }
        while self.bytes.saturating_add(data.len()) > MAX_CACHED_BYTES {
            let Some(old) = self.order.pop_front() else {
                break;
            };
            if let Some(value) = self.entries.remove(&old) {
                self.bytes = self.bytes.saturating_sub(value.len());
            }
        }
        self.bytes += data.len();
        self.order.push_back(key.clone());
        self.entries.insert(key, data);
    }
}

impl Document {
    /// Whether this page's content is worth caching.
    ///
    /// An unfiltered, unencrypted single stream is an in-memory copy already;
    /// caching it would add a second copy and cache bookkeeping to every
    /// `page_content` call. Filtered, encrypted or multi-stream pages pay an
    /// inflate or merge per call and are the ones repeated renders share.
    pub(crate) fn page_content_cacheable(&self, page: &Page) -> bool {
        if page.contents.is_empty() {
            return false;
        }
        if self.is_encrypted() || page.contents.len() > 1 {
            return true;
        }
        let id = page.contents[0];
        self.with_object(id, |object| {
            Ok(match object {
                Object::Stream(stream) => {
                    let dict = stream.dict();
                    dict.get(b"Filter").is_some() || dict.get(b"DecodeParms").is_some()
                }
                _ => true,
            })
        })
        .unwrap_or(false)
    }

    /// The cached decoded content of `page`, cloned for a public caller.
    pub(crate) fn cached_page_content(&self, page: &Page) -> Option<Vec<u8>> {
        self.content_cache
            .borrow()
            .get(&page.contents)
            .map(<[u8]>::to_vec)
    }

    /// Cache `content` for `page` when it fits the entry ceiling.
    pub(crate) fn store_page_content(&self, page: &Page, content: &[u8]) {
        if content.len() <= MAX_CACHED_ENTRY {
            self.content_cache
                .borrow_mut()
                .insert(&page.contents, content.to_vec());
        }
    }

    /// Run `f` on the decoded content of a page, borrowing it from the cache.
    ///
    /// This is the zero-copy counterpart of [`Document::page_content`]: the
    /// slice passed to `f` is only valid for the call. Cacheable pages populate
    /// and share the same decoded-content cache as `page_content`, so repeated
    /// renders and reads decode a filtered stream once; unfiltered single-stream
    /// pages are decoded on every call, as `page_content` does. Decoding errors
    /// and the decoded-byte limit are reported exactly as `page_content`
    /// reports them.
    pub fn with_page_content<R>(
        &self,
        page: &Page,
        f: impl FnOnce(&[u8]) -> Result<R>,
    ) -> Result<R> {
        if page.contents.is_empty() {
            return f(&[]);
        }
        {
            let cache = self.content_cache.borrow();
            if let Some(data) = cache.get(&page.contents) {
                return f(data);
            }
        }
        // A single unfiltered, unencrypted stream is already in memory in the
        // object cache: borrow its payload instead of copying it. The `Arc`
        // keeps the object alive for the call, and the cache borrow is released
        // first so `f` may fetch other objects (fonts, resources).
        if page.contents.len() == 1 && !self.is_encrypted() {
            let object = self.get_object_shared(page.contents[0])?;
            if let Object::Stream(stream) = &*object
                && stream.dict().get(b"Filter").is_none()
                && stream.dict().get(b"DecodeParms").is_none()
            {
                let data = stream.data();
                let limit = self.decoded_limit();
                if data.len() > limit {
                    return Err(Error::Limit {
                        what: "the unfiltered stream",
                        limit,
                    });
                }
                return f(data);
            }
        }
        if !self.page_content_cacheable(page) {
            let content = self.decode_page_content(page)?;
            return f(&content);
        }
        let content = self.decode_page_content(page)?;
        if content.len() > MAX_CACHED_ENTRY {
            return f(&content);
        }
        self.content_cache
            .borrow_mut()
            .insert(&page.contents, content);
        let cache = self.content_cache.borrow();
        let data = cache.get(&page.contents).expect("just inserted");
        f(data)
    }
}

#[cfg(test)]
mod tests {
    use super::{MAX_CACHED_BYTES, MAX_CACHED_ENTRY, PageContentCache};
    use crate::document::Document;
    use crate::error::Error;
    use crate::object::ObjectId;
    use alloc::vec;
    use alloc::vec::Vec;

    fn filtered_page(content: &[u8]) -> Vec<u8> {
        let compressed = miniz_oxide::deflate::compress_to_vec_zlib(content, 6);
        let mut out = b"%PDF-1.7\n".to_vec();
        let mut offsets = Vec::new();
        let mut object = |number: u32, body: &[u8], out: &mut Vec<u8>| {
            offsets.push((number, out.len()));
            out.extend_from_slice(format!("{number} 0 obj\n").as_bytes());
            out.extend_from_slice(body);
            out.extend_from_slice(b"\nendobj\n");
        };
        object(1, b"<< /Type /Catalog /Pages 2 0 R >>", &mut out);
        object(2, b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>", &mut out);
        object(
            3,
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 4 0 R >>",
            &mut out,
        );
        let mut body = format!(
            "<< /Length {} /Filter /FlateDecode >>\nstream\n",
            compressed.len()
        )
        .into_bytes();
        body.extend_from_slice(&compressed);
        body.extend_from_slice(b"\nendstream");
        object(4, &body, &mut out);
        let xref_at = out.len();
        out.extend_from_slice(b"xref\n0 5\n0000000000 65535 f \n");
        for (_, offset) in &offsets {
            out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
        }
        out.extend_from_slice(
            format!("trailer\n<< /Size 5 /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n").as_bytes(),
        );
        out
    }

    #[test]
    fn cached_page_content_matches_and_clears_with_the_limit() {
        let content = b"q 1 0 0 1 0 0 cm Q";
        let document = Document::open(filtered_page(content)).expect("opens");
        let page = document.page(0).expect("page");
        assert_eq!(document.page_content(&page).expect("first"), content);
        assert_eq!(document.page_content(&page).expect("cached"), content);
        assert_eq!(
            document
                .with_page_content(&page, |bytes| Ok(bytes.to_vec()))
                .expect("shared"),
            content
        );
        // Lowering the decoded-byte ceiling clears the cache, so a content
        // that fitted before is refused by the new ceiling rather than served
        // from stale cache.
        document.set_decoded_limit(content.len() - 1);
        assert!(matches!(
            document.page_content(&page),
            Err(Error::Limit { .. })
        ));
    }

    #[test]
    fn with_page_content_borrows_the_same_cached_bytes() {
        let content = b"q 1 0 0 1 0 0 cm Q";
        let document = Document::open(filtered_page(content)).expect("opens");
        let page = document.page(0).expect("page");
        let first = document
            .with_page_content(&page, |bytes| Ok(bytes.as_ptr()))
            .expect("first");
        let second = document
            .with_page_content(&page, |bytes| Ok(bytes.as_ptr()))
            .expect("cached");
        assert_eq!(first, second, "the cache borrows the same buffer");
        assert_eq!(document.page_content(&page).expect("public"), content);
        let third = document
            .with_page_content(&page, |bytes| Ok(bytes.as_ptr()))
            .expect("still cached");
        assert_eq!(first, third, "a public clone leaves the cache intact");
    }

    #[test]
    fn cache_evicts_oldest_entries_past_the_budget() {
        let mut cache = PageContentCache::default();
        let fit = MAX_CACHED_BYTES / MAX_CACHED_ENTRY;
        for number in 0..fit {
            cache.insert(
                &[ObjectId::new(number as u32, 0)],
                vec![0; MAX_CACHED_ENTRY],
            );
        }
        let first = [ObjectId::new(0, 0)];
        let second = [ObjectId::new(1, 0)];
        assert!(cache.get(&first).is_some());
        cache.insert(&[ObjectId::new(999, 0)], vec![1; 4096]);
        assert!(cache.get(&first).is_none(), "the oldest entry is evicted");
        assert!(cache.get(&second).is_some(), "newer entries stay");
        cache.clear();
        assert!(cache.get(&second).is_none());
    }

    #[test]
    fn duplicate_insert_moves_entry_to_newest_and_updates_bytes() {
        let mut cache = PageContentCache::default();
        let a = [ObjectId::new(0, 0)];
        let b = [ObjectId::new(1, 0)];
        cache.insert(&a, vec![0; MAX_CACHED_ENTRY]);
        cache.insert(&b, vec![0; MAX_CACHED_ENTRY]);
        let bytes_before = cache.bytes;
        cache.insert(&a, vec![1; MAX_CACHED_ENTRY / 2]);
        assert_eq!(cache.bytes, bytes_before - MAX_CACHED_ENTRY / 2);
        assert_eq!(cache.order.len(), 2);
        assert_eq!(cache.order.front(), Some(&b.to_vec()));
        assert_eq!(cache.order.back(), Some(&a.to_vec()));
        assert_eq!(cache.get(&a), Some(&vec![1; MAX_CACHED_ENTRY / 2][..]));
    }

    #[test]
    fn new_insert_keeps_existing_order() {
        let mut cache = PageContentCache::default();
        let a = [ObjectId::new(0, 0)];
        let b = [ObjectId::new(1, 0)];
        cache.insert(&a, vec![0; MAX_CACHED_ENTRY]);
        cache.insert(&b, vec![0; MAX_CACHED_ENTRY]);
        assert_eq!(cache.order.len(), 2);
        assert_eq!(cache.order.front(), Some(&a.to_vec()));
        assert_eq!(cache.order.back(), Some(&b.to_vec()));
        assert_eq!(cache.bytes, 2 * MAX_CACHED_ENTRY);
    }
}
