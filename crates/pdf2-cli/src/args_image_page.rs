//! Command-line parser for `add-image-page`.

use std::path::PathBuf;

use pdf2::{ImageFormat, MAX_IMAGE_DIMENSION, Rect};

use crate::args::{Failure, Run, value};

/// Parsed `add-image-page` options.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct AddImagePage {
    /// Shared run options.
    pub(crate) run: Run,
    /// Raw image bytes: RGB8, Gray8 or an encoded JPEG file.
    pub(crate) image: PathBuf,
    /// How `image` is encoded.
    pub(crate) format: ImageFormat,
    /// Image width in samples; required for every format, including JPEG.
    pub(crate) width: u32,
    /// Image height in samples; required for every format, including JPEG.
    pub(crate) height: u32,
    /// Optional placement rectangle `x,y,w,h` in page user space; `None`
    /// fills the page media box.
    pub(crate) placement: Option<Rect>,
    /// Where to write the updated document.
    pub(crate) out: PathBuf,
}

/// Whether `name` is handled by this module.
pub(crate) fn is_command(name: &str) -> bool {
    name == "add-image-page"
}

fn numeric(text: &str, option: &str) -> Result<f64, Failure> {
    let parsed: f64 = text
        .parse()
        .map_err(|_| Failure::usage(format!("`{option}` needs finite numbers, got `{text}`")))?;
    if !parsed.is_finite() {
        return Err(Failure::usage(format!(
            "`{option}` needs finite numbers, got `{text}`"
        )));
    }
    Ok(parsed)
}

fn dimension(text: &str, option: &str) -> Result<u32, Failure> {
    let parsed: u32 = text.parse().map_err(|_| {
        Failure::usage(format!(
            "`{option}` needs a positive integer up to {MAX_IMAGE_DIMENSION}, got `{text}`"
        ))
    })?;
    if parsed == 0 || parsed > MAX_IMAGE_DIMENSION {
        return Err(Failure::usage(format!(
            "`{option}` needs a positive integer up to {MAX_IMAGE_DIMENSION}, got `{text}`"
        )));
    }
    Ok(parsed)
}

fn format_value(text: &str) -> Result<ImageFormat, Failure> {
    match text {
        "rgb" => Ok(ImageFormat::Rgb8),
        "gray" => Ok(ImageFormat::Gray8),
        "jpeg" => Ok(ImageFormat::Jpeg),
        other => Err(Failure::usage(format!(
            "`--format` must be rgb, gray or jpeg, got `{other}`"
        ))),
    }
}

fn placement_value(text: &str) -> Result<Rect, Failure> {
    let parts: Vec<&str> = text.split(',').collect();
    if parts.len() != 4 {
        return Err(Failure::usage(format!(
            "`--rect` needs x,y,w,h, got `{text}`"
        )));
    }
    let mut values = [0.0_f64; 4];
    for (slot, part) in values.iter_mut().zip(&parts) {
        *slot = numeric(part.trim(), "--rect")?;
    }
    if values[2] <= 0.0 || values[3] <= 0.0 {
        return Err(Failure::usage("`--rect` needs positive width and height"));
    }
    let x1 = values[0] + values[2];
    let y1 = values[1] + values[3];
    if !x1.is_finite() || !y1.is_finite() {
        return Err(Failure::usage("`--rect` must stay finite"));
    }
    Ok(Rect::new(values[0], values[1], x1, y1))
}

/// Parse the arguments of `add-image-page`.
pub(crate) fn parse(args: &[String]) -> Result<AddImagePage, Failure> {
    let mut run = Run::default();
    let mut file: Option<PathBuf> = None;
    let mut out: Option<PathBuf> = None;
    let mut image: Option<PathBuf> = None;
    let mut format: Option<ImageFormat> = None;
    let mut width: Option<u32> = None;
    let mut height: Option<u32> = None;
    let mut placement = None;
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--password" | "-p" => {
                run.password = value(args, index)?.as_bytes().to_vec();
                index += 2;
            }
            "--out" => {
                out = Some(PathBuf::from(value(args, index)?));
                index += 2;
            }
            "--image" => {
                image = Some(PathBuf::from(value(args, index)?));
                index += 2;
            }
            "--format" => {
                format = Some(format_value(value(args, index)?)?);
                index += 2;
            }
            "--width" => {
                width = Some(dimension(value(args, index)?, "--width")?);
                index += 2;
            }
            "--height" => {
                height = Some(dimension(value(args, index)?, "--height")?);
                index += 2;
            }
            "--rect" => {
                placement = Some(placement_value(value(args, index)?)?);
                index += 2;
            }
            option if option.starts_with('-') => {
                return Err(Failure::usage(format!("unknown option `{option}`")));
            }
            value => {
                if file.is_some() {
                    return Err(Failure::usage("only one file may be given"));
                }
                file = Some(PathBuf::from(value));
                index += 1;
            }
        }
    }
    run.file = file.ok_or_else(|| Failure::usage("missing <file>"))?;
    let out = out.ok_or_else(|| Failure::usage("`add-image-page` needs `--out <path>`"))?;
    let image = image.ok_or_else(|| Failure::usage("`add-image-page` needs `--image <path>`"))?;
    let format =
        format.ok_or_else(|| Failure::usage("`add-image-page` needs `--format rgb|gray|jpeg`"))?;
    let width = width.ok_or_else(|| Failure::usage("`add-image-page` needs `--width <n>`"))?;
    let height = height.ok_or_else(|| Failure::usage("`add-image-page` needs `--height <n>`"))?;
    Ok(AddImagePage {
        run,
        image,
        format,
        width,
        height,
        placement,
        out,
    })
}
