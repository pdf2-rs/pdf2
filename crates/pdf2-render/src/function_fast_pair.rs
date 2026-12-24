//! Two-input calculator evaluation straight into a clamped four-slot buffer.

use super::Fast;

impl Fast {
    /// Whether this compiled program takes the two inputs shading evaluation
    /// passes and has a domain for both.
    pub(crate) fn pair_ready(&self, domain: &[(f64, f64)]) -> bool {
        self.inputs == 2 && domain.len() >= 2
    }
}
