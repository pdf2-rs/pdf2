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

/// A fresh all-visible mask where the thread-local cache is not built.
#[cfg(target_arch = "wasm32")]
pub(crate) fn full(width: u32, height: u32) -> Rc<Vec<u8>> {
    Rc::new(vec![255; (width as usize) * (height as usize)])
}
