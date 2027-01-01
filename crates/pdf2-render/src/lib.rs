//! A rasteriser for the `pdf2` crate: paths, clips, transforms, dashes and the
//! beginnings of a content-stream interpreter.
//!
//! The walker reuses `pdf2`'s tokenizer and document model — there is no second
//! PDF parser here. What it can draw today:
//!
//! - path construction (`m`, `l`, `c`, `v`, `y`, `h`, `re`) in user space, with
//!   the CTM applied at flattening time;
//! - fills with the non-zero (`f`, `F`, `B`) and even-odd (`f*`, `B*`) rules;
//! - strokes with butt, round and square caps, round joins, and dash patterns
//!   (`d`) with a phase;
//! - clipping (`W`, `W*`) as a per-pixel mask that nested `q`/`Q` restores;
//! - colour operators `g`/`G`, `rg`/`RG` and the naive `k`/`K` conversion.
//!
//! Not yet drawn, and reported per page in [`Report::unsupported`] instead of
//! failing: text and images. Rendering is deliberately without anti-aliasing
//! for now: coverage is decided at pixel centres, which keeps the golden images
//! exact and the scanline code small.

mod canvas;
mod cid;
mod cid_encoding;
mod cie;
mod clip_cache;
mod content_path;
mod decode_util;
mod entries;
mod font;
mod font_cmap;
mod font_hot;
mod font_program;
mod function;
mod function_cap;
mod function_entries;
mod function_sample;
mod geom;
mod glyph_bounds;
mod glyph_edges;
#[cfg(feature = "icc")]
mod icc;
mod image;
mod inline_cache;
mod inline_image;
mod matrix_util;
mod mesh;
mod mesh_cache;
mod oc;
mod oc_usage;
mod path;
mod path_dash;
mod path_flat;
mod pattern;
mod png;
mod raster;
mod raster_clip;
mod raster_rect;
mod raster_spans;
mod region;
mod shading;
mod text_run;
mod type1;
mod type1_crypt;
mod walk;

pub use canvas::{Canvas, ClipMask, Color};
pub use font::{Font, Glyph};
pub use geom::{Matrix, Point};
pub use image::{
    CACHE_TIER_AHEAD, CACHE_TIER_HYSTERESIS, IMAGE_CACHE_BUDGET_BYTES, IMAGE_CACHE_MAX_DIM,
    IMAGE_CACHE_MIN_DIM, Image, ImageCache, ImageInterpolation, SharedImageCache,
};
pub use oc::OptionalContentOverride;
pub use path::{Cap, Dash, Join, Path, Segment, Subpath};
pub use pdf2::{Error, Rect, Result};
pub use png::encode_png;
pub use raster::{clip_mask, fill_polygons};
pub use region::{RenderRegion, render_page_number_region, render_page_region};
pub use walk::{
    GlyphBox, RenderOptions, RenderedPage, Report, TracedPage, render_page,
    render_page_cached_with_interpolation, render_page_number, render_page_number_cached,
    render_page_number_cached_with_interpolation, render_page_number_traced,
    render_page_number_traced_cached, render_page_number_with_interpolation,
    render_page_number_with_override, render_page_number_with_override_cached, render_page_traced,
    render_page_traced_cached, render_page_with_interpolation, render_page_with_override,
    render_page_with_override_cached,
};
