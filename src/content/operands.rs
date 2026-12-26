//! Inline operand stack for the content-stream interpreter.

use crate::object::Object;
use alloc::vec::Vec;

/// Operands for one content-stream operator, kept inline for the usual short
/// operand lists so a page does not allocate a vector just to parse its
/// content stream; longer lists spill to the heap as before.
pub(super) struct Operands {
    inline: [Object; 8],
    len: usize,
    spill: Option<Vec<Object>>,
}

impl Operands {
    pub(super) fn new() -> Self {
        Self {
            inline: [const { Object::Null }; 8],
            len: 0,
            spill: None,
        }
    }

    pub(super) fn len(&self) -> usize {
        match &self.spill {
            Some(items) => items.len(),
            None => self.len,
        }
    }

    pub(super) fn push(&mut self, object: Object) {
        if let Some(items) = &mut self.spill {
            items.push(object);
            return;
        }
        if self.len < self.inline.len() {
            self.inline[self.len] = object;
            self.len += 1;
            return;
        }
        let mut items = Vec::with_capacity(self.inline.len() * 2);
        for slot in &mut self.inline {
            items.push(core::mem::replace(slot, Object::Null));
        }
        items.push(object);
        self.spill = Some(items);
    }

    pub(super) fn clear(&mut self) {
        if let Some(items) = &mut self.spill {
            items.clear();
        } else {
            self.len = 0;
        }
    }

    pub(super) fn as_mut_slice(&mut self) -> &mut [Object] {
        match &mut self.spill {
            Some(items) => items,
            None => &mut self.inline[..self.len],
        }
    }
}
