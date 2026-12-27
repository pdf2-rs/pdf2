//! `render` options: page, scale, device-pixel region and output PNG.

use std::path::PathBuf;

use crate::args::{Command, Failure, Run, value};
use pdf2_render::RenderRegion;

/// `render` options, parsed on their own because the command needs `--scale`,
/// `--region` and `--out`, which the shared loop does not know.
///
/// Rendering is one page at a time, so `--page` selects it (default 1) and
/// `--all` is refused; `--scale` is device pixels per point (default 1.0, 72
/// dpi), `--region x0,y0,x1,y1` crops to device pixels of that scaled page
/// raster (origin top-left), `--out` is the required PNG path, and `--json`
/// reports the written dimensions and region.
pub fn parse_render(args: &[String]) -> Result<Command, Failure> {
    let mut run = Run::default();
    let mut file: Option<PathBuf> = None;
    let mut page: Option<usize> = None;
    let mut scale: Option<f64> = None;
    let mut region: Option<RenderRegion> = None;
    let mut out: Option<PathBuf> = None;
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--password" | "-p" => {
                run.password = value(args, index)?.as_bytes().to_vec();
                index += 2;
            }
            "--page" | "-n" => {
                let text = value(args, index)?;
                let number: usize = text.parse().map_err(|_| {
                    Failure::usage(format!("`--page` needs a number, got `{text}`"))
                })?;
                if number == 0 {
                    return Err(Failure::usage("`--page` counts from 1"));
                }
                page = Some(number);
                index += 2;
            }
            "--scale" => {
                let text = value(args, index)?;
                scale = Some(text.parse().map_err(|_| {
                    Failure::usage(format!("`--scale` needs a number, got `{text}`"))
                })?);
                index += 2;
            }
            "--region" => {
                let text = value(args, index)?;
                region = Some(parse_region(text)?);
                index += 2;
            }
            "--json" => {
                run.json = true;
                index += 1;
            }
            "--out" => {
                out = Some(PathBuf::from(value(args, index)?));
                index += 2;
            }
            "--all" | "-a" => {
                return Err(Failure::usage(
                    "`render` draws one page; `--all` is not available here",
                ));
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
    let scale = scale.unwrap_or(1.0);
    if !scale.is_finite() || scale <= 0.0 {
        return Err(Failure::usage(format!(
            "`--scale` must be a positive number, got `{scale}`"
        )));
    }
    let out = out.ok_or_else(|| Failure::usage("`render` needs `--out <path>`"))?;
    Ok(Command::Render {
        run,
        page: page.unwrap_or(1),
        scale,
        region,
        out,
    })
}

/// Parse `x0,y0,x1,y1` in device pixels of the full page raster.
fn parse_region(text: &str) -> Result<RenderRegion, Failure> {
    let parts: Vec<&str> = text.split(',').collect();
    if parts.len() != 4 {
        return Err(Failure::usage(format!(
            "`--region` needs four coordinates `x0,y0,x1,y1`, got `{text}`"
        )));
    }
    let mut edges = [0_u32; 4];
    for (edge, part) in edges.iter_mut().zip(parts) {
        let number: f64 = part.trim().parse().map_err(|_| {
            Failure::usage(format!(
                "`--region` coordinates must be numbers, got `{text}`"
            ))
        })?;
        if !number.is_finite() {
            return Err(Failure::usage(format!(
                "`--region` coordinates must be finite, got `{text}`"
            )));
        }
        if number.fract() != 0.0 || number < 0.0 || number > f64::from(u32::MAX) {
            return Err(Failure::usage(format!(
                "`--region` coordinates must be whole non-negative device pixels, got `{text}`"
            )));
        }
        *edge = number.to_string().parse::<u32>().map_err(|_| {
            Failure::usage(format!("`--region` coordinate out of range, got `{text}`"))
        })?;
    }
    let region = RenderRegion::new(edges[0], edges[1], edges[2], edges[3]);
    if region.is_empty() {
        return Err(Failure::usage(format!(
            "`--region` must satisfy x0 < x1 and y0 < y1, got `{text}`"
        )));
    }
    Ok(region)
}
