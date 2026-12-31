//! Single-page label lookup parity with `Document::page_labels`.
use pdf2::Document;

fn pdf(objects: &[&str]) -> Vec<u8> {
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

fn assert_parity(document: &Document) {
    let labels = document.page_labels().expect("labels");
    for (index, label) in labels.iter().enumerate() {
        assert_eq!(
            document.page_label(index).expect("label").as_ref(),
            Some(label),
            "page {index}"
        );
    }
    assert_eq!(document.page_label(labels.len()).expect("label"), None);
    assert_eq!(document.page_label(usize::MAX).expect("label"), None);
}

#[test]
fn single_page_label_matches_page_labels_for_every_index() {
    let document = Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /PageLabels << /Nums [1 << /S /r /P (pre-) >> 3 << /S /D /St 5 >> 5 << /S /A /P (App-) >> 7 << /S /a >>] >> >>",
        "<< /Type /Pages /Kids [3 0 R 4 0 R 5 0 R 6 0 R 7 0 R 8 0 R 9 0 R 10 0 R] /Count 8 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>",
    ]))
    .expect("opens");
    assert_eq!(
        document.page_labels().expect("labels"),
        ["", "pre-i", "pre-ii", "5", "6", "App-A", "App-B", "a"]
    );
    assert_parity(&document);

    let fixture = Document::open(std::fs::read("tests/fixtures/page-tree.pdf").expect("fixture"))
        .expect("opens");
    assert_parity(&fixture);
}

#[test]
fn single_page_label_is_none_without_a_tree() {
    let document = Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>",
    ]))
    .expect("opens");
    assert!(document.page_labels().expect("labels").is_empty());
    assert_eq!(document.page_label(0).expect("label"), None);
    assert_eq!(document.page_label(1).expect("label"), None);
}
