//! `add-image-page`: append an RGB8, Gray8 or JPEG image page to an opened
//! document.

use pdf2::{ImagePage, MutableDocument, Rect};

use crate::args_image_page::AddImagePage;
use crate::commands::{at, open, path_text};

/// Append the image page and write the incremental update.
pub(crate) fn add_image_page(spec: &AddImagePage) -> Result<(), crate::args::Failure> {
    let run = &spec.run;
    let document = open(run)?;
    let data = std::fs::read(&spec.image).map_err(|error| {
        crate::args::Failure::input(format!(
            "{}: {}: {error}",
            crate::commands::display(run),
            path_text(&spec.image)
        ))
    })?;
    let (width, height) = crate::text_page_edit::page_size(&document, None, None);
    let media_box = Rect::new(0.0, 0.0, width, height);
    let mut image = ImagePage::new(spec.format, spec.width, spec.height, &data);
    image.placement = spec.placement;
    let mut edit = MutableDocument::new(document);
    let page_id = edit
        .add_image_page(media_box, &image)
        .map_err(|error| at(run, error))?;
    let saved = edit.save_incremental().map_err(|error| at(run, error))?;
    std::fs::write(&spec.out, saved).map_err(|error| {
        crate::args::Failure::input(format!(
            "{}: {}: {error}",
            crate::commands::display(run),
            path_text(&spec.out)
        ))
    })?;
    println!(
        "wrote {}: added page object {} {}",
        path_text(&spec.out),
        page_id.number,
        page_id.generation
    );
    Ok(())
}
