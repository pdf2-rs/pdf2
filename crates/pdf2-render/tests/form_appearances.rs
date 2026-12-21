//! Rendered checks for generated text and choice field appearances (12.7.4).

use pdf2::{Document, MutableDocument};
use pdf2_render::{RenderOptions, render_page_number};

fn field_pdf(field: &str, acroform: &str) -> Vec<u8> {
    let objects = [
        String::from("<< /Type /Catalog /Pages 2 0 R /AcroForm 7 0 R >>"),
        String::from("<< /Type /Pages /Kids [3 0 R] /Count 1 >>"),
        String::from(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 4 0 R \
             /Annots [5 0 R] >>",
        ),
        String::from("<< /Length 0 >>\nstream\n\nendstream"),
        String::from(field),
        String::from("<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>"),
        String::from(acroform),
    ];
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::new();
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

fn dark_pixels(rendered: &pdf2_render::RenderedPage, x0: u32, y0: u32, x1: u32, y1: u32) -> usize {
    let mut dark = 0;
    for y in y0..y1 {
        for x in x0..x1 {
            let pixel = rendered.canvas.pixel(x, y).expect("pixel");
            if pixel[0] < 128 && pixel[1] < 128 && pixel[2] < 128 {
                dark += 1;
            }
        }
    }
    dark
}

#[test]
fn a_text_field_without_da_renders_its_fallback_helvetica_appearance() {
    let bytes = field_pdf(
        "<< /Type /Annot /Subtype /Widget /T (Name) /FT /Tx \
         /Rect [20 100 180 140] >>",
        "<< /Fields [5 0 R] >>",
    );
    let before = render_page_number(
        &Document::open(bytes.clone()).expect("opens"),
        0,
        &RenderOptions::default(),
    )
    .expect("render blank");
    assert_eq!(dark_pixels(&before, 20, 80, 180, 120), 0);

    let mut edit = MutableDocument::new(Document::open(bytes).expect("opens"));
    edit.set_text("Name", "Ada", None).expect("fill text");
    let saved = edit.save_incremental().expect("save");
    let document = Document::open(saved).expect("reopen");
    let after = render_page_number(&document, 0, &RenderOptions::default()).expect("render");
    assert!(
        dark_pixels(&after, 20, 80, 180, 120) > 0,
        "the fallback Helvetica appearance draws ink"
    );
}

#[test]
fn a_multi_select_choice_renders_its_selected_lines() {
    let bytes = field_pdf(
        "<< /Type /Annot /Subtype /Widget /T (Pick) /FT /Ch /Ff 2097152 \
         /Opt [(one) [(two) (Second)] (three)] /V () /Rect [20 100 180 180] \
         /DA (/Helv 12 Tf 0 g) >>",
        "<< /Fields [5 0 R] /DR << /Font << /Helv 6 0 R >> >> >>",
    );
    let before = render_page_number(
        &Document::open(bytes.clone()).expect("opens"),
        0,
        &RenderOptions::default(),
    )
    .expect("render blank");
    assert_eq!(dark_pixels(&before, 20, 20, 180, 100), 0);

    let mut edit = MutableDocument::new(Document::open(bytes).expect("opens"));
    edit.set_choice("Pick", &["one", "three"])
        .expect("multi-select");
    let saved = edit.save_incremental().expect("save");
    let document = Document::open(saved).expect("reopen");
    let after = render_page_number(&document, 0, &RenderOptions::default()).expect("render");
    assert!(
        dark_pixels(&after, 20, 20, 180, 100) > 0,
        "the multi-select appearance draws its selected display lines"
    );
}
