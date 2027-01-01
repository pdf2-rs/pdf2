//! The decoded-image cache's inline-image tier.
//!
//! An inline image (`8.9.7`) has no object number, so the cache cannot key it
//! the way it keys an XObject. Instead the walker hashes the parsed dictionary
//! and the encoded samples into a 128-bit content digest, and keys the entry by
//! that digest together with the device box the image is decoded to. Two
//! renders of the same image at the same scale produce the same key, and two
//! different images — even at the same page position — do not. The dictionary
//! is part of the digest because the same samples under a different `/Width`,
//! `/BitsPerComponent` or colour space decode differently.
//!
//! The held grid is the exact box the render reads, so a hit paints exactly
//! what a decode did: the tier is a pure decode reuse, not a resolution
//! change. The XObject tier instead holds a look-ahead grid and blends it;
//! inline images are usually smaller and drawn once per page, so an exact hit
//! is the safer trade.
//!
//! The tier is bounded separately from the XObject tier: [`InlineImageCache`]
//! evicts its least recently used entry past its own budget, so a page full of
//! large inline images cannot crowd out the XObjects (or grow without bound).

use crate::image::Image;
use pdf2::{Dictionary, Object, Stream};
use std::collections::BTreeMap;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::rc::Rc;

/// A content key for an inline image: a 128-bit digest of its parsed
/// dictionary and encoded samples, plus the device box it is decoded to.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub(crate) struct InlineImageKey {
    digest: u128,
    /// The device box the image is decoded to, clamped to its native size.
    target: (u32, u32),
}

impl InlineImageKey {
    /// The key of `stream` decoded to `target`, whose dictionary is already
    /// resolved through the current resources.
    pub(crate) fn of(stream: &Stream, target: (u32, u32)) -> Self {
        let mut first = DefaultHasher::new();
        let mut second = DefaultHasher::new();
        // Domain-separate the two halves so they are independent digests.
        0u8.hash(&mut first);
        1u8.hash(&mut second);
        feed_dictionary(&mut first, stream.dict());
        feed_dictionary(&mut second, stream.dict());
        stream.data().hash(&mut first);
        stream.data().hash(&mut second);
        Self {
            digest: (u128::from(first.finish()) << 64) | u128::from(second.finish()),
            target,
        }
    }
}

fn feed_dictionary<H: Hasher>(hasher: &mut H, dict: &Dictionary) {
    for (name, value) in dict.iter() {
        name.hash(hasher);
        feed_object(hasher, value);
    }
}

fn feed_object<H: Hasher>(hasher: &mut H, object: &Object) {
    match object {
        Object::Null => 0u8.hash(hasher),
        Object::Boolean(value) => {
            1u8.hash(hasher);
            value.hash(hasher);
        }
        Object::Integer(value) => {
            2u8.hash(hasher);
            value.hash(hasher);
        }
        Object::Real(value) => {
            3u8.hash(hasher);
            value.to_bits().hash(hasher);
        }
        Object::String(value) => {
            4u8.hash(hasher);
            value.as_bytes().hash(hasher);
        }
        Object::Name(value) => {
            5u8.hash(hasher);
            value.hash(hasher);
        }
        Object::Array(items) => {
            6u8.hash(hasher);
            items.len().hash(hasher);
            for item in items {
                feed_object(hasher, item);
            }
        }
        Object::Dictionary(dict) => {
            7u8.hash(hasher);
            feed_dictionary(hasher, dict);
        }
        Object::Stream(stream) => {
            8u8.hash(hasher);
            feed_dictionary(hasher, stream.dict());
            stream.data().hash(hasher);
        }
        Object::Reference(id) => {
            9u8.hash(hasher);
            id.hash(hasher);
        }
    }
}

struct CachedInlineImage {
    image: Rc<Image>,
    bytes: usize,
    last_used: u64,
}

/// Decoded inline images kept across renders, keyed by content and device box.
pub(crate) struct InlineImageCache {
    entries: BTreeMap<InlineImageKey, CachedInlineImage>,
    /// The bytes the entries hold, so `insert` can evict back inside `budget`.
    bytes: usize,
    /// `new(0)` disables the tier: every lookup misses and nothing is stored.
    budget: usize,
    /// A monotonic counter, not a clock: the least recently used entry is the
    /// one with the smallest tick.
    tick: u64,
    hits: u64,
    misses: u64,
}

impl InlineImageCache {
    /// A tier that may hold `byte_budget` bytes of decoded samples.
    pub(crate) fn new(byte_budget: usize) -> Self {
        Self {
            entries: BTreeMap::new(),
            bytes: 0,
            budget: byte_budget,
            tick: 0,
            hits: 0,
            misses: 0,
        }
    }

    /// The cached image for `key`, marking it as the most recently used.
    pub(crate) fn get(&mut self, key: InlineImageKey) -> Option<Rc<Image>> {
        self.tick += 1;
        let Some(entry) = self.entries.get_mut(&key) else {
            self.misses += 1;
            return None;
        };
        entry.last_used = self.tick;
        self.hits += 1;
        Some(Rc::clone(&entry.image))
    }

    /// Keep `image` for `key`, evicting the least recently used entries to stay
    /// inside the budget.
    pub(crate) fn insert(&mut self, key: InlineImageKey, image: Rc<Image>) {
        if self.budget == 0 {
            return;
        }
        let bytes = image.bytes();
        // An image larger than the whole budget is not worth evicting every
        // other entry for: it would be the only thing held, and the next
        // insert would evict it anyway.
        if bytes > self.budget {
            return;
        }
        self.tick += 1;
        if let Some(previous) = self.entries.insert(
            key,
            CachedInlineImage {
                image,
                bytes,
                last_used: self.tick,
            },
        ) {
            self.bytes -= previous.bytes;
        }
        self.bytes += bytes;
        while self.bytes > self.budget {
            let Some(oldest) = self
                .entries
                .iter()
                .min_by_key(|(_, entry)| entry.last_used)
                .map(|(key, _)| *key)
            else {
                break;
            };
            if let Some(removed) = self.entries.remove(&oldest) {
                self.bytes -= removed.bytes;
            }
        }
    }

    pub(crate) fn hits(&self) -> u64 {
        self.hits
    }

    pub(crate) fn misses(&self) -> u64 {
        self.misses
    }

    pub(crate) fn bytes(&self) -> usize {
        self.bytes
    }
}
