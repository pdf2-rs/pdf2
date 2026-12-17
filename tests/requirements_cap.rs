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
fn direct_requirements_array_is_capped_before_cloning() {
    let entries = std::iter::repeat_n("3 0 R", 4097)
        .collect::<Vec<_>>()
        .join(" ");
    let bytes = pdf(&[
        format!("<< /Type /Catalog /Pages 2 0 R /Requirements [{entries}] >>"),
        "<< /Type /Pages /Kids [] /Count 0 >>".to_owned(),
        "<< /Type /Requirement /S /V >>".to_owned(),
    ]);
    let document = Document::open(&bytes[..]).expect("opens");
    assert!(matches!(
        document.requirements(),
        Err(Error::TooMany {
            what: "/Requirements entries",
            limit: 4096
        })
    ));
}

#[test]
fn indirect_requirements_array_is_capped() {
    let entries = std::iter::repeat_n("4 0 R", 4097)
        .collect::<Vec<_>>()
        .join(" ");
    let bytes = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /Requirements 3 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [] /Count 0 >>".to_owned(),
        format!("[{entries}]"),
        "<< /Type /Requirement /S /V >>".to_owned(),
    ]);
    let document = Document::open(&bytes[..]).expect("opens");
    assert!(matches!(
        document.requirements(),
        Err(Error::TooMany {
            what: "/Requirements entries",
            limit: 4096
        })
    ));
}
