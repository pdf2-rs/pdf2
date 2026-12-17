use pdf2::{Document, ObjectId};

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

#[test]
fn page_contents_resolves_an_indirect_contents_array() {
    let bytes = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 4 0 R >>",
        "[5 0 R]",
        "<< /Length 3 >>\nstream\nq Q\nendstream",
    ]);
    let document = Document::open(&bytes[..]).expect("opens");
    let page = document.page(0).expect("page");
    assert_eq!(page.contents, vec![ObjectId::new(5, 0)]);
    assert_eq!(document.page_content(&page).expect("content"), b"q Q");
}

#[test]
fn single_stream_contents_reference_still_stays_one_stream() {
    let bytes = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 4 0 R >>",
        "<< /Length 3 >>\nstream\nq Q\nendstream",
    ]);
    let document = Document::open(&bytes[..]).expect("opens");
    let page = document.page(0).expect("page");
    assert_eq!(page.contents, vec![ObjectId::new(4, 0)]);
    assert_eq!(document.page_content(&page).expect("content"), b"q Q");
}
