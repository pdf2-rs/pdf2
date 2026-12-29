//! Colour, opacity, icon and shared annotation value parsers.

use pdf2::DestinationView;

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

pub(super) fn icon_value(args: &[String], index: usize) -> Result<String, Failure> {
    let text = value(args, index)?;
    if !pdf2::TEXT_ANNOTATION_ICONS.contains(&text) {
        return Err(Failure::usage(format!(
            "`--icon` must be one of {}",
            pdf2::TEXT_ANNOTATION_ICONS.join(", ")
        )));
    }
    Ok(text.to_owned())
}

pub(crate) fn page_value(args: &[String], index: usize, option: &str) -> Result<usize, Failure> {
    let text = value(args, index)?;
    let number: usize = text
        .parse()
        .map_err(|_| Failure::usage(format!("`{option}` needs a page number, got `{text}`")))?;
    if number == 0 {
        return Err(Failure::usage(format!("`{option}` counts from 1")));
    }
    Ok(number)
}

fn next_number(args: &[String], at: usize, message: &str) -> Result<f64, Failure> {
    let text = args
        .get(at)
        .ok_or_else(|| Failure::usage(message.to_owned()))?;
    let number: f64 = text
        .parse()
        .map_err(|_| Failure::usage(message.to_owned()))?;
    if !number.is_finite() {
        return Err(Failure::usage(message.to_owned()));
    }
    Ok(number)
}

pub(crate) fn rect_value(args: &[String], index: usize) -> Result<[f64; 4], Failure> {
    let message = "`--rect` needs four finite numbers";
    let mut rect = [0.0; 4];
    for (offset, slot) in rect.iter_mut().enumerate() {
        *slot = next_number(args, index + 1 + offset, message)?;
    }
    Ok(rect)
}

pub(crate) fn xyz_value(args: &[String], index: usize) -> Result<DestinationView, Failure> {
    let message = "`--xyz` needs three numbers or `null` (left top zoom)";
    let mut values = [None; 3];
    for (offset, slot) in values.iter_mut().enumerate() {
        let text = args
            .get(index + 1 + offset)
            .ok_or_else(|| Failure::usage(message.to_owned()))?;
        if text.eq_ignore_ascii_case("null") {
            continue;
        }
        let number: f64 = text
            .parse()
            .map_err(|_| Failure::usage(message.to_owned()))?;
        if !number.is_finite() {
            return Err(Failure::usage(message.to_owned()));
        }
        *slot = Some(number);
    }
    Ok(DestinationView::Xyz {
        left: values[0],
        top: values[1],
        zoom: values[2],
    })
}

pub(crate) fn check_rect(rect: [f64; 4], line: bool) -> Result<(), Failure> {
    if line {
        if rect[0] == rect[2] && rect[1] == rect[3] {
            return Err(Failure::usage("line endpoints must differ"));
        }
        return Ok(());
    }
    let normalized = pdf2::Rect::new(rect[0], rect[1], rect[2], rect[3]);
    if !normalized.width().is_finite() || !normalized.height().is_finite() {
        return Err(Failure::usage("`--rect` must have finite dimensions"));
    }
    if normalized.width() <= 0.0 || normalized.height() <= 0.0 {
        return Err(Failure::usage(
            "`--rect` must have positive width and height",
        ));
    }
    Ok(())
}
