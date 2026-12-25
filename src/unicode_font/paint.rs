//! PDF text operators for shaped OpenType runs.
//!
//! Each run has one logical `/ActualText` span. Every shaped glyph is painted
//! inside that span at its HarfRust position, including GPOS mark offsets;
//! per-GID `/ToUnicode` entries remain available to other readers.

use alloc::format;
use alloc::vec::Vec;

use super::cid::OpenTypeFont;
use super::glyphs::EM_UNITS;
use super::run::OpenTypeRun;
use crate::object::{Object, PdfString};

/// Begin an ActualText marked-content sequence with a PDF text string.
pub(crate) fn begin_actual_text(content: &mut Vec<u8>, text: &str) {
    content.extend_from_slice(b"/Span << /ActualText ");
    let mut string = PdfString::hex(Vec::new());
    string.set_text_value(text);
    Object::String(string).write_to(content);
    content.extend_from_slice(b" >> BDC\n");
}

/// Paint one run and return its advance in the shared 1024-unit pen space.
pub(crate) fn emit_open_type_run(
    content: &mut Vec<u8>,
    font: &OpenTypeFont,
    run: &OpenTypeRun,
    x: f64,
    y: f64,
    size: f64,
    pen: f64,
) -> f64 {
    if run.glyphs.is_empty() {
        return 0.0;
    }
    begin_actual_text(content, &run.text);
    let upem = f64::from(run.upem);
    content.extend_from_slice(b"/");
    content.extend_from_slice(&font.name);
    content.extend_from_slice(format!(" {size:.4} Tf\n").as_bytes());
    let mut run_pen = pen;
    for glyph in &run.glyphs {
        let item_x = x
            + (run_pen + f64::from(glyph.x_offset) * EM_UNITS as f64 / upem) * size
                / EM_UNITS as f64;
        let item_y = y + f64::from(glyph.y_offset) * size / upem;
        content.extend_from_slice(
            format!(
                "1 0 0 1 {item_x:.4} {item_y:.4} Tm\n<{:04X}> Tj\n",
                glyph.gid
            )
            .as_bytes(),
        );
        run_pen += f64::from(glyph.advance) * EM_UNITS as f64 / upem;
    }
    content.extend_from_slice(b"EMC\n");
    run_pen - pen
}
