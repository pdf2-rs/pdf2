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

#[test]
fn associated_files_cap_total_entries_across_catalog_and_pages() {
    let entries = std::iter::repeat_n("4 0 R", 4096)
        .collect::<Vec<_>>()
        .join(" ");
    let bytes = pdf(&[
        format!("<< /Type /Catalog /Pages 2 0 R /AF [{entries}] >>"),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /AF [4 0 R] >>".to_owned(),
        "<< /Type /Filespec /F (a.bin) >>".to_owned(),
    ]);
    let document = Document::open(&bytes[..]).expect("opens");
    let error = document.associated_files().expect_err("over the total cap");
    assert!(
        matches!(
            error,
            Error::TooMany {
                what: "/AF entries",
                limit: 4096
            }
        ),
        "{error:?}"
    );
}

#[test]
fn page_content_caps_the_total_of_multiple_content_streams() {
    let bytes = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents [4 0 R 5 0 R] >>"
            .to_owned(),
        "<< /Length 4 >>\nstream\naaaa\nendstream".to_owned(),
        "<< /Length 4 >>\nstream\nbbbb\nendstream".to_owned(),
    ]);
    let document = Document::open(&bytes[..]).expect("opens");
    let page = document.page(0).expect("page");
    document.set_decoded_limit(8);
    let error = document
        .page_content(&page)
        .expect_err("over the total cap");
    assert!(
        matches!(
            error,
            Error::Limit {
                what: "page content",
                limit: 8
            }
        ),
        "{error:?}"
    );
    document.set_decoded_limit(9);
    assert_eq!(
        document.page_content(&page).expect("within cap"),
        b"aaaa\nbbbb"
    );
}

#[test]
fn stream_filter_arrays_are_capped_at_64_entries() {
    let filters = std::iter::repeat_n("/RunLengthDecode", 65)
        .collect::<Vec<_>>()
        .join(" ");
    let bytes = pdf(&[
        "<< /Type /Catalog >>".to_owned(),
        format!("<< /Length 0 /Filter [{filters}] >>\nstream\n\nendstream"),
    ]);
    let document = Document::open(&bytes[..]).expect("opens");
    let error = document
        .stream_data(pdf2::ObjectId::new(2, 0))
        .expect_err("over the filter chain cap");
    assert!(
        matches!(
            error,
            Error::TooMany {
                what: "/Filter entries",
                limit: 64
            }
        ),
        "{error:?}"
    );
}
