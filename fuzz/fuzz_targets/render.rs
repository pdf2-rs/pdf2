//! The renderer: the fuzz input is a whole PDF file, opened and rasterised at
//! two scales. The other targets stop at the document model; this one drives
//! the walker, the image decode and downscale paths and the text pipeline.
#![no_main]

use libfuzzer_sys::fuzz_target;
use pdf2_render::{RenderOptions, render_page_number};

/// Pages rasterised per input and the scales they are drawn at. The renderer
/// caps the canvas itself, so a hostile `/MediaBox` is an `Error::Limit`
/// rather than an allocation; the small scale keeps an execution cheap.
const PAGES: usize = 4;
const SCALES: [f64; 2] = [0.25, 1.0];

fuzz_target!(|data: &[u8]| {
    let Ok(document) = pdf2::Document::open(data) else {
        return;
    };
    let Ok(pages) = document.pages() else {
        return;
    };
    for index in 0..pages.len().min(PAGES) {
        for &scale in &SCALES {
            let options = RenderOptions {
                scale,
                ..RenderOptions::default()
            };
            let _ = render_page_number(&document, index, &options);
        }
    }
});
