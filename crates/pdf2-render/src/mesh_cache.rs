//! Decoded mesh-shading geometry kept across renders.
//!
//! A mesh shading (`8.7.4.5.5`–`8.7.4.5.8`) is a bit stream of coordinates and
//! colours that [`crate::mesh::decode`] expands into up to
//! [`crate::mesh::MAX_TRIANGLES`] triangles, each vertex carrying its own colour
//! vector. Decoding is the expensive part of painting one: a viewer that
//! re-renders a page on every zoom or scroll would otherwise re-read the same
//! bits and rebuild the same triangles every time.
//!
//! The cache is keyed by the shading stream's object id and the colour-component
//! count its `/ColorSpace` resolved to. The component count is part of the key
//! because the same object read under a different default colour space carries a
//! different number of components per vertex, which changes the geometry. A
//! decode that fails is never stored: the next render tries again and reports
//! the same error.
//!
//! This is the mesh half of [`crate::ImageCache`], which owns it and shares its
//! lifetime; a caller that renders repeatedly hands one cache to each render
//! (see [`crate::render_page_number_cached`]).

use std::collections::BTreeMap;
use std::rc::Rc;

use pdf2::{Dictionary, Document, ObjectId};

use crate::Result;
use crate::image::SharedImageCache;
use crate::mesh::Mesh;

/// The memory the mesh half of an [`ImageCache`](crate::ImageCache) may hold.
///
/// A decoded mesh is a triangle soup: [`crate::mesh::MAX_TRIANGLES`] triangles
/// of three vertices each, every vertex a position and a colour vector. The cap
/// is well under the image budget because a page rarely has more than a
/// handful of mesh shadings, and one large mesh is already megabytes.
pub const MESH_CACHE_BUDGET_BYTES: usize = 16 << 20;

/// Decoded mesh-shading geometry, keyed by object id and component count.
pub(crate) struct MeshCache {
    entries: BTreeMap<(ObjectId, usize), CachedMesh>,
    /// The bytes the entries hold, so `insert` can evict back inside `budget`.
    bytes: usize,
    /// `new(0)` disables the cache: every lookup misses and nothing is stored.
    budget: usize,
    /// A monotonic counter, not a clock: the least recently used entry is the
    /// one with the smallest tick.
    tick: u64,
    hits: u64,
    misses: u64,
}

struct CachedMesh {
    mesh: Rc<Mesh>,
    bytes: usize,
    last_used: u64,
}

impl MeshCache {
    /// A cache that may hold `byte_budget` bytes of decoded geometry.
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

    /// The decoded mesh for `id` and `components`, marking it as the most
    /// recently used.
    pub(crate) fn get(&mut self, id: ObjectId, components: usize) -> Option<Rc<Mesh>> {
        self.tick += 1;
        let tick = self.tick;
        let Some(entry) = self.entries.get_mut(&(id, components)) else {
            self.misses += 1;
            return None;
        };
        entry.last_used = tick;
        self.hits += 1;
        Some(Rc::clone(&entry.mesh))
    }

    /// Keep `mesh` for `id` and `components`, evicting the least recently used
    /// meshes to stay inside the budget.
    pub(crate) fn insert(&mut self, id: ObjectId, components: usize, mesh: Rc<Mesh>) {
        if self.budget == 0 {
            return;
        }
        let bytes = mesh.bytes();
        // A mesh larger than the whole budget would be the only thing held, and
        // the next insert would evict it anyway.
        if bytes > self.budget {
            return;
        }
        self.tick += 1;
        if let Some(previous) = self.entries.insert(
            (id, components),
            CachedMesh {
                mesh,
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

    /// How many lookups found their decoded geometry.
    pub(crate) fn hits(&self) -> u64 {
        self.hits
    }

    /// How many lookups had to decode the bit stream again.
    pub(crate) fn misses(&self) -> u64 {
        self.misses
    }

    /// The bytes the held meshes occupy.
    #[cfg(test)]
    pub(crate) fn bytes(&self) -> usize {
        self.bytes
    }
}

/// Decode a mesh stream, reusing the cache's geometry when it holds one.
///
/// Only a successful decode is stored, so a malformed stream is reported again
/// on every render rather than cached as an error.
pub(crate) fn decode_mesh(
    document: &Document,
    dict: &Dictionary,
    data: &[u8],
    components: usize,
    cache: Option<&SharedImageCache>,
    object_id: Option<ObjectId>,
) -> Result<Rc<Mesh>> {
    if let (Some(cache), Some(id)) = (cache, object_id)
        && let Some(mesh) = cache.borrow_mut().meshes.get(id, components)
    {
        return Ok(mesh);
    }
    let mesh = Rc::new(crate::mesh::decode(document, dict, data, components)?);
    if let (Some(cache), Some(id)) = (cache, object_id) {
        cache
            .borrow_mut()
            .meshes
            .insert(id, components, Rc::clone(&mesh));
    }
    Ok(mesh)
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use pdf2::ObjectId;

    use super::MeshCache;
    use crate::mesh::Mesh;

    /// A mesh of `triangles` triangles, each vertex carrying `components`
    /// colour components, for budget tests.
    fn mesh(triangles: usize, components: usize) -> Rc<Mesh> {
        Rc::new(Mesh::for_test(triangles, components))
    }

    #[test]
    fn a_disabled_cache_stores_nothing() {
        let mut cache = MeshCache::new(0);
        let id = ObjectId::new(1, 0);
        assert!(cache.get(id, 3).is_none());
        cache.insert(id, 3, mesh(1, 3));
        assert_eq!((cache.hits(), cache.misses(), cache.bytes()), (0, 1, 0));
    }

    #[test]
    fn a_hit_is_counted_and_reuses_the_geometry() {
        let mut cache = MeshCache::new(1 << 20);
        let id = ObjectId::new(7, 0);
        let first = mesh(2, 3);
        cache.insert(id, 3, Rc::clone(&first));
        let hit = cache.get(id, 3).expect("stored");
        assert!(Rc::ptr_eq(&first, &hit));
        assert_eq!((cache.hits(), cache.misses()), (1, 0));
        // The component count is part of the key: the same object read with a
        // different colour space is a different geometry.
        assert!(cache.get(id, 4).is_none());
        assert_eq!((cache.hits(), cache.misses()), (1, 1));
    }

    #[test]
    fn the_least_recently_used_mesh_is_evicted_first() {
        // Two one-triangle meshes fit; the third evicts the least recently
        // used one.
        let mut cache = MeshCache::new(500);
        cache.insert(ObjectId::new(1, 0), 3, mesh(1, 3));
        cache.insert(ObjectId::new(2, 0), 3, mesh(1, 3));
        // Touch the first so the second is the least recently used.
        assert!(cache.get(ObjectId::new(1, 0), 3).is_some());
        cache.insert(ObjectId::new(3, 0), 3, mesh(1, 3));
        assert!(
            cache.get(ObjectId::new(2, 0), 3).is_none(),
            "the LRU entry went"
        );
        assert!(cache.get(ObjectId::new(1, 0), 3).is_some());
        assert!(cache.get(ObjectId::new(3, 0), 3).is_some());
    }
}
