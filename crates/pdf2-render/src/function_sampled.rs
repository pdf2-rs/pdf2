use super::{Function, Kind};
use crate::function_sample::Sampled2;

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
