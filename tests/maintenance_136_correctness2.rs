use pdf2::{Document, ObjectId};

fn pdf(objects: &[&str], root: u32) -> Vec<u8> {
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
            "trailer\n<< /Size {} /Root {root} 0 R >>\nstartxref\n{xref}\n%%EOF\n",
            objects.len() + 1
        )
        .as_bytes(),
    );
    out
}

#[test]
fn link_rects_resolve_indirect_numbers() {
    let bytes = pdf(
        &[
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Annots [4 0 R] >>",
            "<< /Type /Annot /Subtype /Link /Rect [5 0 R 6 0 R 7 0 R 8 0 R] /A << /S /URI /URI (https://example.test) >> >>",
            "1",
            "2",
            "30",
            "40",
        ],
        1,
    );
    let document = Document::open(&bytes[..]).expect("opens");
    let page = document.page(0).expect("page");
    let links = document.links_on(&page).expect("links");
    assert_eq!(links.len(), 1);
    assert_eq!(links[0].rect.x0, 1.0);
    assert_eq!(links[0].rect.y0, 2.0);
    assert_eq!(links[0].rect.x1, 30.0);
    assert_eq!(links[0].rect.y1, 40.0);
}

#[test]
fn page_label_keys_resolve_indirect_integers() {
    let bytes = pdf(
        &[
            "<< /Type /Catalog /Pages 2 0 R /PageLabels << /Nums [4 0 R << /S /D >>] >> >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>",
            "0",
        ],
        1,
    );
    let document = Document::open(&bytes[..]).expect("opens");
    assert_eq!(document.page_labels().expect("labels"), vec!["1"]);
}

#[test]
fn destination_keys_resolve_indirect_strings() {
    let bytes = pdf(
        &[
            "<< /Type /Catalog /Pages 2 0 R /Names << /Dests 3 0 R >> >>",
            "<< /Type /Pages /Kids [4 0 R] /Count 1 >>",
            "<< /Names 5 0 R >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>",
            "[6 0 R [4 0 R /Fit]]",
            "(here)",
        ],
        1,
    );
    let document = Document::open(&bytes[..]).expect("opens");
    let destination = document
        .fragment_destination("https://example.test/#nameddest=here")
        .expect("destination")
        .expect("present");
    assert_eq!(destination.page, Some(0));
    assert_eq!(destination.page_ref, Some(ObjectId::new(4, 0)));
}
