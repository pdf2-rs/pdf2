//! Page tree and page box readers refuse direct arrays without resolving
//! their entries first.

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

fn page(extra: &str) -> Document {
    Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        format!("<< /Type /Page /Parent 2 0 R {extra} >>"),
    ]))
    .expect("opens")
}

fn malformed(error: Error, expected: &str) {
    assert!(
        matches!(error, Error::Malformed { what, .. } if what == expected),
        "{error:?}"
    );
}

#[test]
fn page_rotate_direct_array_is_refused_without_resolving_entries() {
    let error = page("/MediaBox [0 0 10 10] /Rotate [99 0 R]")
        .page(0)
        .expect_err("not an integer");
    malformed(error, "/Rotate must be an integer");
}

#[test]
fn page_type_direct_array_is_ignored_without_resolving_entries() {
    let document = page("/Type [99 0 R] /MediaBox [0 0 10 10]");
    let page = document.page(0).expect("the page box still marks a page");
    assert_eq!(page.rotate, 0);
}

#[test]
fn page_tree_type_direct_array_is_ignored_without_resolving_entries() {
    let document = Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type [99 0 R] /Parent 2 0 R /MediaBox [0 0 10 10] >>".into(),
    ]))
    .expect("opens");
    assert_eq!(document.page_count().expect("count"), 1);
}

#[test]
fn page_count_type_direct_array_is_refused_without_resolving_entries() {
    let document = Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type [99 0 R] /Parent 2 0 R >>".into(),
    ]))
    .expect("opens");
    malformed(
        document.page_count().expect_err("not a page"),
        "page tree node has neither /Kids nor /Type /Page",
    );
}

#[test]
fn media_box_nested_direct_array_is_refused_without_resolving_entries() {
    let error = page("/MediaBox [[99 0 R] 0 10 10]")
        .page(0)
        .expect_err("not four numbers");
    malformed(error, "a page box must be an array of four numbers");
}

#[test]
fn media_box_indirect_nested_direct_array_is_refused_without_resolving_entries() {
    let document = Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox 4 0 R >>".into(),
        "[[99 0 R] 0 10 10]".into(),
    ]))
    .expect("opens");
    malformed(
        document.page(0).expect_err("not four numbers"),
        "a page box must be an array of four numbers",
    );
}

#[test]
fn media_box_walk_nested_direct_array_is_refused_without_resolving_entries() {
    let document = Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [4 0 R [99 0 R] 10 10] >>".into(),
        "0".into(),
    ]))
    .expect("opens");
    malformed(
        document.pages().expect_err("not four numbers"),
        "a page box must be an array of four numbers",
    );
}

#[test]
fn trim_box_nested_direct_array_is_refused_without_resolving_entries() {
    let document = page("/MediaBox [0 0 10 10] /TrimBox [[99 0 R] 0 10 10]");
    let page = document.page(0).expect("page");
    malformed(
        document.page_boxes(&page).expect_err("not four numbers"),
        "a page box must be an array of four numbers",
    );
}

#[test]
fn bleed_box_indirect_nested_direct_array_is_refused_without_resolving_entries() {
    let document = Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /BleedBox 4 0 R >>".into(),
        "[[99 0 R] 0 10 10]".into(),
    ]))
    .expect("opens");
    let page = document.page(0).expect("page");
    malformed(
        document.page_boxes(&page).expect_err("not four numbers"),
        "a page box must be an array of four numbers",
    );
}
