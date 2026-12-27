//! Modes 5/6 outlined text paints its stroke before adding the glyph clip.
//!
//! `9.3.6` says the glyph is painted and then its outline joins the clip for
//! subsequent painting. Applying the clip first cut the centred stroke to the
//! fill interior, so the outer half of a mode 5/6 stroke disappeared.

use pdf2::Document;
use pdf2_render::{RenderOptions, RenderedPage, render_page_number};

const BLACK: [u8; 4] = [0, 0, 0, 255];
const WHITE: [u8; 4] = [255, 255, 255, 255];

fn pdf(content: &str) -> Vec<u8> {
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>".to_owned(),
        format!("<< /Length {} >>\nstream\n{content}\nendstream", content.len()),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Symbolish >>".to_owned(),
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

fn render(content: &str) -> RenderedPage {
    let document = Document::open(pdf(content)).expect("open");
    render_page_number(&document, 0, &RenderOptions::default()).expect("render")
}

#[test]
fn mode_five_and_six_paint_their_stroke_before_the_glyph_clip() {
    for mode in [5, 6] {
        let rendered = render(&format!(
            "BT /F1 96 Tf 5 w {mode} Tr 20 120 Td (A) Tj ET \
             0 0 1 rg 0 0 200 200 re f"
        ));
        assert_eq!(
            rendered.report.to_string(),
            "all operators supported",
            "mode {mode}: {}",
            rendered.report
        );
        assert_eq!(
            rendered.canvas.pixel(50, 4),
            Some(BLACK),
            "the stroke paints outside the fill outline in mode {mode}"
        );
        assert_eq!(
            rendered.canvas.pixel(5, 5),
            Some(WHITE),
            "the glyph clip still clips the following rectangle in mode {mode}"
        );
    }
}
