//! Execution of page presentation authoring: `/Trans`, `/Dur` and `/Tabs`.

use std::path::Path;

use pdf2::MutableDocument;

use crate::args::{Failure, Run};
use crate::authoring_edit::save_and_write;
use crate::commands::{at, display, open, path_text};
use crate::json;

fn written(run: &Run, out: &Path, page: usize, action: &str) -> Result<(), Failure> {
    if run.json {
        println!(
            "{{\"file\":{},\"out\":{},\"page\":{}}}",
            json::string(&display(run)),
            json::string(&path_text(out)),
            page,
        );
    } else {
        println!("wrote {}: page {page} {action}", path_text(out));
    }
    Ok(())
}

pub(crate) fn set_transition(
    run: &Run,
    page: usize,
    style: &str,
    duration: Option<f64>,
    out: &Path,
) -> Result<(), Failure> {
    let mut edit = MutableDocument::new(open(run)?);
    edit.set_page_transition(page - 1, Some(style), duration)
        .map_err(|error| at(run, error))?;
    save_and_write(&edit, run, out)?;
    written(run, out, page, &format!("transition set to {style}"))
}

pub(crate) fn clear_transition(run: &Run, page: usize, out: &Path) -> Result<(), Failure> {
    let mut edit = MutableDocument::new(open(run)?);
    edit.clear_page_transition(page - 1)
        .map_err(|error| at(run, error))?;
    save_and_write(&edit, run, out)?;
    written(run, out, page, "transition cleared")
}

pub(crate) fn set_duration(
    run: &Run,
    page: usize,
    seconds: f64,
    out: &Path,
) -> Result<(), Failure> {
    let mut edit = MutableDocument::new(open(run)?);
    edit.set_page_duration(page - 1, Some(seconds))
        .map_err(|error| at(run, error))?;
    save_and_write(&edit, run, out)?;
    written(run, out, page, &format!("duration set to {seconds}"))
}

pub(crate) fn clear_duration(run: &Run, page: usize, out: &Path) -> Result<(), Failure> {
    let mut edit = MutableDocument::new(open(run)?);
    edit.clear_page_duration(page - 1)
        .map_err(|error| at(run, error))?;
    save_and_write(&edit, run, out)?;
    written(run, out, page, "duration cleared")
}

pub(crate) fn set_tab_order(
    run: &Run,
    page: usize,
    order: &str,
    out: &Path,
) -> Result<(), Failure> {
    let mut edit = MutableDocument::new(open(run)?);
    edit.set_page_tab_order(page - 1, Some(order))
        .map_err(|error| at(run, error))?;
    save_and_write(&edit, run, out)?;
    written(run, out, page, &format!("tab order set to {order}"))
}

pub(crate) fn clear_tab_order(run: &Run, page: usize, out: &Path) -> Result<(), Failure> {
    let mut edit = MutableDocument::new(open(run)?);
    edit.set_page_tab_order(page - 1, None)
        .map_err(|error| at(run, error))?;
    save_and_write(&edit, run, out)?;
    written(run, out, page, "tab order cleared")
}
