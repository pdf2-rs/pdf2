use super::fast::Fast;
use super::{EvalScratch, Function, Kind};
use crate::function_sample::Sampled2;

/// A compiled two-input calculator function, for direct shading evaluation.
///
/// The first four output slots and their clamps are copied out of the
/// variable-length program tables once, so the per-pixel loop indexes fixed
/// arrays instead of slicing and matching `Option`s for every component.
pub(crate) struct CalculatorFast<'a> {
    fast: &'a Fast,
    outputs: [Option<u8>; 4],
    low: [f64; 4],
    high: [f64; 4],
}

impl<'a> CalculatorFast<'a> {
    /// Evaluate and write up to `components` clamped outputs into `out`.
    #[inline]
    pub(crate) fn eval_pair(
        &self,
        x: f64,
        y: f64,
        components: usize,
        out: &mut [f64; 4],
        scratch: &mut EvalScratch,
    ) -> Option<()> {
        let EvalScratch { numbers, .. } = scratch;
        match components {
            1 => self.eval_pair_fixed::<1>(x, y, out, numbers),
            2 => self.eval_pair_fixed::<2>(x, y, out, numbers),
            3 => self.eval_pair_fixed::<3>(x, y, out, numbers),
            _ => self.eval_pair_fixed::<4>(x, y, out, numbers),
        }
    }

    #[inline]
    fn eval_pair_fixed<const COMPONENTS: usize>(
        &self,
        x: f64,
        y: f64,
        out: &mut [f64; 4],
        stack: &mut [f64; 256],
    ) -> Option<()> {
        stack[0] = x;
        stack[1] = y;
        self.fast.execute(stack)?;
        for index in 0..COMPONENTS {
            out[index] = match self.outputs[index] {
                Some(slot) => stack[usize::from(slot)].clamp(self.low[index], self.high[index]),
                None => 0.0,
            };
        }
        Some(())
    }
}

impl Function {
    /// The compiled calculator evaluator, when this is a fast-path calculator.
    pub(crate) fn calculator_fast(&self) -> Option<CalculatorFast<'_>> {
        let Kind::Calculator {
            fast: Some(fast), ..
        } = &self.kind
        else {
            return None;
        };
        if !fast.pair_ready(&self.domain) {
            return None;
        }
        Some(CalculatorFast {
            fast,
            outputs: core::array::from_fn(|index| fast.output_slot(index)),
            low: core::array::from_fn(|index| {
                self.range
                    .get(index)
                    .map_or(f64::NEG_INFINITY, |&(low, _)| low)
            }),
            high: core::array::from_fn(|index| {
                self.range
                    .get(index)
                    .map_or(f64::INFINITY, |&(_, high)| high)
            }),
        })
    }
}

impl Function {
    /// Whether every evaluation reads only the first input.
    pub(crate) fn depends_on_first_input_only(&self) -> bool {
        match &self.kind {
            Kind::Exponential { .. } => true,
            Kind::Stitching { functions, .. } => {
                functions.iter().all(Function::depends_on_first_input_only)
            }
            Kind::Sampled { sizes, .. } => sizes.len() <= 1,
            Kind::Calculator { fast, .. } => fast.as_ref().is_some_and(|fast| fast.first_only()),
        }
    }

    /// Whether the first `components` outputs are clamped into `[0, 1]`.
    pub(crate) fn range_in_unit(&self, components: usize) -> bool {
        self.range.len() >= components
            && self.range[..components]
                .iter()
                .all(|&(low, high)| low >= 0.0 && high <= 1.0)
    }

    /// A two-axis sampled table confined to a full table of up to four outputs.
    pub(crate) fn sampled2(&self) -> Option<Sampled2<'_>> {
        let Kind::Sampled {
            sizes,
            encode,
            values,
            active,
            outputs,
            ..
        } = &self.kind
        else {
            return None;
        };
        if *active != 2 || sizes.len() != 2 || !encode.is_empty() {
            return None;
        }
        if self.domain.len() < 2 {
            return None;
        }
        Sampled2::new(
            [sizes[0], sizes[1]],
            [
                (self.domain[0].0, self.domain[0].1),
                (self.domain[1].0, self.domain[1].1),
            ],
            values,
            &self.range,
            *outputs,
        )
    }
}
