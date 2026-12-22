//! Colour and opacity value parsers for annotation commands.

use crate::args::{Failure, value};

pub(super) fn color_value(args: &[String], index: usize) -> Result<[f64; 3], Failure> {
    let mut color = [0.0; 3];
    for (offset, slot) in color.iter_mut().enumerate() {
        let text = args
            .get(index + 1 + offset)
            .ok_or_else(|| Failure::usage("`--color` needs three numbers in 0..=1"))?;
        let number: f64 = text
            .parse()
            .map_err(|_| Failure::usage(format!("`--color` needs numbers, got `{text}`")))?;
        if !number.is_finite() || !(0.0..=1.0).contains(&number) {
            return Err(Failure::usage("`--color` components must be in 0..=1"));
        }
        *slot = number;
    }
    Ok(color)
}

pub(super) fn opacity_value(args: &[String], index: usize) -> Result<f64, Failure> {
    let text = value(args, index)?;
    let number: f64 = text
        .parse()
        .map_err(|_| Failure::usage(format!("`--opacity` needs a number, got `{text}`")))?;
    if !number.is_finite() || !(0.0..=1.0).contains(&number) {
        return Err(Failure::usage("`--opacity` must be in 0..=1"));
    }
    Ok(number)
}
