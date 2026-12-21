//! Recycled canvas buffers.
//!
//! A page render needs a full RGBA raster filled with the background. Large
//! buffers come from the OS as fresh zero pages, so filling the background
//! faults and writes every page; reusing the previous render's buffer and
//! restoring only the rows it painted avoids both the allocation and the bulk
//! fill. The pool is per thread and bounded, so a dropped canvas cannot leak
//! memory or cross threads.

use std::cell::RefCell;

/// Total bytes of buffers one thread keeps for reuse.
const BUDGET_BYTES: usize = 4 << 20;

struct Entry {
    width: u32,
    height: u32,
    background: [u8; 4],
    dirty_first: u32,
    dirty_past: u32,
    buffer: Vec<u8>,
}

thread_local! {
    static POOL: RefCell<Vec<Entry>> = const { RefCell::new(Vec::new()) };
}

/// A fresh buffer filled with `background`.
pub(super) fn filled(len: usize, background: [u8; 4]) -> Vec<u8> {
    if background[0] == background[1]
        && background[1] == background[2]
        && background[2] == background[3]
    {
        vec![background[0]; len]
    } else {
        let mut pixels = vec![0_u8; len];
        for pixel in pixels.as_chunks_mut::<4>().0 {
            *pixel = background;
        }
        pixels
    }
}

/// Take a background-filled buffer of this shape, when one is pooled.
pub(super) fn take(width: u32, height: u32, background: [u8; 4]) -> Option<Vec<u8>> {
    POOL.try_with(|pool| {
        let mut entries = pool.borrow_mut();
        let index = entries.iter().position(|entry| {
            entry.width == width && entry.height == height && entry.background == background
        })?;
        let mut entry = entries.swap_remove(index);
        let first = entry.dirty_first.min(entry.height);
        let past = entry.dirty_past.min(entry.height);
        if first < past {
            let row_bytes = entry.width as usize * 4;
            let slice = &mut entry.buffer[first as usize * row_bytes..past as usize * row_bytes];
            if background[0] == background[1]
                && background[1] == background[2]
                && background[2] == background[3]
            {
                slice.fill(background[0]);
            } else {
                for pixel in slice.as_chunks_mut::<4>().0 {
                    *pixel = background;
                }
            }
        }
        Some(entry.buffer)
    })
    .ok()
    .flatten()
}

impl Drop for super::Canvas {
    fn drop(&mut self) {
        if self.width > 0 && self.height > 0 {
            let buffer = core::mem::take(&mut self.pixels);
            give(
                self.width,
                self.height,
                self.background,
                self.dirty_first,
                self.dirty_past,
                buffer,
            );
        }
    }
}

/// Return a buffer, remembering which rows need restoring before reuse.
pub(super) fn give(
    width: u32,
    height: u32,
    background: [u8; 4],
    dirty_first: u32,
    dirty_past: u32,
    buffer: Vec<u8>,
) {
    let _ = POOL.try_with(|pool| {
        let mut entries = pool.borrow_mut();
        let duplicate = entries.iter().any(|entry| {
            entry.width == width && entry.height == height && entry.background == background
        });
        if duplicate || buffer.len() > BUDGET_BYTES {
            return;
        }
        let mut used: usize = entries.iter().map(|entry| entry.buffer.len()).sum();
        while used + buffer.len() > BUDGET_BYTES && !entries.is_empty() {
            used -= entries.remove(0).buffer.len();
        }
        entries.push(Entry {
            width,
            height,
            background,
            dirty_first,
            dirty_past,
            buffer,
        });
    });
}
