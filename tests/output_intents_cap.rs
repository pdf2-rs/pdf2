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
fn direct_output_intents_array_is_capped_before_resolving() {
    let entries = std::iter::repeat_n("3 0 R", 4097)
        .collect::<Vec<_>>()
        .join(" ");
    let bytes = pdf(&[
        format!("<< /Type /Catalog /Pages 2 0 R /OutputIntents [{entries}] >>"),
        "<< /Type /Pages /Kids [] /Count 0 >>".to_owned(),
        "<< /Type /OutputIntent /S /GTS_PDFA1 >>".to_owned(),
    ]);
    let document = Document::open(&bytes[..]).expect("opens");
    assert!(matches!(
        document.output_intents(),
        Err(Error::TooMany {
            what: "/OutputIntents entries",
            limit: 4096
        })
    ));
}
