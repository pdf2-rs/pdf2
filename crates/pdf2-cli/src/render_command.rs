//! `render`: rasterise one page to a PNG, optionally cropped to a
//! device-pixel region.

use std::path::Path;

use crate::args::{Failure, Run};
use crate::commands::{at, display, open, path_text};
use crate::json;
use crate::term;
use pdf2_render::{RenderOptions, RenderRegion};

/// The page is numbered from 1 (`--page`, default 1) and drawn at `--scale`
/// device pixels per PDF point (default 1.0, 72 dpi). `--region
/// x0,y0,x1,y1` crops the output to that half-open device-pixel rectangle of
/// the full-page raster at the same scale, origin top-left. What the renderer
/// could not draw is reported on stderr rather than swallowed, so a page that
/// loses an image or a font says so instead of drawing blank; the PNG is
/// written either way, because a partially drawn page is still worth seeing.
pub fn render(
    run: &Run,
    page: usize,
    scale: f64,
    region: Option<RenderRegion>,
    out: &Path,
) -> Result<(), Failure> {
    let document = open(run)?;
    let count = document.page_count().map_err(|error| at(run, error))?;
    if page > count {
        return Err(Failure::input(format!(
            "{}: page {page} does not exist (the document has {count})",
            display(run)
        )));
    }
    let options = RenderOptions {
        scale,
        ..RenderOptions::default()
    };
    let rendered = match region {
        Some(region) => {
            pdf2_render::render_page_number_region(&document, page - 1, &options, region)
        }
        None => pdf2_render::render_page_number(&document, page - 1, &options),
    }
    .map_err(|error| at(run, error))?;
    let png = pdf2_render::encode_png(&rendered.canvas);
    std::fs::write(out, png).map_err(|error| {
        Failure::input(format!("{}: {}: {error}", display(run), path_text(out)))
    })?;
    // What was skipped is a report, not a failure: the PNG is already written,
    // so the operator learns what the page lost without losing the page.
    let report = rendered.report.to_string();
    if report != "all operators supported" {
        eprintln!("{}: page {page}: {}", display(run), term::safe(&report));
    }
    let width = rendered.canvas.width();
    let height = rendered.canvas.height();
    if run.json {
        let region = match region {
            Some(region) => format!("[{},{},{},{}]", region.x0, region.y0, region.x1, region.y1),
            None => "null".to_owned(),
        };
        println!(
            "{{\"file\":{},\"page\":{page},\"scale\":{},\"width\":{width},\"height\":{height},\"out\":{},\"region\":{region},\"report\":{}}}",
            json::string(&display(run)),
            json::number(Some(scale)),
            json::string(&path_text(out)),
            json::string(&report),
        );
    } else if let Some(region) = region {
        println!(
            "wrote {}: {width}x{height} (page {page} at {scale}x, region {},{},{},{})",
            path_text(out),
            region.x0,
            region.y0,
            region.x1,
            region.y1,
        );
    } else {
        println!(
            "wrote {}: {width}x{height} (page {page} at {scale}x)",
            path_text(out),
        );
    }
    Ok(())
}
