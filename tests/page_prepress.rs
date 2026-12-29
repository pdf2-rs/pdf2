//! Page prepress entries `/BoxColorInfo` and `/SeparationInfo`
//! (§14.11.2.2 Table 396, §14.11.4 Table 400).
#![allow(unsafe_code)] // the counting allocator has to call the system allocator.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

use pdf2::{BoxStyle, Document, Object};

thread_local! {
    static ALLOCATED_BYTES: Cell<u64> = const { Cell::new(0) };
}

struct Counting;

// SAFETY: every method forwards to `System` with the same arguments; the
// thread-local counter only observes the layout size and cannot allocate.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let _ = ALLOCATED_BYTES.try_with(|bytes| bytes.set(bytes.get() + layout.size() as u64));
        // SAFETY: `layout` is passed through unchanged.
        unsafe { System.alloc(layout) }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        let _ = ALLOCATED_BYTES.try_with(|bytes| bytes.set(bytes.get() + layout.size() as u64));
        // SAFETY: `layout` is passed through unchanged.
        unsafe { System.alloc_zeroed(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        // SAFETY: the caller passes the same layout it allocated with.
        unsafe { System.dealloc(ptr, layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        let _ = ALLOCATED_BYTES.try_with(|bytes| bytes.set(bytes.get() + new_size as u64));
        // SAFETY: `ptr`, `layout` and `new_size` are passed through unchanged.
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

fn allocated_bytes() -> u64 {
    ALLOCATED_BYTES.try_with(Cell::get).unwrap_or(0)
}

fn pdf(objects: &[String]) -> Vec<u8> {
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::with_capacity(objects.len());
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n{body}\nendobj\n", index + 1).as_bytes());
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

fn two_page_pdf(extra: &str) -> Vec<u8> {
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>".into(),
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] \
             /CustomKey (keep) /Rotate 90 {extra} >>"
        ),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] >>".into(),
        "<< /FunctionType 2 /Domain [0 1] /C0 [0 0 0 0] /C1 [0 1 0 0] /N 1 >>".into(),
    ])
}

fn open(bytes: &[u8]) -> Document {
    Document::open(bytes).expect("document opens")
}

#[test]
fn page_box_color_info_reads_styles_and_defaults() {
    let doc = open(&two_page_pdf(
        "/BoxColorInfo << \
         /MediaBox << /C [0.1 0.2 0.3] /W 2 /S /D /D [4 2] >> \
         /CropBox << /C [1 0 0] >> \
         /BleedBox << /W 0.5 /S /D /D [1 2 3] >> \
         /TrimBox << /C [0 1 0] /S /S >> \
         /ArtBox << /C [0 0 1] /W 3 /D [5 1] >> >>",
    ));
    let info = doc
        .page_box_color_info(0)
        .expect("reads box colours")
        .expect("present");
    assert_eq!(
        info.media_box,
        Some(BoxStyle {
            color: [0.1, 0.2, 0.3],
            width: 2.0,
            style: "D".into(),
            dash: vec![4.0, 2.0],
        })
    );
    assert_eq!(
        info.crop_box,
        Some(BoxStyle {
            color: [1.0, 0.0, 0.0],
            width: 1.0,
            style: "S".into(),
            dash: vec![3.0],
        })
    );
    assert_eq!(
        info.bleed_box,
        Some(BoxStyle {
            color: [0.0, 0.0, 0.0],
            width: 0.5,
            style: "D".into(),
            dash: vec![1.0, 2.0, 3.0],
        })
    );
    assert_eq!(
        info.trim_box,
        Some(BoxStyle {
            color: [0.0, 1.0, 0.0],
            width: 1.0,
            style: "S".into(),
            dash: vec![3.0],
        })
    );
    assert_eq!(
        info.art_box,
        Some(BoxStyle {
            color: [0.0, 0.0, 1.0],
            width: 3.0,
            style: "S".into(),
            dash: vec![5.0, 1.0],
        })
    );
    assert_eq!(doc.page_box_color_info(1).expect("absent"), None);
    assert!(doc.page_box_color_info(2).is_err());
}

#[test]
fn page_separation_info_reads_pages_colorant_and_colour_space() {
    let doc = open(&two_page_pdf(
        "/SeparationInfo << /Pages [3 0 R 4 0 R] /DeviceColorant /Cyan \
         /ColorSpace [/Separation /Cyan /DeviceCMYK 5 0 R] >>",
    ));
    let info = doc
        .page_separation_info(0)
        .expect("reads separation")
        .expect("present");
    assert_eq!(info.pages, vec![0, 1]);
    assert_eq!(info.device_colorant, "Cyan");
    assert_eq!(
        info.color_space,
        Some(vec![
            Object::name("Separation"),
            Object::name("Cyan"),
            Object::name("DeviceCMYK"),
            Object::Reference(pdf2::ObjectId::new(5, 0)),
        ])
    );
    assert_eq!(doc.page_separation_info(1).expect("absent"), None);
    assert!(doc.page_separation_info(2).is_err());

    let string_colorant = open(&two_page_pdf(
        "/SeparationInfo << /Pages [3 0 R] /DeviceColorant (Spot 1) >>",
    ));
    let info = string_colorant
        .page_separation_info(0)
        .expect("reads string colorant")
        .expect("present");
    assert_eq!(info.pages, vec![0]);
    assert_eq!(info.device_colorant, "Spot 1");
    assert_eq!(info.color_space, None);
}

#[test]
fn page_prepress_readers_refuse_malformed_entries() {
    let box_cases = [
        "/BoxColorInfo 42",
        "/BoxColorInfo << /CropBox 42 >>",
        "/BoxColorInfo << /CropBox << /C [1 0] >> >>",
        "/BoxColorInfo << /CropBox << /C [1 0 (x)] >> >>",
        "/BoxColorInfo << /CropBox << /C [1 0 1.5] >> >>",
        "/BoxColorInfo << /CropBox << /C [-0.1 0 0] >> >>",
        "/BoxColorInfo << /CropBox << /W -1 >> >>",
        "/BoxColorInfo << /CropBox << /W (x) >> >>",
        "/BoxColorInfo << /CropBox << /S (solid) >> >>",
        "/BoxColorInfo << /CropBox << /D 42 >> >>",
        "/BoxColorInfo << /CropBox << /D [1 -1] >> >>",
    ];
    for extra in box_cases {
        assert!(
            open(&two_page_pdf(extra)).page_box_color_info(0).is_err(),
            "should refuse {extra}"
        );
    }
    let mut dash = String::from("/BoxColorInfo << /CropBox << /D [");
    for index in 0..4097 {
        if index > 0 {
            dash.push(' ');
        }
        dash.push('1');
    }
    dash.push_str("] >> >>");
    assert!(
        open(&two_page_pdf(&dash)).page_box_color_info(0).is_err(),
        "over-cap dash array must be refused"
    );
    let separation_cases = [
        "/SeparationInfo 42",
        "/SeparationInfo << /DeviceColorant /Cyan >>",
        "/SeparationInfo << /Pages 42 /DeviceColorant /Cyan >>",
        "/SeparationInfo << /Pages [] /DeviceColorant /Cyan >>",
        "/SeparationInfo << /Pages [3] /DeviceColorant /Cyan >>",
        "/SeparationInfo << /Pages [5 0 R] /DeviceColorant /Cyan >>",
        "/SeparationInfo << /Pages [3 0 R] >>",
        "/SeparationInfo << /Pages [3 0 R] /DeviceColorant 42 >>",
        "/SeparationInfo << /Pages [3 0 R] /DeviceColorant () >>",
        "/SeparationInfo << /Pages [3 0 R] /DeviceColorant /Cyan /ColorSpace 42 >>",
        "/SeparationInfo << /Pages [3 0 R] /DeviceColorant /Cyan /ColorSpace [/Separation /Cyan /DeviceCMYK] >>",
        "/SeparationInfo << /Pages [3 0 R] /DeviceColorant /Cyan /ColorSpace [/CalRGB /Cyan /DeviceCMYK 5 0 R] >>",
        "/SeparationInfo << /Pages [3 0 R] /DeviceColorant /Cyan /ColorSpace [/Separation /Cyan 42 5 0 R] >>",
        "/SeparationInfo << /Pages [3 0 R] /DeviceColorant /Cyan /ColorSpace [/Separation /Cyan /DeviceCMYK 42] >>",
        "/SeparationInfo << /Pages [3 0 R] /DeviceColorant /Cyan /ColorSpace [/Separation /Cyan /DeviceCMYK 5 0 R 42] >>",
        "/SeparationInfo << /Pages [3 0 R] /DeviceColorant /Cyan /ColorSpace [/DeviceN [] /DeviceCMYK 5 0 R] >>",
        "/SeparationInfo << /Pages [3 0 R] /DeviceColorant /Cyan /ColorSpace [/DeviceN [/Spot] /DeviceCMYK 5 0 R 42] >>",
    ];
    for extra in separation_cases {
        assert!(
            open(&two_page_pdf(extra)).page_separation_info(0).is_err(),
            "should refuse {extra}"
        );
    }
}

fn many_page_separation_pdf(pages: usize) -> Vec<u8> {
    let mut objects = Vec::with_capacity(pages + 2);
    objects.push("<< /Type /Catalog /Pages 2 0 R >>".to_string());
    let kids: Vec<_> = (0..pages).map(|i| format!("{} 0 R", 3 + i)).collect();
    objects.push(format!(
        "<< /Type /Pages /Kids [{}] /Count {pages} >>",
        kids.join(" ")
    ));
    let pad = "1 ".repeat(256);
    for i in 0..pages {
        let own = 3 + i;
        let next = 3 + (i + 1) % pages;
        objects.push(format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] \
             /Resources << /Pad [{pad}] >> \
             /SeparationInfo << /Pages [{next} 0 R {own} 0 R {own} 0 R] \
             /DeviceColorant /Cyan >> >>"
        ));
    }
    pdf(&objects)
}

#[test]
fn page_separation_infos_are_indexed_without_cloning_pages_per_call() {
    let pages = 48;
    let document = open(&many_page_separation_pdf(pages));
    let warmed = document.pages().expect("warms the page cache");
    assert_eq!(warmed.len(), pages);
    drop(warmed);

    let before = allocated_bytes();
    for index in 0..pages {
        let info = document
            .page_separation_info(index)
            .expect("reads separation")
            .expect("present");
        let next = (index + 1) % pages;
        assert_eq!(info.pages, vec![next, index, index], "page {index}");
        assert_eq!(info.device_colorant, "Cyan");
    }
    let used = allocated_bytes() - before;
    assert!(
        used < (pages as u64) * 4096,
        "{pages} separation reads allocated {used} bytes"
    );
}
