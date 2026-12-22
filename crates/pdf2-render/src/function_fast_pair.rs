//! Two-input calculator evaluation straight into a clamped four-slot buffer.

use super::Fast;

impl Fast {
    /// Whether this compiled program takes the two inputs shading evaluation
    /// passes and has a domain for both.
    pub(crate) fn pair_ready(&self, domain: &[(f64, f64)]) -> bool {
        self.inputs == 2 && domain.len() >= 2
    }

    /// Evaluate at `(x, y)` (already inside the function domain) and write
    /// `COMPONENTS` range-clamped outputs into `out`, matching `eval` followed
    /// by the range clamp for the first four outputs.
    #[inline]
    pub(crate) fn eval_pair_fixed<const COMPONENTS: usize>(
        &self,
        x: f64,
        y: f64,
        range: &[(f64, f64)],
        out: &mut [f64; 4],
        stack: &mut [f64; 256],
    ) -> Option<()> {
        stack[0] = x;
        stack[1] = y;
        self.execute(stack)?;
        for (index, slot_out) in out.iter_mut().enumerate().take(COMPONENTS) {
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
