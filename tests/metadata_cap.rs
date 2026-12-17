use pdf2::{Document, Error};

fn pdf_with_metadata(packet_len: usize) -> Vec<u8> {
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::new();
    offsets.push(out.len());
    out.extend_from_slice(b"1 0 obj\n<< /Type /Catalog /Pages 2 0 R /Metadata 3 0 R >>\nendobj\n");
    offsets.push(out.len());
    out.extend_from_slice(b"2 0 obj\n<< /Type /Pages /Kids [] /Count 0 >>\nendobj\n");
    offsets.push(out.len());
    out.extend_from_slice(
        format!("3 0 obj\n<< /Type /Metadata /Subtype /XML /Length {packet_len} >>\nstream\n")
            .as_bytes(),
    );
    out.extend(std::iter::repeat_n(b' ', packet_len));
    out.extend_from_slice(b"\nendstream\nendobj\n");
    let xref = out.len();
    out.extend_from_slice(b"xref\n0 4\n0000000000 65535 f \n");
    for offset in offsets {
        out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(
        format!("trailer\n<< /Size 4 /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n").as_bytes(),
    );
    out
}

#[test]
fn raw_metadata_reader_caps_the_decoded_packet() {
    let bytes = pdf_with_metadata((1 << 20) + 1);
    let document = Document::open(&bytes[..]).expect("opens");
    assert!(matches!(
        document.metadata(),
        Err(Error::Limit {
            limit: 1_048_576,
            ..
        })
    ));
}
