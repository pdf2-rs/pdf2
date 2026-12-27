//! Bounded dirty-row access for compositing offscreen buffers.

use core::ops::Range;

use super::Canvas;

impl Canvas {
    /// Rows that may differ from the background. Rows outside this range were
    /// never written and hold the background (transparent for group buffers).
    pub(crate) fn dirty_rows(&self) -> Range<u32> {
        let first = self.dirty_first.min(self.height);
        let past = self.dirty_past.min(self.height).max(first);
        first..past
    }

    /// Rows a group composite must visit: the dirty range for transparent
    /// buffers, or the whole canvas when the background is not transparent.
    pub(crate) fn group_rows(&self) -> Range<u32> {
        if self.background[3] == 0 {
            self.dirty_rows()
        } else {
            0..self.height
        }
    }
}
