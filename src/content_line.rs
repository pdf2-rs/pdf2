use super::Line;
use super::content_budget::TextBudget;
use crate::error::Result;
use crate::page::Rect;

impl Line {
    /// Append a synthetic space and, when asked, the advance that carries it.
    ///
    /// The page budget is checked before the text and advance are pushed.
    pub(super) fn push_space(
        &mut self,
        advance: f64,
        store_advance: bool,
        budget: &mut TextBudget,
    ) -> Result<()> {
        budget.charge_text(1, 1)?;
        if store_advance {
            budget.charge_advances(1)?;
        }
        self.text.push(' ');
        self.characters += 1;
        if store_advance {
            self.push_advance(advance);
        }
        Ok(())
    }

    /// Append an advance, keeping `advance_prefix` the left-fold sum of every
    /// entry before the last.
    pub(super) fn push_advance(&mut self, advance: f64) {
        if let Some(last) = self.advances.last() {
            self.advance_prefix += *last;
        }
        self.advances.push(advance);
    }

    /// The line's box in page space, or `None` when it cannot be placed.
    /// The rectangle the characters `[start, end)` occupy, in the page space the
    /// line's matrix puts them in.
    ///
    /// The advances are the ones the document states (round 1); a font that states
    /// none falls back to the half-em estimate, spread evenly, so the rectangle is
    /// always inside the line's own box.
    pub(super) fn bounds_of(
        &self,
        start: usize,
        end: usize,
        advance_prefix: Option<&[f64]>,
    ) -> Rect {
        let characters = self.characters;
        let end = end.min(characters);
        let start = start.min(end);
        let total = if self.advance > 0.0 {
            self.advance
        } else {
            self.size * 0.5 * characters as f64 * self.horizontal_scale
        };
        let x_at = |index: usize| -> f64 {
            if self.advances.len() == characters && characters > 0 {
                let sum = match advance_prefix {
                    Some(prefix) => prefix[index],
                    None => self.advances[..index].iter().sum::<f64>(),
                };
                self.leading + sum
            } else if characters > 0 {
                total * index as f64 / characters as f64
            } else {
                0.0
            }
        };
        let matrix = self.matrix;
        let left = x_at(start);
        let right = x_at(end);
        let (bottom, top) = if self.vertical {
            (self.rise - right, self.rise - left)
        } else {
            (self.rise, self.rise + self.size)
        };
        let (a, b) = if self.vertical {
            (-self.size * 0.5, self.size * 0.5)
        } else {
            (left, right)
        };
        let (x0, y0) = matrix.apply(a, bottom);
        let (x1, y1) = matrix.apply(b, bottom);
        let (x2, y2) = matrix.apply(a, top);
        let (x3, y3) = matrix.apply(b, top);
        Rect::new(
            x0.min(x1).min(x2).min(x3),
            y0.min(y1).min(y2).min(y3),
            x0.max(x1).max(x2).max(x3),
            y0.max(y1).max(y2).max(y3),
        )
    }

    pub(super) fn bounds(&self) -> Rect {
        let matrix = self.matrix;
        // A font that reports no advances leaves the pen where it started; half an
        // em per character is the estimate the built-in alphabet uses, and it is
        // stated here rather than hidden in a caller.
        let advance = if self.advance > 0.0 {
            self.advance
        } else {
            self.size * 0.5 * self.characters as f64 * self.horizontal_scale
        };
        let (bottom, top) = if self.vertical {
            (self.rise - advance, self.rise)
        } else {
            (self.rise, self.rise + self.size)
        };
        let (a, b) = if self.vertical {
            (-self.size * 0.5, self.size * 0.5)
        } else {
            (0.0, advance)
        };
        let (x0, y0) = matrix.apply(a, bottom);
        let (x1, y1) = matrix.apply(b, bottom);
        let (x2, y2) = matrix.apply(a, top);
        let (x3, y3) = matrix.apply(b, top);
        Rect::new(
            x0.min(x1).min(x2).min(x3),
            y0.min(y1).min(y2).min(y3),
            x0.max(x1).max(x2).max(x3),
            y0.max(y1).max(y2).max(y3),
        )
    }
}
