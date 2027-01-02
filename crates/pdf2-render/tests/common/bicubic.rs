//! Shared PDF builders for the Catmull-Rom image-magnification tests.

#![allow(dead_code)] // Each integration-test crate uses a different subset.

use std::cell::RefCell;
use std::rc::Rc;

use pdf2::Document;
use pdf2_render::{
    IMAGE_CACHE_BUDGET_BYTES, ImageCache, ImageInterpolation, RenderOptions, RenderedPage,
    SharedImageCache, render_page_number_cached_with_interpolation,
    render_page_number_with_interpolation,
};

#[derive(Clone, Copy)]
pub struct Spec<'a> {
    pub width: u32,
    pub height: u32,
    pub bits: u32,
    pub interpolate: bool,
    pub pixels: &'a [u8],
    pub page: (f64, f64),
    pub draw: &'a str,
    pub image_extra: &'a str,
    pub smask: Option<&'a [u8]>,
}

impl<'a> Default for Spec<'a> {
    fn default() -> Self {
        Self {
            width: 4,
            height: 1,
            bits: 8,
            interpolate: true,
            pixels: &[0, 0, 255, 255],
            page: (40.0, 40.0),
            draw: "q 40 0 0 40 0 0 cm /Im1 Do Q",
            image_extra: "",
            smask: None,
        }
    }
}

pub fn stream(dictionary: String, bytes: &[u8]) -> Vec<u8> {
    let mut out = format!("<< {dictionary} /Length {} >>\nstream\n", bytes.len()).into_bytes();
    out.extend_from_slice(bytes);
    out.extend_from_slice(b"\nendstream");
    out
}

pub fn assemble(objects: Vec<Vec<u8>>) -> Vec<u8> {
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n", index + 1).as_bytes());
        out.extend_from_slice(body);
        out.extend_from_slice(b"\nendobj\n");
    }
    let xref = out.len();
    out.extend_from_slice(
        format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).as_bytes(),
    );
    for offset in offsets {
        out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
            objects.len() + 1
        )
        .as_bytes(),
    );
    out
}

pub fn pdf(spec: Spec<'_>) -> Vec<u8> {
    let content = stream(String::new(), spec.draw.as_bytes());
    let page = format!(
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {} {}] /Contents 4 0 R /Resources << /XObject << /Im1 5 0 R >> >> >>",
        spec.page.0, spec.page.1
    );
    let image = stream(
        format!(
            "/Type /XObject /Subtype /Image /Width {} /Height {} /ColorSpace /DeviceGray /BitsPerComponent {} /Interpolate {}{}",
            spec.width,
            spec.height,
            spec.bits,
            if spec.interpolate { "true" } else { "false" },
            spec.image_extra
        ),
        spec.pixels,
    );
    let mut objects = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        page.into_bytes(),
        content,
        image,
    ];
    if let Some(alpha) = spec.smask {
        objects.push(stream(
            format!(
                "/Type /XObject /Subtype /Image /Width {} /Height {} /ColorSpace /DeviceGray /BitsPerComponent 8",
                spec.width, spec.height
            ),
            alpha,
        ));
    }
    assemble(objects)
}

pub fn options(scale: f64) -> RenderOptions {
    RenderOptions {
        scale,
        ..RenderOptions::default()
    }
}

pub fn render_bytes(bytes: &[u8], scale: f64, interpolation: ImageInterpolation) -> RenderedPage {
    let document = Document::open(bytes).expect("open fixture");
    render_page_number_with_interpolation(&document, 0, &options(scale), interpolation)
        .expect("render fixture")
}

pub fn render(spec: Spec<'_>, interpolation: ImageInterpolation) -> RenderedPage {
    render_bytes(&pdf(spec), 1.0, interpolation)
}

pub fn cache() -> SharedImageCache {
    Rc::new(RefCell::new(ImageCache::new(IMAGE_CACHE_BUDGET_BYTES)))
}

pub fn render_cached(
    document: &Document,
    cache: &SharedImageCache,
    scale: f64,
    interpolation: ImageInterpolation,
) -> RenderedPage {
    render_page_number_cached_with_interpolation(document, 0, &options(scale), cache, interpolation)
        .expect("render")
}

pub fn packed(samples: &[u16], bits: u32) -> Vec<u8> {
    if bits == 16 {
        return samples
            .iter()
            .flat_map(|sample| sample.to_be_bytes())
            .collect();
    }
    let mut out = Vec::new();
    let mut current = 0_u32;
    let mut used = 0_u32;
    for &sample in samples {
        current = (current << bits) | u32::from(sample);
        used += bits;
        if used == 8 {
            out.push(current as u8);
            current = 0;
            used = 0;
        }
    }
    if used != 0 {
        out.push((current << (8 - used)) as u8);
    }
    out
}
