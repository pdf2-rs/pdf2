//! Fixed-size evaluation for type-2 (exponential) `/Function`s.
//!
//! A per-pixel shading loop evaluates the same exponential function tens of
//! thousands of times; copying its parameters out of the parsed `Function`
//! keeps that loop free of `Vec` outputs and `Kind` matching while producing
//! the same arithmetic in the same order as [`Function::eval_into_scratch`].
//!
//! The `N = 0` and `N = 1` cases are selected before the pixel loop: a `pow`
//! call inside the loop body would otherwise be speculated by the optimiser as
//! a branchless select even when the exponent is one.

use super::{Function, Kind, powf};

/// A type-2 exponential function with at most four outputs.
#[derive(Clone, Copy)]
pub(crate) struct ExponentialFast {
    c0: [f64; 4],
    c1: [f64; 4],
    outputs: usize,
    exponent: f64,
    domain: Option<(f64, f64)>,
    range: [(f64, f64); 4],
    range_outputs: usize,
}

impl ExponentialFast {
    /// Whether the exponent is `0` or `1`, so the power is a constant or the
    /// input itself without a call to `pow`.
    #[inline]
    pub(crate) fn is_linear(&self) -> bool {
        self.exponent == 0.0 || self.exponent == 1.0
    }

    /// Evaluate at `input` for an exponent of zero or one.
    #[inline(always)]
    pub(crate) fn eval_known(&self, input: f64, out: &mut [f64; 4]) {
        let x = match self.domain {
            Some((low, high)) => input.clamp(low, high),
            None => input,
        };
        let power = if self.exponent == 0.0 { 1.0 } else { x };
        self.write(power, out);
    }

    /// Evaluate at `input` for any other exponent.
    #[inline(always)]
    pub(crate) fn eval(&self, input: f64, out: &mut [f64; 4]) {
        let x = match self.domain {
            Some((low, high)) => input.clamp(low, high),
            None => input,
        };
        let power = powf(x, self.exponent);
        self.write(power, out);
    }

    /// `C0 + power * (C1 - C0)` per output, clamped to `/Range`.
    #[inline(always)]
    fn write(&self, power: f64, out: &mut [f64; 4]) {
        *out = [0.0; 4];
        for index in 0..self.outputs {
            let mut value = self.c0[index] + power * (self.c1[index] - self.c0[index]);
            if index < self.range_outputs {
                let (low, high) = self.range[index];
                value = value.clamp(low, high);
            }
            out[index] = value;
        }
    }
}

impl Function {
    /// The fixed-size evaluator for a type-2 exponential function, when its
    /// outputs fit in four components.
    pub(crate) fn exponential_fast(&self) -> Option<ExponentialFast> {
        let Kind::Exponential { c0, c1, exponent } = &self.kind else {
            return None;
        };
        let outputs = c0.len().min(c1.len());
        if outputs == 0 || outputs > 4 {
            return None;
        }
        let range_outputs = self.range.len().min(outputs).min(4);
        let mut fast = ExponentialFast {
            c0: [0.0; 4],
            c1: [0.0; 4],
            outputs,
            exponent: *exponent,
            domain: self.domain.first().copied(),
            range: [(0.0, 1.0); 4],
            range_outputs,
        };
        fast.c0[..outputs].copy_from_slice(&c0[..outputs]);
        fast.c1[..outputs].copy_from_slice(&c1[..outputs]);
        fast.range[..range_outputs].copy_from_slice(&self.range[..range_outputs]);
        Some(fast)
    }
}
