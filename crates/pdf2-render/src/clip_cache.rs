//! Shared all-visible clip masks, reused across page renders of one size.

use std::rc::Rc;

/// A cached mask size, its coverage bytes, and the shared buffer.
#[cfg(not(target_arch = "wasm32"))]
type Cached = Option<(u32, u32, Rc<Vec<u8>>)>;

#[cfg(not(target_arch = "wasm32"))]
thread_local! {
    static FULL: std::cell::RefCell<Cached> = const { std::cell::RefCell::new(None) };
}

/// A shared mask of `255` coverage bytes for a `width × height` canvas.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn full(width: u32, height: u32) -> Rc<Vec<u8>> {
    FULL.with(|cell| {
        let mut cached = cell.borrow_mut();
        if let Some((w, h, coverage)) = cached.as_ref()
            && (*w, *h) == (width, height)
        {
            return Rc::clone(coverage);
        }
        let created = Rc::new(vec![255; (width as usize) * (height as usize)]);
        *cached = Some((width, height, Rc::clone(&created)));
        created
    })
}

/// On wasm the thread-local mask cache keeps several page shapes within a
/// small byte budget, so every repeated render of a page size reuses its
/// full mask instead of allocating and filling it again.
#[cfg(target_arch = "wasm32")]
const MAX_CACHED_BYTES: usize = 8 << 20;

#[cfg(target_arch = "wasm32")]
type CachedEntry = (u32, u32, Rc<Vec<u8>>);

#[cfg(target_arch = "wasm32")]
thread_local! {
    static FULL: std::cell::RefCell<Vec<CachedEntry>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

#[cfg(target_arch = "wasm32")]
pub(crate) fn full(width: u32, height: u32) -> Rc<Vec<u8>> {
    let len = (width as usize) * (height as usize);
    FULL.with(|cell| {
        let mut cached = cell.borrow_mut();
        if let Some(index) = cached
            .iter()
            .position(|(w, h, _)| (*w, *h) == (width, height))
        {
            let entry = cached.swap_remove(index);
            let coverage = Rc::clone(&entry.2);
            cached.push(entry);
            return coverage;
        }
        if len > MAX_CACHED_BYTES {
            return Rc::new(vec![255; len]);
        }
        let mut used: usize = cached.iter().map(|(_, _, bytes)| bytes.len()).sum();
        while used + len > MAX_CACHED_BYTES {
            let Some(removed) = cached.first().map(|(_, _, bytes)| bytes.len()) else {
                break;
            };
            cached.remove(0);
            used -= removed;
        }
        let created = Rc::new(vec![255; len]);
        cached.push((width, height, Rc::clone(&created)));
        created
    })
}
