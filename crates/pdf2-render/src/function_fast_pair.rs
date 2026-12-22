//! Two-input calculator evaluation straight into a clamped four-slot buffer.

use super::Fast;

impl Fast {
    /// Evaluate at `(x, y)` and write up to `components` range-clamped outputs
    /// into `out`, matching `eval` followed by the range clamp for the first
    /// four outputs. Returns `None` when the program cannot run on this path.
    #[inline]
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn eval_pair_fixed(
        &self,
        x: f64,
        y: f64,
        domain: &[(f64, f64)],
        range: &[(f64, f64)],
        components: usize,
        out: &mut [f64; 4],
        stack: &mut [f64; 256],
    ) -> Option<()> {
        if self.inputs != 2 || domain.len() < 2 {
            return None;
        }
        stack[0] = x.clamp(domain[0].0, domain[0].1);
        stack[1] = y.clamp(domain[1].0, domain[1].1);
        self.execute(stack)?;
        for (index, slot_out) in out.iter_mut().enumerate().take(components.min(4)) {
            *slot_out = match self.outputs.get(index) {
                Some(&slot) => {
                    let value = stack[usize::from(slot)];
                    match range.get(index) {
                        Some(&(low, high)) => value.clamp(low, high),
                        None => value,
                    }
                }
                None => 0.0,
            };
        }
        Some(())
    }
}
