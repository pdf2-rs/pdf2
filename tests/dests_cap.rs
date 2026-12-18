use pdf2::{Document, Error};

fn pdf_with_dests(count: usize) -> Vec<u8> {
    let mut dests = String::from("<< ");
    for index in 0..count {
        dests.push_str(&format!("/D{index} [0 /Fit] "));
    }
    dests.push_str(">>");
    let objects: Vec<Vec<u8>> = vec![
        format!("<< /Type /Catalog /Pages 2 0 R /Dests {dests} >>").into_bytes(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>".to_vec(),
    ];
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n", index + 1).as_bytes());
        out.extend_from_slice(body);
        out.extend_from_slice(b"\nendobj\n");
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
fn fragment_destination_refuses_an_oversized_dests_dictionary() {
    let document = Document::open(pdf_with_dests(4097)).expect("open");
    let error = document.fragment_destination("#D0").expect_err("cap");
    assert!(
        matches!(error, Error::TooMany { what, limit } if what.contains("/Dests") && limit == 4096),
        "{error:?}"
    );
}
