fn pdf(objects: &[&str]) -> Vec<u8> {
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

#[test]
fn annotation_dates_parse_modification_dates() {
    let document = pdf2::Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Annots [4 0 R 5 0 R] >>",
        "<< /Type /Annot /Subtype /Text /Rect [0 0 10 10] /M (D:20260102030405Z) >>",
        "<< /Type /Annot /Subtype /Square /Rect [0 0 10 10] >>",
    ]))
    .expect("opens");
    assert_eq!(
        document.page_annotation_dates(0).expect("dates"),
        vec![
            Some(pdf2::PdfDate::parse("D:20260102030405Z").unwrap()),
            None
        ]
    );
}

#[test]
fn a_malformed_modification_date_is_none_not_a_page_error() {
    let document = pdf2::Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Annots [4 0 R 5 0 R] >>",
        "<< /Type /Annot /Subtype /Text /Rect [0 0 10 10] /M (D:20260102030405Z) >>",
        "<< /Type /Annot /Subtype /Square /Rect [10 10 20 20] /M (not-a-date) >>",
    ]))
    .expect("opens");
    assert_eq!(
        document.page_annotation_dates(0).expect("dates"),
        vec![
            Some(pdf2::PdfDate::parse("D:20260102030405Z").unwrap()),
            None
        ]
    );
    let details = document.page_annotation_details(0).expect("details");
    assert_eq!(details.len(), 2);
    assert!(details[0].modification_date.is_some());
    assert_eq!(details[1].modification_date, None);
}
