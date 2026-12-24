//! Font, form and CMap entries are read on demand, never expanded by resolving
//! a nested direct array before its shape is validated.

use pdf2::{Document, Error};

fn pdf(objects: &[String]) -> Vec<u8> {
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n{body}\nendobj\n", index + 1).as_bytes());
    }
    let xref = out.len();
    out.extend_from_slice(format!("xref\n0 {}\n", objects.len() + 1).as_bytes());
    out.extend_from_slice(b"0000000000 65535 f \n");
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

fn text(document: &Document) -> Result<String, Error> {
    let page = document.page(0).expect("page");
    document.extract_text(&page)
}

fn simple_font_document(font: &str) -> Document {
    let content = "BT /F1 12 Tf (A) Tj ET";
    let bytes = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 4 0 R \
         /Resources << /Font << /F1 5 0 R >> >> >>"
            .into(),
        format!(
            "<< /Length {} >>\nstream\n{content}\nendstream",
            content.len()
        ),
        font.into(),
    ]);
    Document::open(bytes).expect("opens")
}

fn font(extra: &str) -> String {
    format!(
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica \
         /Encoding /WinAnsiEncoding {extra} >>"
    )
}

fn page_fonts(fonts_entry: &str) -> Document {
    let content = "BT /F1 12 Tf (A) Tj ET";
    let bytes = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 4 0 R \
             /Resources << /Font {fonts_entry} >> >>"
        ),
        format!(
            "<< /Length {} >>\nstream\n{content}\nendstream",
            content.len()
        ),
        font(""),
    ]);
    Document::open(bytes).expect("opens")
}

fn form_document(form_extra: &str, page_xobjects: &str, page_content: &str) -> Document {
    let form_content = "BT /F1 12 Tf (A) Tj ET";
    let bytes = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 4 0 R \
             /Resources << /Font << /F1 6 0 R >> /XObject {page_xobjects} >> >>"
        ),
        format!(
            "<< /Length {} >>\nstream\n{page_content}\nendstream",
            page_content.len()
        ),
        format!(
            "<< /Type /XObject /Subtype /Form /BBox [0 0 100 100] {form_extra} \
             /Length {} >>\nstream\n{form_content}\nendstream",
            form_content.len()
        ),
        font(""),
    ]);
    Document::open(bytes).expect("opens")
}

fn composite_document(encoding: &str, descendant: &str) -> Document {
    let content = "BT /F1 12 Tf (A) Tj ET";
    let bytes = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 4 0 R \
         /Resources << /Font << /F1 5 0 R >> >> >>"
            .into(),
        format!(
            "<< /Length {} >>\nstream\n{content}\nendstream",
            content.len()
        ),
        format!(
            "<< /Type /Font /Subtype /Type0 /BaseFont /X /Encoding /{encoding} \
             /DescendantFonts [6 0 R] >>"
        ),
        format!("<< /Type /Font /Subtype /CIDFontType2 /BaseFont /X {descendant} >>"),
    ]);
    Document::open(bytes).expect("opens")
}

#[test]
fn type3_font_matrix_ignores_a_nested_array_entry() {
    let document = simple_font_document(
        "<< /Type /Font /Subtype /Type3 /BaseFont /X /FontMatrix [[99 0 R]] \
         /FirstChar 65 /LastChar 65 /Widths [500] /Encoding /WinAnsiEncoding >>",
    );
    assert_eq!(text(&document).expect("text"), "A");
}

#[test]
fn first_char_array_is_ignored_not_resolved() {
    let document = simple_font_document(&font("/FirstChar [99 0 R] /Widths [500]"));
    assert_eq!(text(&document).expect("text"), "A");
}

#[test]
fn font_descriptor_array_is_ignored_not_resolved() {
    let document = simple_font_document(&font("/FontDescriptor [99 0 R] /Widths [500]"));
    assert_eq!(text(&document).expect("text"), "A");
}

#[test]
fn missing_width_array_is_ignored_not_resolved() {
    let document = simple_font_document(&font(
        "/FontDescriptor << /MissingWidth [99 0 R] >> /Widths [500]",
    ));
    assert_eq!(text(&document).expect("text"), "A");
}

#[test]
fn encoding_array_is_refused_by_shape_without_resolving_entries() {
    let document = simple_font_document(&font("/Encoding [99 0 R]"));
    assert!(matches!(
        text(&document),
        Err(Error::Malformed {
            what: "/Encoding must be a name or a dictionary",
            ..
        })
    ));
}

#[test]
fn base_encoding_array_defaults_without_resolving_entries() {
    let document = simple_font_document(&font(
        "/Encoding << /BaseEncoding [99 0 R] >> /Widths [500]",
    ));
    assert_eq!(text(&document).expect("text"), "A");
}

#[test]
fn font_resource_array_is_refused_without_resolving_entries() {
    let document = page_fonts("<< /F1 [99 0 R] >>");
    assert!(matches!(
        text(&document),
        Err(Error::Malformed {
            what: "font resource is not a dictionary",
            ..
        })
    ));
}

#[test]
fn font_resource_map_array_is_refused_without_resolving_entries() {
    let document = page_fonts("[99 0 R]");
    assert!(matches!(
        text(&document),
        Err(Error::Malformed {
            what: "content stream selects a font the page does not declare",
            ..
        })
    ));
}

#[test]
fn form_resources_array_falls_back_without_resolving_entries() {
    let document = form_document("/Resources [99 0 R]", "<< /Fm 5 0 R >>", "q /Fm Do Q");
    assert_eq!(text(&document).expect("text"), "A");
}

#[test]
fn form_matrix_ignores_trailing_references() {
    let document = form_document(
        "/Matrix [1 0 0 1 0 0 99 0 R]",
        "<< /Fm 5 0 R >>",
        "q /Fm Do Q",
    );
    assert_eq!(text(&document).expect("text"), "A");
}

#[test]
fn form_xobject_map_array_skips_the_form_without_resolving_entries() {
    let document = form_document("", "[99 0 R]", "BT /F1 12 Tf (A) Tj ET /Fm Do");
    assert_eq!(text(&document).expect("text"), "A");
}

#[test]
fn cid_wmode_array_is_not_resolved() {
    let document = composite_document("90ms-RKSJ-H", "/WMode [99 0 R] /DW 1000 /W [1 [600]]");
    assert_eq!(text(&document).expect("text"), "A");
}

#[test]
fn w2_metric_array_is_refused_by_shape_without_resolving_entries() {
    let document = composite_document(
        "90ms-RKSJ-V",
        "/WMode 1 /W2 [1 [600 880 [99 0 R]]] /DW 1000",
    );
    assert!(matches!(
        text(&document),
        Err(Error::Malformed {
            what: "/W2 metrics must be numbers",
            ..
        })
    ));
}

#[test]
fn w2_cid_array_is_refused_by_shape_without_resolving_entries() {
    let document = composite_document("90ms-RKSJ-V", "/WMode 1 /W2 [[99 0 R]] /DW 1000");
    assert!(matches!(
        text(&document),
        Err(Error::Malformed {
            what: "/W2 entries start with a CID",
            ..
        })
    ));
}
