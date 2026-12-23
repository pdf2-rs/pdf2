//! Recycled fill scratch buffers for glyph and polygon rasterisation.

use super::FillScratch;
use std::cell::RefCell;

thread_local! {
    /// Reusable fill scratch: a multi-page render otherwise allocates every
    /// per-row bucket and scratch vector on the first glyph of each page.
    /// `ManuallyDrop` keeps the TLS destructor from re-entering `Drop`.
    static SCRATCH: RefCell<Vec<std::mem::ManuallyDrop<FillScratch>>> =
        const { RefCell::new(Vec::new()) };
}
const MAX_SCRATCH: usize = 4;
impl FillScratch {
    fn empty() -> Self {
        Self {
            edges: Vec::new(),
            row_bounds: None,
            active: Vec::new(),
            row_crossings: std::array::from_fn(|_| Vec::new()),
            sub_spans: std::array::from_fn(|_| Vec::new()),
            coverage: Vec::new(),
            normal_lut: None,
        }
    }
}
impl Default for FillScratch {
    fn default() -> Self {
        SCRATCH
            .try_with(|pool| {
                pool.borrow_mut()
                    .pop()
                    .map(std::mem::ManuallyDrop::into_inner)
            })
            .ok()
            .flatten()
            .unwrap_or_else(Self::empty)
    }
}
impl Drop for FillScratch {
    fn drop(&mut self) {
        let _ = SCRATCH.try_with(|pool| {
            let mut pool = pool.borrow_mut();
            if pool.len() < MAX_SCRATCH {
                pool.push(std::mem::ManuallyDrop::new(std::mem::replace(
                    self,
                    Self::empty(),
                )));
            }
        });
    }
}
